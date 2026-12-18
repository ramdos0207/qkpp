use super::*;
use crate::{
    now,
    storage::{self, Result},
};
use tokio_postgres::{Transaction, types::Json};

async fn sheets(tx: &Transaction<'_>, db: &mut Db, uid: &str, op: &str, data: &Value) -> Result {
    let rows = match op {
        "math.decide" => {
            tx.query(
                "SELECT sheet FROM qk_sheets WHERE id=$1",
                &[&field(data, "id")],
            )
            .await?
        }
        "math.inbox" | "math.records" => {
            let requested =
                (op == "math.records" && data.get("id").is_some()).then(|| field(data, "id"));
            tx.query(
                "SELECT sheet FROM qk_sheets s WHERE ($2::text IS NULL OR id=$2) AND
                ((NOT $3 AND recorder=$1) OR id IN (SELECT p.sheet FROM qk_parties p
                WHERE p.uid=$1 AND (NOT $3 OR p.decision='pending'))) ORDER BY seq DESC
                    LIMIT 50",
                &[&uid, &requested, &(op == "math.inbox")],
            )
            .await?
        }
        _ => {
            if let Some(members) = data["members"].as_object() {
                let handles = members
                    .values()
                    .filter_map(Value::as_str)
                    .map(|s| s.trim().trim_start_matches('@').to_ascii_lowercase())
                    .collect::<Vec<_>>();
                storage::handles(tx, db, &handles).await?;
            }
            tx.query(
                "SELECT sheet FROM qk_sheets WHERE recorder=$1 AND offline=$2 AND
                        md5(sheet->>'text')=md5($3::text) AND sheet->>'text'=$3 LIMIT 1",
                &[&uid, &(op == "math.record"), &field(data, "text")],
            )
            .await?
        }
    };
    let mut authors = vec![];
    for r in rows.into_iter().rev() {
        let sheet: records::Sheet = r.try_get::<_, Json<_>>(0)?.0;
        authors.push(sheet.recorder.clone());
        db.learning.records.sheets.push(sheet);
    }
    storage::users(tx, db, &authors).await
}

async fn race(tx: &Transaction<'_>, db: &mut Db, uid: &str, op: &str, data: &Value) -> Result {
    let key = race::key(data["daily"] == true, now());
    let rows = if op == "learn.scores" {
        tx.query(
            "SELECT board,uid,time_ms,steps,at_ms FROM qk_scores JOIN qk_users ON id=uid
            WHERE board=$1 AND handle<>'' AND NOT deleted ORDER BY time_ms,steps,at_ms
                LIMIT 100",
            &[&key],
        )
        .await?
    } else {
        if let Some(r) = tx
            .query_opt("SELECT run FROM qk_runs WHERE uid=$1", &[&uid])
            .await?
        {
            db.learning
                .race
                .runs
                .insert(uid.into(), r.try_get::<_, Json<_>>(0)?.0);
        }
        tx.query(
            "SELECT board,uid,time_ms,steps,at_ms FROM qk_scores WHERE uid=$1 AND ($2 OR
                board=$3)",
            &[&uid, &(op == "register"), &key],
        )
        .await?
    };
    let mut ids = vec![];
    for r in rows {
        ids.push(r.get(1));
        db.learning.race.scores.entry(r.get(0)).or_default().insert(
            r.get(1),
            race::Score {
                time: r.get(2),
                steps: r.get::<_, i64>(3) as usize,
                at: r.get(4),
            },
        );
    }
    storage::users(tx, db, &ids).await
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    match op {
        "math.import" | "math.record" | "math.decide" | "math.inbox" | "math.records" => {
            return sheets(tx, db, uid, op, data).await;
        }
        "learn.scores" | "learn.draw" | "learn.race" | "learn.play" => {
            return race(tx, db, uid, op, data).await;
        }
        "register" => race(tx, db, uid, op, data).await?,
        "learn.verify" | "learn.poll" => return Ok(()),
        _ if !op.starts_with("learn.") => return Ok(()),
        _ => {}
    }
    let mut ids = vec![field(data, "id").to_string()];
    let store = &mut db.learning.puzzles;
    if let Some(r) = tx
        .query_opt("SELECT progress FROM qk_students WHERE uid=$1", &[&uid])
        .await?
    {
        let student: puzzles::Student = r.try_get::<_, Json<_>>(0)?.0;
        if op == "register" {
            ids.extend(student.pending.keys().cloned());
        }
        store.students.insert(uid.into(), student);
    }
    if let Some(r) = tx
        .query_opt("SELECT attempt FROM qk_attempts WHERE uid=$1", &[&uid])
        .await?
    {
        let attempt: puzzles::Attempt = r.try_get::<_, Json<_>>(0)?.0;
        ids.push(attempt.puzzle.clone());
        store.attempts.insert(uid.into(), attempt);
    }
    let mut authors = vec![];
    for r in tx
        .query(
            "SELECT puzzle FROM qk_puzzles WHERE $1 OR id=ANY($2) OR ($3 AND author=$4)",
            &[
                &(op == "learn.catalog"),
                &ids,
                &(op == "learn.publish"),
                &uid,
            ],
        )
        .await?
    {
        let p: puzzles::Puzzle = r.try_get::<_, Json<_>>(0)?.0;
        authors.push(p.author.clone());
        store.items.insert(p.id.clone(), p);
    }
    puzzles::official::refresh(&mut store.items);
    storage::users(tx, db, &authors).await
}

fn changed<T: Serialize>(old: Option<&T>, next: &T) -> Result<bool> {
    Ok(match old {
        None => true,
        Some(old) => serde_json::to_vec(old)? != serde_json::to_vec(next)?,
    })
}

pub(crate) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    if before.learning.same(&db.learning) {
        return Ok(());
    }
    let prior = &before.learning;
    let next = &db.learning;
    for s in &next.records.sheets {
        if changed(prior.records.sheets.iter().find(|o| o.id == s.id), s)? {
            tx.execute(
                "INSERT INTO qk_sheets(id,recorder,offline,sheet) VALUES($1,$2,$3,$4)
                ON CONFLICT(id) DO UPDATE SET sheet=$4",
                &[&s.id, &s.recorder, &s.offline, &crate::storage::document(s)],
            )
            .await?;
            for p in s.parties.values() {
                tx.execute(
                    "INSERT INTO qk_parties(sheet,uid,decision) VALUES($1,$2,$3)
                    ON CONFLICT(sheet,uid) DO UPDATE SET decision=$3",
                    &[&s.id, &p.uid, &p.decision],
                )
                .await?;
            }
        }
    }
    for (key, p) in &next.puzzles.items {
        if changed(prior.puzzles.items.get(key), p)? {
            let author = (!p.author.is_empty()).then_some(&p.author);
            tx.execute(
                "INSERT INTO qk_puzzles(id,author,puzzle) VALUES($1,$2,$3)
                ON CONFLICT(id) DO UPDATE SET puzzle=$3",
                &[key, &author, &crate::storage::document(p)],
            )
            .await?;
        }
    }
    for (uid, s) in &next.puzzles.students {
        if changed(prior.puzzles.students.get(uid), s)? {
            tx.execute(
                "INSERT INTO qk_students(uid,rating,solved,progress) VALUES($1,$2,$3,$4)
                ON CONFLICT(uid) DO UPDATE SET rating=$2,solved=$3,progress=$4",
                &[
                    uid,
                    &s.rating,
                    &(s.solved.len() as i32),
                    &crate::storage::document(s),
                ],
            )
            .await?;
        }
    }
    for (uid, attempt) in &next.puzzles.attempts {
        if changed(prior.puzzles.attempts.get(uid), attempt)? {
            tx.execute(
                "INSERT INTO qk_attempts(uid,attempt) VALUES($1,$2) ON CONFLICT(uid)
                        DO UPDATE SET attempt=$2",
                &[uid, &crate::storage::document(attempt)],
            )
            .await?;
        }
    }
    for (uid, run) in &next.race.runs {
        if changed(prior.race.runs.get(uid), run)? {
            tx.execute(
                "INSERT INTO qk_runs(uid,run) VALUES($1,$2) ON CONFLICT(uid) DO UPDATE SET
                    run=$2",
                &[uid, &crate::storage::document(run)],
            )
            .await?;
        }
    }
    for uid in prior
        .puzzles
        .students
        .keys()
        .filter(|id| !next.puzzles.students.contains_key(*id))
    {
        tx.execute("DELETE FROM qk_students WHERE uid=$1", &[uid])
            .await?;
    }
    for uid in prior
        .puzzles
        .attempts
        .keys()
        .filter(|id| !next.puzzles.attempts.contains_key(*id))
    {
        tx.execute("DELETE FROM qk_attempts WHERE uid=$1", &[uid])
            .await?;
    }
    for uid in prior
        .race
        .runs
        .keys()
        .filter(|id| !next.race.runs.contains_key(*id))
    {
        tx.execute("DELETE FROM qk_runs WHERE uid=$1", &[uid])
            .await?;
    }
    for (key, scores) in &next.race.scores {
        let old = prior.race.scores.get(key);
        for uid in old
            .into_iter()
            .flat_map(|m| m.keys())
            .filter(|u| !scores.contains_key(*u))
        {
            tx.execute(
                "DELETE FROM qk_scores WHERE board=$1 AND uid=$2",
                &[key, uid],
            )
            .await?;
        }
        for (uid, s) in scores {
            if changed(old.and_then(|m| m.get(uid)), s)? {
                tx.execute(
                    "INSERT INTO qk_scores(board,uid,time_ms,steps,at_ms)
                        VALUES($1,$2,$3,$4,$5)
                    ON CONFLICT(board,uid) DO UPDATE SET time_ms=$3,steps=$4,at_ms=$5",
                    &[key, uid, &s.time, &(s.steps as i64), &s.at],
                )
                .await?;
            }
        }
    }
    Ok(())
}

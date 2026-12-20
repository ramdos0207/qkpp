use super::*;
use crate::{
    now,
    storage::{self, Result},
};
use tokio_postgres::{Transaction, types::Json};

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
        "learn.scores" | "learn.draw" | "learn.race" | "learn.play" => {
            return race(tx, db, uid, op, data).await;
        }
        "register" => race(tx, db, uid, op, data).await?,
        "learn.verify" | "learn.poll" => return Ok(()),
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
    if op != "learn.catalog"
        && let Some(r) = tx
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
            "SELECT puzzle FROM qk_puzzles WHERE ($1 AND (NOT $5 OR author IS NULL)) OR id=ANY($2) OR ($3 AND author=$4)",
            &[
                &(op == "learn.catalog"),
                &ids,
                &(op == "learn.publish"),
                &uid,
                &(data["dailyOnly"]==true),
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

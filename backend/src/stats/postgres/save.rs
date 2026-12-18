use super::*;
use crate::storage::Result;
use serde_json::json;

async fn game(tx: &Transaction<'_>, g: &Match) -> Result {
    let seq: i64 = tx
        .query_one(
            "INSERT INTO qk_matches(room,finished_ms,preset,label,ranked,official,
                team,plays,people,has_bot)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING seq",
            &[
                &g.id,
                &g.at,
                &g.preset,
                &crate::storage::document(&g.label),
                &g.ranked,
                &g.official,
                &g.team,
                &g.plays.map(|n| n as i64),
                &(g.players.len() as i32),
                &g.players.iter().any(|id| id.starts_with("bot:")),
            ],
        )
        .await?
        .get(0);
    let results = g
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({
                "position": i, "actor": p, "place": g.places.get(i), "won": g.won(p),
                "departed": g.left.contains(p), "delta": g.deltas.get(p), "points": g.points.get(p)
            })
        })
        .collect::<Vec<_>>();
    tx.execute(
        "INSERT INTO qk_results(room,match_seq,position,actor,place,won,departed,delta,points)
         SELECT $1,$3,* FROM json_to_recordset($2) AS x(
             position integer,actor text,place integer,won boolean,departed boolean,
             delta bigint,points bigint)",
        &[&g.id, &crate::storage::document(results), &seq],
    )
    .await?;
    if !g.hands.is_empty() {
        tx.execute(
            "INSERT INTO qk_hands(room,step,actor,number,cards,prime,penalty,went_out,
                 factors,used_joker,revolution,cut,after_draw)
             SELECT $1,* FROM json_to_recordset($2) AS x(
                 step bigint,uid text,number text,cards text,prime boolean,penalty boolean,
                 \"out\" boolean,factors boolean,used_joker boolean,revolution boolean,
                 cut boolean,after_draw boolean)",
            &[&g.id, &crate::storage::document(&g.hands)],
        )
        .await?;
    }
    Ok(())
}

pub(crate) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    let prior = &before.stats;
    let next = &db.stats;
    if prior.same(next) {
        return Ok(());
    }
    for g in next.games.iter().skip(prior.games.len()) {
        game(tx, g).await?;
    }
    let transfer = db.pending.as_ref().and_then(|p| p.transfer.as_ref());
    if let Some(uid) = transfer {
        // Only today's guest activity has been loaded for transfer.
        tx.execute("DELETE FROM qk_encounters WHERE uid=$1", &[uid])
            .await?;
        tx.execute("DELETE FROM qk_notes WHERE uid=$1", &[uid])
            .await?;
    }
    for (uid, rows) in next.logs.iter() {
        let offset = if transfer == Some(uid) {
            0
        } else {
            prior.logs.get(uid).map_or(0, |v| v.len())
        };
        for chunk in rows[offset..].chunks(1000) {
            tx.execute(
                "INSERT INTO
                        qk_encounters(uid,at_ms,kind,number,prime,cards,link,hnp,discovery)
                    SELECT $1,* FROM json_to_recordset($2) AS x(\"at\" bigint,kind
                        text,number text,prime boolean,cards text,
                        link text,hnp boolean,discovery boolean)",
                &[uid, &crate::storage::document(chunk)],
            )
            .await?;
        }
    }
    for (number, uid) in next.first.iter() {
        if !prior.first.contains_key(number) {
            tx.execute(
                "INSERT INTO qk_discoveries(number,uid) VALUES($1,$2)",
                &[number, uid],
            )
            .await?;
        }
    }
    for (uid, ratings) in next.ratings.iter() {
        for (category, r) in ratings {
            if prior.ratings.get(uid).and_then(|m| m.get(category)) == Some(r) {
                continue;
            }
            tx.execute(
                "INSERT INTO
                        qk_ratings(uid,category,rating,deviation,volatility,games)
                        VALUES($1,$2,$3,$4,$5,$6)
                    ON CONFLICT(uid,category) DO UPDATE SET
                        rating=$3,deviation=$4,volatility=$5,games=$6",
                &[
                    uid,
                    category,
                    &r.rating,
                    &r.deviation,
                    &r.volatility,
                    &(r.games as i64),
                ],
            )
            .await?;
        }
    }
    for (uid, awards) in next.awards.iter() {
        for (badge, at) in awards {
            if !prior.awards.get(uid).is_some_and(|m| m.contains_key(badge)) {
                tx.execute(
                    "INSERT INTO qk_awards(uid,badge,at_ms) VALUES($1,$2,$3)",
                    &[uid, badge, at],
                )
                .await?;
            }
        }
    }
    for (uid, notes) in next.notes.iter() {
        if transfer != Some(uid) && prior.notes.get(uid).is_some_and(|o| o.same(notes)) {
            continue;
        }
        tx.execute("DELETE FROM qk_notes WHERE uid=$1", &[uid])
            .await?;
        if !notes.is_empty() {
            tx.execute(
                "INSERT INTO qk_notes(uid,room,step,position,note)
                SELECT $1,n->>'id',(n->>'index')::bigint,ordinality,n FROM
                    json_array_elements($2)
                WITH ORDINALITY AS x(n,ordinality)",
                &[uid, &crate::storage::document(notes)],
            )
            .await?;
        }
    }
    for (uid, stars) in next.stars.iter() {
        let old = prior.stars.get(uid);
        for room in stars
            .iter()
            .filter(|id| !old.is_some_and(|s| s.contains(*id)))
        {
            tx.execute("INSERT INTO qk_stars(uid,room) VALUES($1,$2)", &[uid, room])
                .await?;
        }
        for room in old.into_iter().flatten().filter(|id| !stars.contains(*id)) {
            tx.execute(
                "DELETE FROM qk_stars WHERE uid=$1 AND room=$2",
                &[uid, room],
            )
            .await?;
        }
    }
    for room in next.hall.difference(&prior.hall) {
        tx.execute("INSERT INTO qk_hall(room) VALUES($1)", &[room])
            .await?;
    }
    for room in prior.hall.difference(&next.hall) {
        tx.execute("DELETE FROM qk_hall WHERE room=$1", &[room])
            .await?;
    }
    Ok(())
}

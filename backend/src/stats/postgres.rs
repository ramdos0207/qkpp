//! Indexed inputs for the shared stats projections. Live games just append
//! encounters. A finish needs only matching book entries and badge evidence.
mod save;
mod views;
use super::awards::{PRESETS, SHORT_PRIMES};
use super::{Encounter, Hand, Match, Rating};
use crate::{
    Db, Reply, day, field, now, play, social,
    storage::{self, Result},
};
pub(crate) use save::save;
use serde_json::Value;
use std::collections::HashMap;
use tokio_postgres::{Row, Transaction, types::Json};

fn start(day: i64) -> i64 {
    day * 86_400_000 - 9 * 3_600_000
}
fn cutoff(db: &Db, uid: &str) -> i64 {
    let u = &db.users[uid];
    start(day(if u.registered() { u.created } else { now() }))
}

// One-time upgrade. Bound replay memory and use the same committed frames
// and one-based step numbers as a newly finished match.
pub(crate) async fn backfill_field_plays(tx: &Transaction<'_>) -> Result {
    let rooms = tx.bind("SELECT DISTINCT room FROM qk_hands", &[]).await?;
    let update = tx
        .prepare(
            "UPDATE qk_hands SET field_play=p.value FROM json_each($2) p
         WHERE room=$1 AND step=p.key::bigint",
        )
        .await?;
    loop {
        let chunk = tx.query_portal(&rooms, 8).await?;
        if chunk.is_empty() {
            break;
        }
        let ids = chunk.iter().map(|r| r.get(0)).collect::<Vec<String>>();
        let mut db = Db::default();
        play::postgres::rooms(tx, &mut db, &ids).await?;
        for id in ids {
            if let Some(game) = db.play.finished_score_sheet(&id) {
                let plays = super::tactics::classify(&game);
                tx.execute(&update, &[&id, &storage::document(plays)])
                    .await?;
            }
        }
    }
    Ok(())
}

pub(crate) async fn ratings(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    for r in tx
        .query(
            "SELECT uid,category,rating,deviation,volatility,games FROM qk_ratings WHERE
                uid=ANY($1)",
            &[&ids],
        )
        .await?
    {
        db.stats.ratings.entry(r.get(0)).or_default().insert(
            r.get(1),
            Rating {
                rating: r.get(2),
                deviation: r.get(3),
                volatility: r.get(4),
                games: r.get::<_, i64>(5) as usize,
            },
        );
    }
    Ok(())
}

async fn awards(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    for r in tx
        .query(
            "SELECT uid,badge,at_ms FROM qk_awards WHERE uid=ANY($1)",
            &[&ids],
        )
        .await?
    {
        db.stats
            .awards
            .entry(r.get(0))
            .or_default()
            .insert(r.get(1), r.get(2));
    }
    Ok(())
}

async fn discoveries(tx: &Transaction<'_>, db: &mut Db, numbers: &[String]) -> Result {
    for r in tx
        .query(
            "SELECT number,uid FROM qk_discoveries WHERE number=ANY($1)",
            &[&numbers],
        )
        .await?
    {
        db.stats.first.insert(r.get(0), r.get(1));
    }
    Ok(())
}

fn logs(db: &mut Db, rows: Vec<Row>) {
    for r in rows {
        db.stats
            .logs
            .entry(r.get("uid"))
            .or_default()
            .push(Encounter {
                at: r.get("at_ms"),
                kind: r.get("kind"),
                number: r.get("number"),
                prime: r.get("prime"),
                cards: r.get("cards"),
                link: r.get("link"),
                hnp: r.get("hnp"),
                discovery: r.get("discovery"),
            });
    }
}

enum Hands<'a> {
    Summary,
    All,
    Number(&'a str),
}

async fn games(tx: &Transaction<'_>, db: &mut Db, ids: &[String], hands: Hands<'_>) -> Result {
    if ids.is_empty() {
        return Ok(());
    }
    let mut games = vec![];
    let mut index = HashMap::new();
    for r in tx
        .query(
            "SELECT m.*,r.access,r.turn_summary FROM qk_matches m JOIN qk_rooms r ON m.room=r.id
            WHERE m.room=ANY($1) ORDER BY seq",
            &[&ids],
        )
        .await?
    {
        let id: String = r.get("room");
        if r.get::<_, &str>("access") == "public" {
            db.stats.public.insert(id.clone());
        }
        if let Some(Json(summary)) = r.try_get("turn_summary")? {
            db.stats.summaries.insert(id.clone(), summary);
        }
        index.insert(id.clone(), games.len());
        games.push(Match {
            id,
            at: r.get("finished_ms"),
            players: vec![],
            places: vec![],
            preset: r.get("preset"),
            label: r.try_get::<_, Json<_>>("label")?.0,
            ranked: r.get("ranked"),
            official: r.get("official"),
            team: r.get("team"),
            deltas: HashMap::new(),
            points: HashMap::new(),
            hands: vec![],
            plays: r.get::<_, Option<i64>>("plays").map(|v| v as usize),
            left: vec![],
        });
    }
    for r in tx
        .query(
            "SELECT * FROM qk_results WHERE room=ANY($1) ORDER BY room,position",
            &[&ids],
        )
        .await?
    {
        let g = &mut games[index[r.get::<_, &str>("room")]];
        let p: String = r.get("actor");
        if let Some(place) = r.get::<_, Option<i32>>("place") {
            g.places.push(place as usize);
        }
        if let Some(delta) = r.get("delta") {
            g.deltas.insert(p.clone(), delta);
        }
        if let Some(points) = r.get("points") {
            g.points.insert(p.clone(), points);
        }
        if r.get::<_, bool>("departed") {
            g.left.push(p.clone());
        }
        g.players.push(p);
    }
    // History falls back to counting hands for older summaries without a play count.
    let legacy;
    let (rooms, number) = match hands {
        Hands::All => (ids, None),
        Hands::Number(n) => (ids, Some(n)),
        Hands::Summary => {
            legacy = games
                .iter()
                .filter(|g| g.plays.is_none())
                .map(|g| g.id.clone())
                .collect::<Vec<_>>();
            (legacy.as_slice(), None)
        }
    };
    if !rooms.is_empty() {
        let rows = match number {
            Some(value) => {
                tx.query(
                    "SELECT * FROM qk_hands WHERE room=ANY($1) AND number=$2 AND NOT
                        penalty
                    ORDER BY room,step",
                    &[&rooms, &value],
                )
                .await?
            }
            None => {
                tx.query(
                    "SELECT * FROM qk_hands WHERE room=ANY($1) ORDER BY room,step",
                    &[&rooms],
                )
                .await?
            }
        };
        for r in rows {
            games[index[r.get::<_, &str>("room")]].hands.push(Hand {
                uid: r.get("actor"),
                number: r.get("number"),
                prime: r.get("prime"),
                cards: r.get("cards"),
                penalty: r.get("penalty"),
                out: r.get("went_out"),
                factors: r.get("factors"),
                used_joker: r.get("used_joker"),
                revolution: r.get("revolution"),
                cut: r.get("cut"),
                after_draw: r.get("after_draw"),
                step: r.get::<_, i64>("step") as usize,
                field_play: r.try_get::<_, Option<Json<_>>>("field_play")?.map(|x| x.0),
            });
        }
    }
    db.stats
        .games
        .extend(games.into_iter().map(crate::Shared::from));
    Ok(())
}

pub(crate) async fn transfer(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    let today = start(day(now()));
    logs(
        db,
        tx.query(
            "SELECT * FROM qk_encounters WHERE uid=$1 AND at_ms>=$2 ORDER BY seq",
            &[&uid, &today],
        )
        .await?,
    );
    let ids = tx
        .query(
            "SELECT m.room FROM qk_results r JOIN qk_matches m USING(room) WHERE actor=$1
                AND finished_ms>=$2 AND m.preset=ANY($3)",
            &[&uid, &today, &PRESETS.as_slice()],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect::<Vec<_>>();
    games(tx, db, &ids, Hands::All).await?;
    // The match summary alone lacks draws and timeouts. Only today's guest
    // games need the original committed positions for a registration.
    play::postgres::rooms(tx, db, &ids).await?;
    let mut numbers = super::logs(db, uid)
        .iter()
        .filter(|e| e.prime && e.kind == "play")
        .map(|e| e.number.clone())
        .collect::<Vec<_>>();
    numbers.extend(
        db.stats
            .games
            .iter()
            .flat_map(|g| &g.hands)
            .filter(|h| h.uid == uid && h.prime && !h.penalty)
            .map(|h| h.number.clone()),
    );
    discoveries(tx, db, &numbers).await?;
    prior_plays(tx, db, &numbers).await
}

// Configured tables are self-reported in the book, so use server match
// records for achievements. Guests only claim a number on registration.
async fn prior_plays(tx: &Transaction<'_>, db: &mut Db, numbers: &[String]) -> Result {
    for r in tx
        .query(
            "SELECT DISTINCT n FROM unnest($1::text[]) n WHERE EXISTS (
            SELECT 1 FROM qk_hands h JOIN qk_matches m USING(room) JOIN qk_users u ON u.id=h.actor
            WHERE h.number=n AND h.prime AND NOT h.penalty AND m.preset=ANY($2)
            AND (u.deleted OR (u.handle<>'' AND m.finished_ms >=
                ((u.created_ms + 32400000) / 86400000) * 86400000 - 32400000)))",
            &[&numbers, &PRESETS.as_slice()],
        )
        .await?
    {
        db.stats.prior_awards.seen.insert(r.get(0));
    }
    Ok(())
}

pub(crate) async fn prepare(
    tx: &Transaction<'_>,
    db: &mut Db,
    players: &[String],
    numbers: &[String],
) -> Result {
    ratings(tx, db, players).await?;
    awards(tx, db, players).await?;
    if numbers.is_empty() {
        return Ok(());
    }
    discoveries(tx, db, numbers).await?;
    prior_plays(tx, db, numbers).await?;
    // Check each player's first play of a prime independently of badge progress.
    logs(
        db,
        tx.query(
            "SELECT * FROM qk_encounters WHERE uid=ANY($1) AND hnp AND number=ANY($2) ORDER BY seq",
            &[&players, &numbers],
        )
        .await?,
    );
    let members: Vec<_> = players
        .iter()
        .filter(|id| db.users.get(*id).is_some_and(|u| u.registered()))
        .collect();
    let cutoffs: Vec<_> = members.iter().map(|id| cutoff(db, id)).collect();
    // At most 100 distinct primes per player, prioritizing the complete set
    // of one- and two-card targets even with an alternate radix.
    for row in tx
        .query(
            "SELECT p.uid,q.number,q.short FROM unnest($1::text[], $2::bigint[]) p(uid,since_ms)
        CROSS JOIN LATERAL (
            SELECT h.number, bool_or(h.number=ANY($4) AND octet_length(h.cards) BETWEEN 1 AND 2
                AND strpos(h.cards,'X')=0) AS short
            FROM qk_results r JOIN qk_matches m USING(room) JOIN qk_hands h USING(room)
            WHERE r.actor=p.uid AND h.actor=p.uid AND m.finished_ms>=p.since_ms
                AND m.preset=ANY($3) AND h.prime AND NOT h.penalty
            GROUP BY h.number ORDER BY short DESC LIMIT 100
        ) q",
            &[&members, &cutoffs, &PRESETS.as_slice(), &*SHORT_PRIMES],
        )
        .await?
    {
        db.stats
            .prior_awards
            .collections
            .entry(row.get(0))
            .or_default()
            .add(row.get(1), row.get(2));
    }
    Ok(())
}

pub(crate) async fn profile(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    let ids = [uid.to_owned()];
    ratings(tx, db, &ids).await?;
    awards(tx, db, &ids).await?;
    // Registration initializes the badge map even before the first unlock.
    if db.users[uid].registered() {
        db.stats.awards.entry(uid.into()).or_default();
    }
    let games = tx
        .query_one(
            "SELECT count(*),count(*) FILTER(WHERE won) FROM qk_results JOIN qk_matches
                USING(room)
            WHERE actor=$1 AND finished_ms>=$2",
            &[&uid, &cutoff(db, uid)],
        )
        .await?;
    let counts = tx
        .query_one(
            "SELECT count(*),count(*) FILTER(WHERE discovery) FROM qk_encounters WHERE
                uid=$1 AND hnp",
            &[&uid],
        )
        .await?;
    db.stats.totals.insert(
        uid.into(),
        [games.get(0), games.get(1), counts.get(0), counts.get(1)],
    );
    Ok(())
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result<Option<Reply>> {
    match op {
        "stats.profile" => {
            profile(tx, db, uid).await?;
            logs(
                db,
                tx.query(
                    "SELECT DISTINCT ON(number) * FROM qk_encounters WHERE uid=$1 AND
                        prime
                    AND length(number)<=3 AND at_ms>=$2 ORDER BY number,seq DESC",
                    &[
                        &uid,
                        &if db.users[uid].registered() {
                            i64::MIN
                        } else {
                            cutoff(db, uid)
                        },
                    ],
                )
                .await?,
            );
        }
        "stats.book" | "stats.detail" | "stats.history" => {
            let handle = field(data, "handle");
            if !handle.is_empty() {
                storage::handles(tx, db, &[handle.to_owned()]).await?;
            }
            social::postgres::follows(tx, db, &[uid.to_owned()]).await?;
            match op {
                "stats.history" => return Ok(Some(views::history(tx, db, uid, data).await?)),
                "stats.book" => return Ok(Some(views::book(tx, db, uid, data).await?)),
                _ => views::details(tx, db, uid, data).await?,
            }
        }
        "stats.numbers" | "stats.replies" => {
            return Ok(Some(
                views::numbers(tx, db, uid, data, op == "stats.replies").await?,
            ));
        }
        "stats.leaders" => return Ok(Some(views::leaders(tx, db, data).await?)),
        "stats.awards" => return Ok(Some(views::awards(tx, uid).await?)),
        _ => {}
    }
    Ok(None)
}

//! Indexed inputs for the shared stats projections. Live games just append
//! encounters. A finish needs only the last five games and badge evidence.
mod save;
mod views;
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
            "SELECT m.*,r.access FROM qk_matches m JOIN qk_rooms r ON m.room=r.id
            WHERE m.room=ANY($1) ORDER BY seq",
            &[&ids],
        )
        .await?
    {
        let id: String = r.get("room");
        if r.get::<_, &str>("access") == "public" {
            db.stats.public.insert(id.clone());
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
    // Older summaries have no play count. Only those need to fall back to
    // counting hands for history and early-exit detection.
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
            });
        }
    }
    db.stats
        .games
        .extend(games.into_iter().map(crate::Shared::from));
    Ok(())
}

async fn notes(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    for r in tx
        .query(
            "SELECT note FROM qk_notes WHERE uid=$1 ORDER BY position",
            &[&uid],
        )
        .await?
    {
        db.stats
            .notes
            .entry(uid.into())
            .or_default()
            .push(r.try_get::<_, Json<_>>(0)?.0);
    }
    Ok(())
}

pub(crate) async fn transfer(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    let today = start(day(now()));
    notes(tx, db, uid).await?;
    logs(
        db,
        tx.query(
            "SELECT * FROM qk_encounters WHERE uid=$1 AND at_ms>=$2 ORDER BY seq",
            &[&uid, &today],
        )
        .await?,
    );
    let numbers = super::logs(db, uid)
        .iter()
        .filter(|e| e.prime && e.kind == "play")
        .map(|e| e.number.clone())
        .collect::<Vec<_>>();
    discoveries(tx, db, &numbers).await?;
    let ids = tx
        .query(
            "SELECT m.room FROM qk_results r JOIN qk_matches m USING(room) WHERE actor=$1
                AND finished_ms>=$2",
            &[&uid, &today],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect::<Vec<_>>();
    games(tx, db, &ids, Hands::All).await
}

pub(crate) async fn prepare(
    tx: &Transaction<'_>,
    db: &mut Db,
    players: &[String],
    numbers: &[String],
) -> Result {
    ratings(tx, db, players).await?;
    awards(tx, db, players).await?;
    discoveries(tx, db, numbers).await?;
    let mut candidates = numbers.to_vec();
    for n in numbers
        .iter()
        .filter_map(|s| s.parse::<num_bigint::BigUint>().ok())
    {
        candidates.push((&n + 2u8).to_string());
        if n > 2u8.into() {
            candidates.push((n - 2u8).to_string());
        }
    }
    // Previous badges persist. Check new primes and their twins, the first
    // hundred HNPs and distinct two-card recipes, not the whole log.
    logs(
        db,
        tx.query(
            "WITH evidence AS (
            SELECT seq FROM qk_encounters WHERE uid=ANY($1) AND hnp AND number=ANY($2)
            UNION SELECT q.seq FROM unnest($1::text[]) AS p(id) CROSS JOIN LATERAL
                (SELECT seq FROM qk_encounters WHERE uid=p.id AND hnp LIMIT 100) q
            UNION SELECT min(seq) FROM qk_encounters WHERE uid=ANY($1) AND kind='play'
                AND prime
                AND octet_length(cards)=2 AND strpos(cards,'X')=0 GROUP BY uid,number
            ) SELECT e.* FROM qk_encounters e JOIN evidence USING(seq) ORDER BY seq",
            &[&players, &candidates],
        )
        .await?,
    );
    let rooms = tx
        .query(
            "SELECT DISTINCT q.room FROM unnest($1::text[]) AS p(id)
            CROSS JOIN LATERAL (SELECT room FROM qk_results
                WHERE actor=p.id ORDER BY match_seq DESC LIMIT 5) q",
            &[&players],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect::<Vec<_>>();
    games(tx, db, &rooms, Hands::Summary).await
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

async fn votes(tx: &Transaction<'_>, db: &mut Db, uid: &str, ids: &[String]) -> Result {
    for row in tx
        .query(
            "SELECT room,count(*),bool_or(uid=$1) FROM qk_stars WHERE room=ANY($2) GROUP
                BY room",
            &[&uid, &ids],
        )
        .await?
    {
        db.stats
            .votes
            .insert(row.get(0), row.get::<_, i64>(1) as usize);
        if row.get::<_, bool>(2) {
            db.stats
                .stars
                .entry(uid.into())
                .or_default()
                .insert(row.get(0));
        }
    }
    for row in tx
        .query("SELECT room FROM qk_hall WHERE room=ANY($1)", &[&ids])
        .await?
    {
        db.stats.hall.insert(row.get(0));
    }
    Ok(())
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result<Option<Reply>> {
    let id = field(data, "id");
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
        "stats.note" | "stats.notes" => {
            notes(tx, db, uid).await?;
            if op == "stats.notes" {
                return Ok(Some(views::notes(tx, db, uid, data).await?));
            }
            let ids = [id.to_owned()];
            play::postgres::rooms(tx, db, &ids).await?;
            play::postgres::audience(tx, db, &ids).await?;
        }
        "stats.star" | "stats.hall" => {
            let ids = [id.to_owned()];
            games(tx, db, &ids, Hands::Summary).await?;
            votes(tx, db, uid, &ids).await?;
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
        "stats.numbers" => return Ok(Some(views::numbers(tx, db, uid, data).await?)),
        "stats.leaders" => return Ok(Some(views::leaders(tx, db, data).await?)),
        "stats.awards" => return Ok(Some(views::awards(tx, uid).await?)),
        _ => {}
    }
    Ok(None)
}

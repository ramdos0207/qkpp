use super::*;
use crate::stats::{self, views::target};
use serde_json::json;

async fn participants(tx: &Transaction<'_>, db: &mut Db) -> Result {
    let ids = db
        .stats
        .games
        .iter()
        .flat_map(|g| g.players.iter().cloned())
        .collect::<Vec<_>>();
    storage::users(tx, db, &ids).await
}

pub(super) async fn history(
    tx: &Transaction<'_>,
    db: &Db,
    uid: &str,
    data: &Value,
) -> Result<Reply> {
    // Validate the search even when the result is empty.
    if let Err(err) = stats::history::history(db, uid, data) {
        return Ok(Err(err));
    }
    let handle = field(data, "handle");
    let owner = if handle.is_empty() {
        uid
    } else {
        &db.users.values().find(|u| u.handle == handle).unwrap().id
    };
    let portal = if data["archive"] == true {
        tx.bind(
            "SELECT room FROM (SELECT room FROM qk_stars UNION SELECT room FROM qk_hall) a
            JOIN qk_matches USING(room) JOIN qk_rooms ON id=room
            WHERE access='public' ORDER BY seq DESC",
            &[],
        )
        .await?
    } else {
        tx.bind(
            "SELECT room FROM qk_results JOIN qk_matches USING(room)
            WHERE actor=$1 AND finished_ms>=$2 ORDER BY match_seq DESC",
            &[&owner, &cutoff(db, owner)],
        )
        .await?
    };
    let search = !data["search"].is_null();
    let limit = if search { 8 } else { 256 };
    let mut result = vec![];
    loop {
        let chunk = tx.query_portal(&portal, limit).await?;
        if chunk.is_empty() {
            break;
        }
        let ids = chunk.iter().map(|r| r.get(0)).collect::<Vec<_>>();
        let mut page = db.clone();
        let hands = if search { Hands::All } else { Hands::Summary };
        games(tx, &mut page, &ids, hands).await?;
        participants(tx, &mut page).await?;
        votes(tx, &mut page, uid, &ids).await?;
        let reply = if search {
            play::postgres::rooms(tx, &mut page, &ids).await?;
            play::postgres::audience(tx, &mut page, &ids).await?;
            // Reconstructing and searching full games can be CPU intensive.
            let viewer = uid.to_owned();
            let query = data.clone();
            tokio::task::spawn_blocking(move || stats::history::history(&page, &viewer, &query))
                .await?
        } else {
            stats::history::history(&page, uid, data)
        };
        match reply {
            Ok(Value::Array(rows)) => result.extend(rows),
            other => return Ok(other),
        }
        if chunk.len() < limit as usize {
            break;
        }
    }
    Ok(Ok(Value::Array(result)))
}

pub(super) async fn notes(tx: &Transaction<'_>, db: &Db, uid: &str, data: &Value) -> Result<Reply> {
    let id = field(data, "id");
    let list = db
        .stats
        .notes
        .get(uid)
        .into_iter()
        .flat_map(|v| v.iter())
        .filter(|n| id.is_empty() || n.id == id)
        .collect::<Vec<_>>();
    let mut rows = vec![];
    for chunk in list.rchunks(8) {
        let ids = chunk.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let mut page = db.clone();
        page.stats.notes.insert(
            uid.into(),
            chunk
                .iter()
                .map(|n| (**n).clone())
                .collect::<Vec<_>>()
                .into(),
        );
        play::postgres::rooms(tx, &mut page, &ids).await?;
        play::postgres::audience(tx, &mut page, &ids).await?;
        match stats::notes::list(&page, uid, data) {
            Ok(Value::Array(notes)) => rows.extend(notes),
            other => return Ok(other),
        }
    }
    Ok(Ok(Value::Array(rows)))
}

pub(super) async fn details(tx: &Transaction<'_>, db: &mut Db, uid: &str, data: &Value) -> Result {
    let Ok(person) = target(db, uid, data, "book").map(str::to_owned) else {
        return Ok(());
    };
    let number = field(data, "number");
    discoveries(tx, db, &[number.to_owned()]).await?;
    if let Some(id) = db.stats.first.get(number).cloned() {
        storage::users(tx, db, &[id]).await?;
    }
    logs(
        db,
        tx.query(
            "SELECT * FROM qk_encounters WHERE uid=$1 AND number=$2 ORDER BY seq",
            &[&person, &number],
        )
        .await?,
    );
    let mut ids = stats::logs(db, &person)
        .iter()
        .filter_map(|e| {
            e.link
                .strip_prefix("/replay/")
                .and_then(|s| s.split('/').next())
        })
        .map(String::from)
        .collect::<Vec<_>>();
    ids.extend(
        tx.query(
            "SELECT h.room FROM qk_hands h JOIN qk_matches USING(room) JOIN qk_rooms ON
                id=room
            WHERE number=$1 AND NOT penalty AND access='public' ORDER BY seq DESC LIMIT
                100",
            &[&number],
        )
        .await?
        .iter()
        .map(|r| r.get::<_, String>(0)),
    );
    ids.sort_unstable();
    ids.dedup();
    games(tx, db, &ids, Hands::Number(number)).await?;
    participants(tx, db).await
}

pub(super) async fn book(tx: &Transaction<'_>, db: &Db, uid: &str, data: &Value) -> Result<Reply> {
    let person = match target(db, uid, data, "book") {
        Ok(id) => id,
        Err(e) => return Ok(Err(e)),
    };
    let all = data["scope"] == "all";
    let confirmed = db.users[person].registered() || db.users[person].deleted;
    let since = if confirmed {
        i64::MIN
    } else {
        cutoff(db, person)
    };
    let mut pairs = stats::two_cards();
    let total = pairs.len();
    let mut entries = vec![];
    for r in tx
        .query(
            "SELECT
                number,bool_or(prime),max(at_ms),count(*),bool_or(hnp),bool_or(discovery),
            array_agg(DISTINCT kind),array_agg(DISTINCT cards) FILTER(WHERE kind='play'
                AND cards<>''),
            bool_or(kind='play' AND prime AND octet_length(cards)=2 AND
                strpos(cards,'X')=0)
            FROM qk_encounters e JOIN qk_users u ON id=e.uid
            WHERE CASE WHEN $1 THEN kind IN ('play','miss') AND (handle<>'' OR deleted)
                ELSE uid=$2 AND at_ms>=$3 AND ($4 OR kind IN
                    ('play','offline','seen','miss')) END
            GROUP BY number ORDER BY max(at_ms) DESC,length(number) DESC,number COLLATE
                \"C\" DESC",
            &[&all, &person, &since, &(uid == person)],
        )
        .await?
    {
        let number: &str = r.get(0);
        if (all || confirmed) && r.get::<_, bool>(8) {
            pairs.remove(number);
        }
        entries.push(json!({"number":number,"prime":r.get::<_,bool>(1),"last":r.get::<_,i64>(2),
            "count":r.get::<_,i64>(3),"hnp":r.get::<_,bool>(4),"discovery":r.get::<_,bool>(5),
            "kinds":r.get::<_,Vec<String>>(6),"recipes":r.get::<_,Option<Vec<String>>>(7).unwrap_or_default()}));
    }
    let mut missing = pairs.into_iter().collect::<Vec<_>>();
    missing.sort_by_key(|s| s.parse::<u32>().unwrap());
    Ok(Ok(
        json!({"entries":entries,"missing":missing,"total":total,"owner":social::identity(db,person)}),
    ))
}

pub(super) async fn awards(tx: &Transaction<'_>, uid: &str) -> Result<Reply> {
    let total: i64 = tx
        .query_one(
            "SELECT count(*) FROM qk_users WHERE handle<>'' AND NOT deleted",
            &[],
        )
        .await?
        .get(0);
    let mut badges = HashMap::new();
    for r in tx
        .query(
            "SELECT badge,count(*),max(at_ms) FILTER(WHERE uid=$1) FROM qk_awards
            JOIN qk_users ON id=uid WHERE handle<>'' AND NOT deleted GROUP BY badge",
            &[&uid],
        )
        .await?
    {
        badges.insert(
            r.get::<_, String>(0),
            (r.get::<_, i64>(1), r.get::<_, Option<i64>>(2)),
        );
    }
    Ok(Ok(Value::Array(stats::BADGES.iter().enumerate().map(|(i, (name, description))| {
        let (count, at) = badges.get(*name).copied().unwrap_or_default();
        let secret = i >= 10 && at.is_none();
        json!({"name":if secret{"？？？"}else{name},"description":if secret{"隠し実績"}else{description},
            "at":at,"total":total,"count":count})
    }).collect())))
}

pub(super) async fn leaders(tx: &Transaction<'_>, db: &mut Db, data: &Value) -> Result<Reply> {
    let key = stats::views::leaderboard_key(data);
    let largest = tx
        .query(
            "SELECT uid,number FROM (SELECT DISTINCT ON(uid) uid,handle,number FROM
                qk_encounters
            JOIN qk_users ON id=uid WHERE hnp AND handle<>'' AND NOT deleted
            ORDER BY uid,length(number) DESC,number COLLATE \"C\" DESC) a
            ORDER BY length(number) DESC,number COLLATE \"C\" DESC,handle COLLATE \"C\"
                LIMIT 100",
            &[],
        )
        .await?;
    let counts = tx
        .query(
            "SELECT uid,count(*) FROM qk_encounters JOIN qk_users ON id=uid
            WHERE hnp AND handle<>'' AND NOT deleted GROUP BY uid,handle ORDER BY
                count(*) DESC,handle COLLATE \"C\" LIMIT 100",
            &[],
        )
        .await?;
    let ratings = tx
        .query(
            "SELECT uid,rating FROM qk_ratings JOIN qk_users ON id=uid
            WHERE category=$1 AND handle<>'' AND NOT deleted ORDER BY
                round(rating::numeric) DESC,handle COLLATE \"C\" LIMIT 100",
            &[&key],
        )
        .await?;
    let puzzles = tx
        .query(
            "SELECT uid,rating,solved FROM qk_students JOIN qk_users ON id=uid
            WHERE handle<>'' AND NOT deleted ORDER BY rating DESC,solved DESC,handle
                LIMIT 100",
            &[],
        )
        .await?;
    let people = largest
        .iter()
        .chain(&counts)
        .chain(&ratings)
        .chain(&puzzles)
        .map(|r| r.get(0))
        .collect::<Vec<_>>();
    storage::users(tx, db, &people).await?;
    let identity = |r: &Row| social::identity(db, r.get(0));
    let lists = |rows: &[Row], value: fn(&Row) -> Value| {
        rows.iter()
            .map(|r| (value(r), identity(r)))
            .collect::<Vec<_>>()
    };
    let puzzles = puzzles.iter().map(|r| {
        let u = &db.users[r.get::<_, &str>(0)];
        json!({"id":u.id,"name":u.name,"handle":u.handle,"rating":r.get::<_,i32>(1),"solved":r.get::<_,i32>(2)})
    }).collect::<Vec<_>>();
    Ok(Ok(
        json!({"largest":lists(&largest,|r|json!(r.get::<_,&str>(1))),
        "counts":lists(&counts,|r|json!(r.get::<_,i64>(1))),
        "ratings":lists(&ratings,|r|json!(r.get::<_,f64>(1).round() as i64)),"puzzles":puzzles}),
    ))
}

pub(super) async fn numbers(
    tx: &Transaction<'_>,
    db: &Db,
    uid: &str,
    data: &Value,
) -> Result<Reply> {
    let all = data["scope"] == "all";
    let preset = field(data, "preset");
    let people = data["people"]
        .as_u64()
        .unwrap_or_default()
        .min(i32::MAX as u64) as i32;
    let kind = field(data, "matchType");
    let days = data["days"].as_i64().unwrap_or_default();
    if !matches!(days, 0 | 7 | 30 | 365)
        || !matches!(kind, "" | "human" | "bot" | "rated" | "casual")
    {
        return Ok(Err("成績の対象と期間を選び直してください。".into()));
    }
    let since = if days == 0 {
        i64::MIN
    } else {
        start(day(now()) + 1 - days)
    };
    let games_since = if all {
        since
    } else {
        since.max(cutoff(db, uid))
    };
    let logs_since = if db.users[uid].registered() {
        since
    } else {
        games_since
    };
    let extra = !all && preset.is_empty() && people == 0 && kind.is_empty();
    let row = tx
        .query_one(
            include_str!("numbers.sql"),
            &[
                &uid,
                &all,
                &preset,
                &people,
                &kind,
                &games_since,
                &logs_since,
                &(extra && data["onsite"] == true),
                &(extra && data["imports"] == true),
            ],
        )
        .await?;
    Ok(Ok(row.try_get(0)?))
}

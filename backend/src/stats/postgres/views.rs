use super::*;
use crate::stats::{
    self,
    history::{Filter, PAGE},
    views::target,
};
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
    let all = data["scope"] == "all";
    let cards = data["firstCards"].as_i64();
    let filter = match Filter::parse(data) {
        Ok(filter) => filter,
        Err(e) => return Ok(Err(e)),
    };
    // Preselect matching actors once, then check the visible (possibly
    // anonymized) names in the shared projection. Guest and hidden labels
    // depend on both the viewer and the match.
    let actors = if filter.q.is_empty()
        || ["ゲスト", "非公開"].iter().any(|s| s.contains(&filter.q))
    {
        None
    } else {
        let candidates = tx.query(
            "SELECT id, name, handle FROM qk_users
             UNION ALL SELECT DISTINCT actor, substr(actor,5), '' FROM qk_results WHERE actor LIKE 'bot:%'",
            &[],
        ).await?;
        Some(
            candidates
                .into_iter()
                .filter(|row| {
                    [1, 2]
                        .iter()
                        .any(|i| row.get::<_, &str>(*i).to_lowercase().contains(&filter.q))
                })
                .map(|row| row.get::<_, String>(0))
                .collect::<Vec<_>>(),
        )
    };
    // Use the same ordering for the cursor and each projected chunk. The
    // second key is unique even with equal turn counts or identical dates.
    // A limit is safe only if all remaining rows already match. Otherwise
    // fetch chunks until the visible name, outcome and move checks pass.
    let search = !data["search"].is_null();
    let sql_limit =
        (!search && filter.q.is_empty() && filter.outcome.is_empty()).then_some(PAGE as i32);
    let portal = tx
        .bind(
            include_str!("history.sql"),
            &[
                &all,
                &owner,
                &cutoff(db, owner),
                &(owner == uid),
                &filter.sort,
                &social::visible(db, uid, owner, "history"),
                &field(data, "before"),
                &cards,
                &filter.preset,
                &filter.players,
                &filter.ranked,
                &filter.casual,
                &filter.against,
                &filter.custom,
                &filter.start,
                &filter.end,
                &(data["search"]["numericOnly"] == true),
                &(data["search"]["by"] == "self"),
                &(data["search"]["cards"].as_i64().unwrap_or(0) as i32),
                &actors,
                &sql_limit,
            ],
        )
        .await?;
    let mut query = data.clone();
    if let Some(obj) = query.as_object_mut() {
        obj.remove("before");
    }
    let limit = if search { 8 } else { PAGE as i32 };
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
        let reply = if search {
            play::postgres::rooms(tx, &mut page, &ids).await?;
            play::postgres::audience(tx, &mut page, &ids).await?;
            // Reconstructing and searching full games can be CPU intensive.
            let viewer = uid.to_owned();
            let query = query.clone();
            tokio::task::spawn_blocking(move || stats::history::history(&page, &viewer, &query))
                .await?
        } else {
            stats::history::history(&page, uid, &query)
        };
        match reply {
            Ok(Value::Array(rows)) => result.extend(rows),
            other => return Ok(other),
        }
        if result.len() >= PAGE {
            result.truncate(PAGE);
            break;
        }
        if chunk.len() < limit as usize {
            break;
        }
    }
    Ok(Ok(Value::Array(result)))
}

pub(super) async fn details(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    data: &Value,
) -> Result<Reply> {
    let person = match target(db, uid, data, "book") {
        Ok(person) => person.to_owned(),
        Err(e) => return Ok(Err(e)),
    };
    let offset = match stats::views::detail_offset(data) {
        Ok(offset) => offset as i32,
        Err(e) => return Ok(Err(e)),
    };
    let number = field(data, "number");
    discoveries(tx, db, &[number.to_owned()]).await?;
    if let Some(id) = db.stats.first.get(number).cloned() {
        storage::users(tx, db, &[id]).await?;
    }
    // Apply visibility before counting, paging or looking up links. Keep
    // the earliest encounter and achieved recipes independent of the page.
    let since = if db.users[&person].registered() {
        i64::MIN
    } else {
        cutoff(db, &person)
    };
    let visible = "FROM qk_encounters WHERE uid=$1 AND number=$2 AND at_ms>=$3
        AND ($4 OR kind IN ('play','seen','miss'))";
    let own = person == uid;
    let totals = tx.query_one(format!("SELECT count(*),
        array_agg(DISTINCT cards COLLATE \"C\" ORDER BY cards COLLATE \"C\") FILTER (WHERE kind='play' AND cards<>'')
        {visible}").as_str(),
        &[&person,&number,&since,&own]).await?;
    let page = format!(
        "(SELECT *,0 AS part {visible} ORDER BY seq LIMIT 1)
         UNION ALL
         (SELECT *,1 AS part {visible} ORDER BY seq DESC LIMIT $5::integer OFFSET $6::integer)
         ORDER BY part,seq DESC"
    );
    let rows = tx
        .query(
            page.as_str(),
            &[
                &person,
                &number,
                &since,
                &own,
                &(stats::views::DETAIL_PAGE as i32),
                &offset,
            ],
        )
        .await?;
    logs(db, rows);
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
    participants(tx, db).await?;
    let records = stats::logs(db, &person);
    let personal = records
        .iter()
        .skip(1)
        .map(|e| stats::views::encounter_row(db, uid, &person, e))
        .collect::<Vec<_>>();
    Ok(Ok(stats::views::detail_page(
        db,
        uid,
        &person,
        number,
        &personal,
        records.first(),
        json!({"total":totals.get::<_,i64>(0),"recipes":totals.get::<_,Option<Vec<String>>>(1).unwrap_or_default()}),
    )))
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
    // Only the anonymous site-wide aggregate is shared. The owner and
    // authorization always come from the requesting transaction.
    let load = || async {
        let rows = tx.query(
            "SELECT number,bool_or(prime),max(at_ms),count(*),bool_or(hnp),bool_or(discovery),
                array_agg(DISTINCT kind),array_agg(DISTINCT cards) FILTER(WHERE kind='play' AND cards<>''),
                min(at_ms), (array_agg(kind ORDER BY at_ms,seq))[1]
             FROM qk_encounters e JOIN qk_users u ON id=e.uid
             WHERE CASE WHEN $1 THEN kind IN ('play','miss') AND (handle<>'' OR deleted)
                ELSE uid=$2 AND at_ms>=$3 AND ($4 OR kind IN ('play','seen','miss')) END
             GROUP BY number",
            &[&all,&person,&since,&(uid==person)],
        ).await?;
        tokio::task::spawn_blocking(move || {
            let entries = rows
                .into_iter()
                .map(|r| stats::book::Entry {
                    number: r.get(0),
                    prime: r.get(1),
                    last: r.get(2),
                    count: r.get(3),
                    hnp: r.get(4),
                    discovery: r.get(5),
                    kinds: r.get::<_, Vec<String>>(6).into_iter().collect(),
                    recipes: r
                        .get::<_, Option<Vec<String>>>(7)
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
                    first: r.get(8),
                    first_kind: r.get(9),
                })
                .collect();
            Ok::<_, storage::Failure>(stats::BookIndex::new(entries, all || confirmed))
        })
        .await?
    };
    let personal;
    let index = if all {
        db.site_book.get_or_try_init(load).await?
    } else {
        personal = load().await?;
        &personal
    };
    Ok(index.project(social::identity(db, person), data))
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
    Ok(Ok(stats::awards::list(total, |name| {
        badges.get(name).copied().unwrap_or_default()
    })))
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
    replies: bool,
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
    if replies {
        let query = match stats::tactics::ReplyQuery::parse(data) {
            Ok(q) => q,
            Err(e) => return Ok(Err(e)),
        };
        let row = tx
            .query_one(
                concat!(include_str!("hands.sql"), include_str!("replies.sql")),
                &[
                    &uid,
                    &all,
                    &preset,
                    &people,
                    &kind,
                    &games_since,
                    &query.size,
                    &query.term,
                    &query.by_value,
                    &query.offset,
                ],
            )
            .await?;
        return Ok(Ok(row.try_get(0)?));
    }
    let aggregate = async |actor: &str| -> Result<Value> {
        let row = tx
            .query_one(
                concat!(include_str!("hands.sql"), include_str!("numbers.sql")),
                &[&actor, &all, &preset, &people, &kind, &games_since],
            )
            .await?;
        Ok(row.try_get(0)?)
    };
    if all && days == 0 && people == 0 && preset.is_empty() && kind.is_empty() {
        // Only the default, unfiltered report is shared. The win count
        // belongs to the viewer and comes from the covering actor index.
        let mut report = db
            .site_numbers
            .get_or_try_init(|| aggregate(""))
            .await?
            .clone();
        let wins = tx
            .query_one(
                "SELECT count(*) FROM qk_results WHERE actor=$1 AND won",
                &[&uid],
            )
            .await?;
        report["wins"] = json!(wins.get::<_, i64>(0));
        Ok(Ok(report))
    } else {
        Ok(Ok(aggregate(uid).await?))
    }
}

use super::*;
use crate::{
    social,
    storage::{self, Result},
};
use tokio_postgres::{Transaction, types::Json};

async fn fetch(tx: &Transaction<'_>, db: &mut Db, ids: &[String], summaries: bool) -> Result {
    let keys = ids
        .iter()
        .filter(|id| !db.events.list.iter().any(|e| e.id == **id))
        .collect::<Vec<_>>();
    if keys.is_empty() {
        return Ok(());
    }
    let first = db.events.list.len();
    for r in tx
        .query(
            "SELECT event FROM qk_events WHERE id=ANY($1) ORDER BY seq",
            &[&keys],
        )
        .await?
    {
        db.events.list.push(r.try_get::<_, Json<_>>(0)?.0);
    }
    let keys = db.events.list[first..]
        .iter()
        .filter(|e| !summaries || e.status() == "playing")
        .map(|e| e.id.clone())
        .collect::<Vec<_>>();
    if keys.is_empty() {
        return Ok(());
    }
    let positions = db
        .events
        .list
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect::<std::collections::HashMap<_, _>>();
    for r in tx
        .query(
            "SELECT event,fixture FROM qk_fixtures WHERE event=ANY($1) ORDER BY
                event,position",
            &[&keys],
        )
        .await?
    {
        let i = positions[r.get::<_, &str>(0)];
        db.events.list[i].tables.push(r.try_get::<_, Json<_>>(1)?.0);
    }
    Ok(())
}

pub(crate) async fn for_rooms(tx: &Transaction<'_>, db: &mut Db, rooms: &[String]) -> Result {
    let ids = tx
        .query(
            "SELECT DISTINCT event FROM qk_fixtures WHERE room<>'' AND room=ANY($1)",
            &[&rooms],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect::<Vec<_>>();
    fetch(tx, db, &ids, false).await
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    let ids = match op {
        "events.create" => vec![],
        "events.list" => tx
            .query("SELECT id FROM qk_events", &[])
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect(),
        "delete" => tx
            .query(
                "SELECT id FROM qk_events WHERE (active AND owner=$1) OR event::jsonb->'hosts' ? $1
                OR EXISTS (SELECT 1 FROM json_array_elements(event->'chat') m WHERE m->>'uid'=$1)
                OR (active AND id IN
                (SELECT event FROM qk_entries WHERE uid=$1))",
                &[&uid],
            )
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect(),
        "events.table" | "events.forfeit" | "events.result" => vec![field(data, "eventId").into()],
        _ => vec![field(data, "id").into()],
    };
    fetch(tx, db, &ids, op == "events.list").await?;
    if matches!(op, "events.create" | "events.update") {
        if data.get("ruleTemplate").is_some() {
            play::postgres::load(tx, db, uid, "play.templates", data).await?;
        }
        social::postgres::rules(tx, db, uid, op, data).await?;
    }
    let mut users = vec![field(data, "uid").to_owned()];
    let mut clubs = vec![
        field(data, "club").to_owned(),
        field(&data["config"], "club").to_owned(),
    ];
    if let Some(list) = data["members"].as_array() {
        users.extend(list.iter().filter_map(|v| v.as_str().map(str::to_owned)));
    }
    for e in &db.events.list {
        users.push(e.owner.clone());
        users.extend(e.hosts.iter().cloned());
        if op == "events.get" {
            users.extend(e.chat.iter().map(|m| m.uid.clone()));
        }
        if let Some(setup) = &e.setup {
            clubs.push(setup.config.club.clone());
        }
        if op == "events.list" {
            // Before round one, summary() rechecks eligibility for checked-in
            // players, including events cancelled during registration.
            if e.round != 0 || e.checked.is_empty() {
                continue;
            }
            users.extend(e.checked.iter().cloned());
        } else {
            users.extend(e.entries.iter().cloned());
        }
        clubs.push(e.club.clone());
        clubs.extend(e.teams.iter().map(|t| t.club.clone()));
    }
    if op == "events.advance" {
        social::postgres::follows(tx, db, &users).await?;
    }
    storage::users(tx, db, &users).await?;
    social::postgres::rosters(tx, db, &clubs).await
}

pub(crate) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    if before.events.same(&db.events) {
        return Ok(());
    }
    for e in &db.events.list {
        let old = before.events.list.iter().find(|o| o.id == e.id);
        if old == Some(e) {
            continue;
        }
        let mut head = e.clone();
        head.tables.clear();
        tx.execute(
            "INSERT INTO qk_events(id,owner,active,event) VALUES($1,$2,$3,$4)
            ON CONFLICT(id) DO UPDATE SET owner=$2,active=$3,event=$4",
            &[
                &e.id,
                &e.owner,
                &(!e.ended && !e.cancelled),
                &crate::storage::document(head),
            ],
        )
        .await?;
        if old.is_none_or(|o| o.entries != e.entries) {
            tx.execute("DELETE FROM qk_entries WHERE event=$1", &[&e.id])
                .await?;
            tx.execute(
                "INSERT INTO qk_entries(event,uid) SELECT $1,unnest($2::text[])",
                &[
                    &e.id,
                    &e.entries
                        .iter()
                        .filter(|p| !e.bots.contains_key(*p))
                        .collect::<Vec<_>>(),
                ],
            )
            .await?;
        }
        for (i, table) in e.tables.iter().enumerate() {
            if old.and_then(|o| o.tables.get(i)) == Some(table) {
                continue;
            }
            tx.execute(
                "INSERT INTO qk_fixtures(id,event,position,room,fixture)
                    VALUES($1,$2,$3,$4,$5)
                ON CONFLICT(id) DO UPDATE SET room=$4,fixture=$5",
                &[
                    &table.id,
                    &e.id,
                    &(i as i32),
                    &table.room,
                    &crate::storage::document(table),
                ],
            )
            .await?;
        }
    }
    Ok(())
}

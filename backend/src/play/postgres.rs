//! The clock only sees live rooms. Load a completed replay (and, where
//! needed, its immediate neighbours) into the operation's private copy.
use super::*;
use crate::{
    events, social, stats,
    storage::{self, Result},
};
use tokio_postgres::{Transaction, types::Json};

pub(crate) async fn seed(tx: &Transaction<'_>, db: &mut Db, players: bool) -> Result {
    if players {
        storage::handles(tx, db, &seed::HANDLES.map(String::from)).await?;
    }
    // Only the existence of a match is needed, never the replay payload.
    let ids: Vec<_> = seed::SCHEDULE.iter().map(|game| &game.id).collect();
    for row in tx
        .query(
            "SELECT room,finished_ms FROM qk_matches WHERE room=ANY($1)",
            &[&ids],
        )
        .await?
    {
        db.stats.completed(row.get(0), row.get(1));
    }
    Ok(())
}

pub(crate) async fn live(tx: &Transaction<'_>, db: &mut Db) -> Result {
    let ids = tx
        .query("SELECT id FROM qk_rooms WHERE NOT finished", &[])
        .await?
        .into_iter()
        .map(|r| r.get(0))
        .collect::<Vec<String>>();
    rooms(tx, db, &ids).await
}

pub(crate) async fn rooms(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    let ids: Vec<_> = ids
        .iter()
        .filter(|id| !db.play.rooms.contains_key(*id))
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    for row in tx
        .query(
            "SELECT r.id,r.state,r.finished,m.finished_ms FROM qk_rooms r
            LEFT JOIN qk_matches m ON m.room=r.id WHERE r.id=ANY($1)",
            &[&ids],
        )
        .await?
    {
        let room: Room = row.try_get::<_, Json<_>>(1)?.0;
        if room.id != row.get::<_, String>(0) || room.done() != row.get::<_, bool>(2) {
            return Err("Inconsistent stored room".into());
        }
        if let Some(at) = row.get::<_, Option<i64>>(3) {
            db.stats.completed(room.id.clone(), at);
        }
        db.play.rooms.insert(room.id.clone(), room.into());
    }
    for r in tx
        .query(
            "SELECT room,uid,body,sent_ms,spectators FROM qk_chat WHERE room=ANY($1) ORDER
                BY room,position",
            &[&ids],
        )
        .await?
    {
        if let Some(room) = db.play.rooms.get_mut(r.get::<_, &str>(0)) {
            room.chat.push(Message {
                uid: r.get(1),
                body: r.get(2),
                at: r.get(3),
                spectators: r.get(4),
            });
        }
    }
    for r in tx
        .query(
            "SELECT room,uid FROM qk_invitations WHERE room=ANY($1)",
            &[&ids],
        )
        .await?
    {
        if let Some(room) = db.play.rooms.get_mut(r.get::<_, &str>(0)) {
            room.invited.push(r.get(1));
        }
    }
    Ok(())
}

pub(crate) async fn audience(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    let mut users = vec![];
    let mut clubs = vec![];
    for room in ids.iter().filter_map(|k| db.play.rooms.get(k)) {
        users.extend(room.players.iter().map(|p| p.uid.clone()));
        users.extend(room.chat.iter().map(|m| m.uid.clone()));
        if room.config.access == Access::Club {
            clubs.push(room.config.club.clone());
        }
    }
    storage::users(tx, db, &users).await?;
    social::postgres::rosters(tx, db, &clubs).await
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    if matches!(
        op,
        "play.templates" | "play.deleteTemplate" | "play.saveTemplate" | "play.applyTemplate"
    ) || data.get("template").is_some()
        || data.get("ruleTemplate").is_some()
    {
        for row in tx
            .query(
                "SELECT settings FROM qk_templates WHERE uid=$1 ORDER BY position",
                &[&uid],
            )
            .await?
        {
            db.play
                .templates
                .entry(uid.into())
                .or_default()
                .push(row.try_get::<_, Json<_>>(0)?.0);
        }
    }
    if matches!(op, "play.templates" | "play.deleteTemplate") {
        return Ok(());
    }
    if matches!(
        op,
        "play.create" | "play.config" | "play.bot" | "play.practice" | "play.solo" | "play.branch"
    ) {
        social::postgres::rules(tx, db, uid, op, data).await?;
    }
    let mut ids = vec![];
    if op == "play.lobby" {
        let hosts = db
            .play
            .rooms
            .values()
            .map(|r| r.host.clone())
            .collect::<Vec<_>>();
        storage::users(tx, db, &hosts).await?;
        social::postgres::memberships(tx, db, uid).await?;
        return social::postgres::follows(tx, db, &[uid.to_owned()]).await;
    } else if let Some(id) = data["id"].as_str() {
        ids.push(id.into());
        rooms(tx, db, &ids).await?;
        if matches!(op, "play.room" | "play.start" | "play.rematch")
            && let Some(room) = db.play.rooms.get(id)
        {
            let links: Vec<_> = room
                .rematch
                .iter()
                .chain(room.previous_id.iter())
                .cloned()
                .collect();
            rooms(tx, db, &links).await?;
            ids.extend(links);
        }
    }
    audience(tx, db, &ids).await?;
    if matches!(op, "play.create" | "play.config" | "play.applyTemplate") {
        let mut clubs = vec![
            string(data, "club").to_owned(),
            string(&data["config"], "club").to_owned(),
        ];
        if let Some(t) = db.play.templates.get(uid) {
            clubs.extend(t.iter().map(|t| t.config.club.clone()));
        }
        social::postgres::rosters(tx, db, &clubs).await?;
    }
    if !matches!(
        op,
        "play.leave"
            | "play.action"
            | "play.review"
            | "play.estimates"
            | "play.decisions"
            | "play.chat"
            | "play.hint"
    ) {
        let mut hosts = vec![uid.to_owned()];
        hosts.extend(
            ids.iter()
                .filter_map(|id| db.play.rooms.get(id))
                .map(|r| r.host.clone()),
        );
        social::postgres::follows(tx, db, &hosts).await?;
    }
    Ok(())
}

// Finish after the engine commits its last move to the staged room. Non-final
// moves never have to read ratings, badges, prior encounters or tournaments.
pub(crate) async fn conclude(tx: &Transaction<'_>, before: &mut Db, db: &mut Db) -> Result {
    let pending = std::mem::take(&mut db.pending.as_mut().unwrap().finished);
    if pending.is_empty() {
        return Ok(());
    }
    let mut players = vec![];
    let mut numbers = vec![];
    let mut tournaments = vec![];
    for id in &pending {
        let room = &db.play.rooms[id];
        players.extend(
            room.players
                .iter()
                .filter(|p| p.level == 0)
                .map(|p| p.uid.clone()),
        );
        if room.tournament {
            tournaments.push(id.clone());
        }
        if !room.practice
            && let Some(game) = room.record()
            && !game.settings.is_classic()
        {
            numbers.extend(
                game.log
                    .iter()
                    .map(|m| m.value.clone())
                    .filter(|s| !s.is_empty() && s != "X"),
            );
        }
    }
    players.sort();
    players.dedup();
    storage::users(tx, before, &players).await?;
    for id in &players {
        if let Some(u) = before.users.get(id) {
            db.users.entry(id.clone()).or_insert_with(|| u.clone());
        }
    }
    if !tournaments.is_empty() {
        events::postgres::for_rooms(tx, before, &tournaments).await?;
        events::postgres::for_rooms(tx, db, &tournaments).await?;
    }
    stats::postgres::prepare(tx, before, &players, &numbers).await?;
    // Completion is the first stats operation in a move or a clock tick.
    db.stats = before.stats.clone();
    for id in pending {
        let mut room = db.play.rooms[&id].clone();
        room.conclude(db);
        db.play.rooms.insert(id, room);
    }
    Ok(())
}

pub(crate) fn publish(live: &mut Db, mut staged: Play) {
    if !live.play.rooms.same(&staged.rooms) {
        staged.rooms.retain(|_, r| !r.done());
        live.play.rooms = staged.rooms;
    }
}

pub(crate) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    if !before.play.templates.same(&db.play.templates) {
        for uid in before.play.templates.keys().chain(
            db.play
                .templates
                .keys()
                .filter(|u| !before.play.templates.contains_key(*u)),
        ) {
            tx.execute("DELETE FROM qk_templates WHERE uid=$1", &[uid])
                .await?;
            for (index, t) in db.play.templates.get(uid).into_iter().flatten().enumerate() {
                tx.execute(
                    "INSERT INTO qk_templates(uid,id,position,settings)
                        VALUES($1,$2,$3,$4)",
                    &[uid, &t.id, &(index as i32), &crate::storage::document(t)],
                )
                .await?;
            }
        }
    }
    if db.play.rooms.same(&before.play.rooms) {
        return Ok(());
    }
    for id in before
        .play
        .rooms
        .keys()
        .filter(|id| !db.play.rooms.contains_key(*id))
    {
        tx.execute("DELETE FROM qk_rooms WHERE id=$1 AND NOT finished", &[id])
            .await?;
    }
    for (id, room) in db.play.rooms.iter() {
        let old = before.play.rooms.get(id);
        if old.is_some_and(|r| r.same(room)) {
            continue;
        }
        if room.id != *id {
            return Err("Room ID mismatch".into());
        }
        let mut state = (**room).clone();
        state.chat.clear();
        state.invited.clear();
        let access = match room.config.access {
            Access::Club => "club",
            Access::Private => "private",
            Access::Public => "public",
        };
        tx.execute(
            "INSERT INTO qk_rooms(id,host,finished,access,modified_ms,state,turn_summary)
                    VALUES($1,$2,$3,$4,$5,$6,$7)
                ON CONFLICT(id) DO UPDATE SET
                    host=$2,finished=$3,access=$4,modified_ms=$5,state=$6,turn_summary=$7",
            &[
                id,
                &room.host,
                &room.done(),
                &access,
                &room.modified,
                &crate::storage::document(state),
                &turn_summary(db, id).map(storage::document),
            ],
        )
        .await?;
        if old.is_none_or(|r| r.invited != room.invited) {
            if old.is_some() {
                tx.execute("DELETE FROM qk_invitations WHERE room=$1", &[id])
                    .await?;
            }
            if !room.invited.is_empty() {
                tx.execute(
                    "INSERT INTO qk_invitations(room,uid) SELECT $1,unnest($2::text[])",
                    &[id, &room.invited],
                )
                .await?;
            }
        }
        if old.is_none_or(|r| r.chat != room.chat) {
            if old.is_some() {
                tx.execute("DELETE FROM qk_chat WHERE room=$1", &[id])
                    .await?;
            }
            if !room.chat.is_empty() {
                tx.execute(
                    "INSERT INTO qk_chat(room,position,uid,sent_ms,body,spectators)
                     SELECT $1,ordinality,entry->>'uid',(entry->>'at')::bigint,
                         entry->>'body',(entry->>'spectators')::boolean
                     FROM json_array_elements($2) WITH ORDINALITY AS x(entry,ordinality)",
                    &[id, &crate::storage::document(&room.chat)],
                )
                .await?;
            }
        }
    }
    Ok(())
}

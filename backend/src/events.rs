//! League pairings are released as soon as both sides are free.
mod lineups;
mod pairing;
pub(crate) mod postgres;
mod schedule;
mod settings;
#[cfg(test)]
mod tests;

use crate::{Db, Reply, field, id, notify, now, play, registered, social::identity, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Events {
    list: Vec<Event>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Event {
    id: String,
    name: String,
    owner: String,
    #[serde(default)]
    hosts: Vec<String>,
    #[serde(default)]
    version: String,
    #[serde(default)]
    chat: Vec<Message>,
    #[serde(default)]
    bots: HashMap<String, u8>,
    #[serde(default)]
    withdrawn: Vec<String>,
    #[serde(default = "one")]
    target: usize,
    #[serde(default)]
    setup: Option<play::Tournament>,
    about: String,
    start: i64,
    mode: String,
    onsite: bool,
    venue: String,
    rounds: usize,
    preset: String,
    spectator_hands: bool,
    club: String,
    team_size: usize,
    teams: Vec<Team>,
    entries: Vec<String>,
    checked: Vec<String>,
    // Frozen at the first draw. Player ids for singles, club ids for teams.
    players: Vec<String>,
    tables: Vec<Table>,
    round: usize,
    ended: bool,
    cancelled: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Team {
    club: String,
    name: String,
    version: String,
    members: Vec<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Table {
    id: String,
    table: usize,
    round: usize,
    players: Vec<String>,
    room: String,
    winner: String,
    forfeit: bool,
    clubs: Vec<String>,
    role: String,
    #[serde(default)]
    games: Vec<Game>,
}

fn one() -> usize {
    1
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Game {
    winner: String,
    room: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Message {
    uid: String,
    body: String,
    at: i64,
}

impl Table {
    fn complete(&self) -> bool {
        self.forfeit || !self.winner.is_empty()
    }
}

fn missing() -> String {
    "大会が見つかりません。一覧を確認してください。".into()
}

impl Event {
    fn table(&self, key: &str) -> Result<&Table, String> {
        self.tables.iter().find(|t| t.id == key).ok_or_else(missing)
    }
    fn host(&self, uid: &str) -> bool {
        self.owner == uid || self.hosts.iter().any(|p| p == uid)
    }
    fn chat_member(&self, uid: &str) -> bool {
        self.host(uid) || self.entries.iter().any(|p| p == uid)
    }
    fn done(&self) -> bool {
        self.tables.iter().all(Table::complete)
    }
    fn setup(&self) -> std::borrow::Cow<'_, play::Tournament> {
        match &self.setup {
            Some(setup) => std::borrow::Cow::Borrowed(setup),
            None => std::borrow::Cow::Owned(play::Tournament::legacy(
                &self.preset,
                self.spectator_hands,
            )),
        }
    }
    fn status(&self) -> &str {
        if self.cancelled {
            "cancelled"
        } else if self.ended {
            "ended"
        } else if self.round == 0 {
            "open"
        } else {
            "playing"
        }
    }
    fn summary(&self, db: &Db, uid: &str) -> Value {
        let qualified = if self.round == 0 {
            self.entrants(db).len()
        } else {
            self.players.len()
        };
        json!({"id":self.id,"name":self.name,"owner":identity(db,&self.owner),"start":self.start,
            "host":self.host(uid),"hosts":self.hosts.iter().map(|p|identity(db,p)).collect::<Vec<_>>(),
            "target":self.target,"customName":self.setup.as_ref().and_then(play::Tournament::custom_name),
            "status":self.status(),"entries":self.entries.len(),"checked":self.checked.len(),
            "round":self.round,"rounds":self.rounds,"onsite":self.onsite,"venue":self.venue,
            "mode":self.mode,"preset":self.preset,"spectatorHands":self.spectator_hands,
            "club":self.club,"joined":self.entries.iter().any(|p|p==uid),
            "teamSize":self.team_size,"teamCount":self.teams.len(),"qualified":qualified,
            "ready":self.checked.iter().any(|p|p==uid),"canAdvance":qualified>=2&&self.done()&&!self.ended&&!self.cancelled})
    }

    fn detail(&self, db: &Db, uid: &str) -> Value {
        let mut v = self.summary(db, uid);
        let setup = self.setup();
        if let Some(preset) = setup.custom_preset() {
            v["eventPreset"] = preset.clone();
        }
        v["config"] = json!(setup.config);
        v["version"] = json!(self.version);
        v["withdrawn"] = json!(self.withdrawn);
        if self.chat_member(uid) {
            v["chat"] = json!(
                self.chat
                    .iter()
                    .map(|m| json!({"user":identity(db,&m.uid),"at":m.at,"body":m.body}))
                    .collect::<Vec<_>>()
            );
        }
        v["about"] = json!(self.about);
        v["roles"] = json!(self.roles());
        v["teams"] =
            json!(self.teams.iter().map(|team|json!({
            "id":team.club,"name":team.name,"members":team.members,"version":team.version,
            "ready":self.team_ready(db,team)
        })).collect::<Vec<_>>());
        v["entrants"] = json!(
            self.entries
                .iter()
                .map(|p| json!({"user":identity(db,p),"level":self.bots.get(p).copied().unwrap_or_default(),"checked":self.checked.contains(p),"eligible":self.eligible(db,p)}))
                .collect::<Vec<_>>()
        );
        v["tables"] = json!(self.tables);
        v["fixtures"] = json!(self.fixture_views());
        v["standings"] = json!(
            self.individual_scores()
                .into_iter()
                .map(|(p,score)| json!({"user":identity(db,p),"wins":score.wins,"losses":score.losses,"tie":score.tie}))
                .collect::<Vec<_>>()
        );
        v["teamStandings"] = if self.team_size > 1 {
            json!(
                self.ranked()
                    .into_iter()
                    .map(|(club, score)| {
                        let mut row = json!(score);
                        row["club"] = json!(club);
                        row
                    })
                    .collect::<Vec<_>>()
            )
        } else {
            json!([])
        };
        v
    }

    fn forfeit(
        &mut self,
        db: &mut Db,
        index: usize,
        board: usize,
        loser: &str,
        voluntary: bool,
    ) -> Result<(), String> {
        let t = &mut self.tables[board];
        t.winner = t
            .players
            .iter()
            .find(|p| *p != loser)
            .ok_or_else(missing)?
            .clone();
        t.forfeit = true;
        let room = std::mem::take(&mut t.room);
        if !room.is_empty() {
            // Disassociate before resigning. Completion may be synchronous (file)
            // or deferred until commit (PostgreSQL).
            db.events.list[index].tables[board].forfeit = true;
            let played = play::resign_tournament(db, &room, loser, voluntary);
            db.events.list[index].tables[board].forfeit = false;
            if played? {
                t.games.push(Game {
                    winner: t.winner.clone(),
                    room,
                });
            }
        }
        for user in &t.players {
            notify(
                db,
                user,
                "event",
                &format!("{}の第{}回戦は不戦勝で決着しました。", self.name, t.round),
                &format!("/events/{}", self.id),
            );
        }
        Ok(())
    }
    fn announce_end(&self, db: &mut Db) {
        if self.ended {
            for user in &self.entries {
                notify(
                    db,
                    user,
                    "event",
                    &format!("{}が終了しました。最終順位を確認できます。", self.name),
                    &format!("/events/{}", self.id),
                );
            }
        }
    }
}
pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "events.list" => {
            let mut list: Vec<_> = db.events.list.iter().collect();
            list.sort_by_key(|v| (v.ended || v.cancelled, std::cmp::Reverse(v.start)));
            Ok(json!(
                list.iter().map(|v| v.summary(db, uid)).collect::<Vec<_>>()
            ))
        }
        "events.get" => Ok(db
            .events
            .list
            .iter()
            .find(|v| v.id == field(data, "id"))
            .ok_or_else(missing)?
            .detail(db, uid)),
        "events.table" => {
            let e = db
                .events
                .list
                .iter()
                .find(|v| v.id == field(data, "eventId"))
                .ok_or_else(missing)?;
            let t = e.table(field(data, "tableId"))?;
            Ok(
                json!({"name":e.name,"table":t.table,"players":t.players.iter().map(|u|identity(db,u)).collect::<Vec<_>>(),
                "host":e.host(uid),"target":e.target,"games":t.games,"role":t.role,"clubs":t.clubs,"round":t.round,"winner":t.winner}),
            )
        }
        _ => Err("この操作は使えません。画面を更新してください。".into()),
    }
}
pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    registered(db, uid)?;
    if matches!(op, "events.create" | "events.update") {
        return settings::save(db, uid, op, data);
    }
    let key = if matches!(op, "events.result" | "events.forfeit") {
        field(data, "eventId")
    } else {
        field(data, "id")
    };
    let index = db
        .events
        .list
        .iter()
        .position(|e| e.id == key)
        .ok_or_else(missing)?;
    let mut e = db.events.list[index].clone();
    if e.cancelled || e.ended {
        return Err("この大会はすでに終了しています。結果を確認してください。".into());
    }
    let owner = e.host(uid);
    match op {
        "events.host" if owner => {
            let user = field(data, "uid");
            if user == e.owner || !lineups::active(db, user) || !data["grant"].is_boolean() {
                return Err("作成者以外の登録者を選んでください。".into());
            }
            e.hosts.retain(|p| p != user);
            if data["grant"] == true {
                e.hosts.push(user.into());
                notify(
                    db,
                    user,
                    "event",
                    &format!("{}の共同主催者に追加されました。", e.name),
                    &format!("/events/{}", e.id),
                );
            }
        }
        "events.bot" if owner && !e.onsite && e.team_size == 1 && e.round == 0 => {
            let user = field(data, "uid");
            if data.get("uid").is_some() == data.get("level").is_some() {
                return Err("追加するbotか外すbotを1つ選んでください。".into());
            }
            if !user.is_empty() {
                e.bots.remove(user).ok_or("外すbotを選び直してください。")?;
                e.remove_entry(user);
            } else {
                let level = data["level"]
                    .as_u64()
                    .filter(|n| (1..=5).contains(n))
                    .ok_or("botの強さを1〜5から選択してください。")?
                    as u8;
                if e.bots.len() >= 15 {
                    return Err("botは15人までです。".into());
                }
                let name = &qk_engine::events::bot::profiles()[(level - 1) as usize].name;
                let user = (1..)
                    .map(|n| format!("bot:{name} {n}"))
                    .find(|u| !e.bots.contains_key(u))
                    .unwrap();
                e.entries.push(user.clone());
                e.checked.push(user.clone());
                e.bots.insert(user, level);
            }
        }
        "events.chat" if e.chat_member(uid) => {
            let at = now();
            if e.chat
                .iter()
                .rev()
                .find(|m| m.uid == uid)
                .is_some_and(|m| at - m.at < 500)
            {
                return Err("少し待ってから送信してください。".into());
            }
            e.chat.push(Message {
                uid: uid.into(),
                at,
                body: text(data, "body", 280)?,
            });
            if e.chat.len() > 100 {
                e.chat.remove(0);
            }
        }
        "events.withdraw" if e.round > 0 => {
            if e.withdrawn.iter().any(|p| p == uid)
                || !e
                    .players
                    .iter()
                    .flat_map(|p| e.players_at(p))
                    .any(|p| p == uid)
            {
                return Err("出場中の選手だけが棄権できます。".into());
            }
            e.withdrawn.push(uid.into());
            if let Some(i) = e
                .tables
                .iter()
                .position(|t| !t.complete() && t.players.iter().any(|p| p == uid))
            {
                e.forfeit(db, index, i, uid, true)?;
            }
            e.progress(db);
        }
        "events.lineup" if e.round == 0 && e.team_size > 1 => e.lineup(db, uid, data)?,
        "events.enter" if e.round == 0 => e.register(
            db,
            uid,
            data["enter"]
                .as_bool()
                .ok_or("参加するか辞退するかを選んでください。")?,
        )?,
        "events.check" if e.round == 0 => e.check(db, uid, data)?,
        "events.notify" if owner && !field(data, "tableId").is_empty() => {
            let table = e.table(field(data, "tableId"))?;
            if table.complete() {
                return Err("この卓は終了しました。進行中の卓を選んでください。".into());
            }
            let path = if e.onsite {
                format!("/events/{}", e.id)
            } else {
                format!("/room/{}", table.room)
            };
            let message = format!(
                "{}の第{}回戦、第{}卓にお集まりください。",
                e.name, table.round, table.table
            );
            for user in &table.players {
                notify(db, user, "event", &message, &path);
            }
        }
        "events.notify" if owner => {
            for user in &e.entries {
                notify(
                    db,
                    user,
                    "event",
                    &format!("{}から呼び出しです。大会ページをご確認ください。", e.name),
                    &format!("/events/{}", e.id),
                )
            }
        }
        "events.advance" if owner => e.advance(db)?,
        "events.cancel" if owner && e.round == 0 => {
            e.cancelled = true;
            for user in &e.entries {
                notify(
                    db,
                    user,
                    "event",
                    &format!("{}は中止になりました。", e.name),
                    &format!("/events/{}", e.id),
                )
            }
        }
        "events.forfeit" if owner && !e.onsite => {
            let table = field(data, "tableId");
            let i = e
                .tables
                .iter()
                .position(|t| t.id == table)
                .ok_or_else(missing)?;
            let t = &e.tables[i];
            if t.complete() || t.room.is_empty() {
                return Err("確定済みの卓です。別の卓を選んでください。".into());
            }
            let winner = field(data, "winner");
            if !t.players.iter().any(|p| p == winner)
                || ((e.target > 1 || data.get("room").is_some()) && data["room"] != t.room)
            {
                return Err("現在の卓と選手を確認してください。".into());
            }
            let loser = t
                .players
                .iter()
                .find(|p| *p != winner)
                .ok_or_else(missing)?
                .clone();
            e.forfeit(db, index, i, &loser, false)?;
            e.progress(db);
        }
        "events.result" if owner && e.onsite => {
            let key = field(data, "tableId");
            if (e.target > 1 || data.get("game").is_some())
                && data["game"] != e.table(key)?.games.len()
            {
                return Err("登録済みの本数が変わりました。結果を確認してください。".into());
            }
            e.result(key, field(data, "winner"), field(data, "previous"))?;
            e.progress(db);
        }
        _ => return Err("この操作は使えません。大会の進行状況と権限を確認してください。".into()),
    }
    e.announce_end(db);
    db.events.list[index] = e;
    Ok(json!({}))
}

pub fn completed(db: &mut Db, room: &str, winner: &str) {
    if room.is_empty() {
        return;
    }
    let Some((index, key)) = db
        .events
        .list
        .iter()
        .enumerate()
        .filter(|(_, e)| e.status() == "playing")
        .find_map(|(i, e)| {
            e.tables
                .iter()
                .rev()
                .find(|t| !t.complete() && t.room == room)
                .map(|t| (i, t.id.clone()))
        })
    else {
        return;
    };
    let mut e = db.events.list[index].clone();
    if e.result(&key, winner, "").is_err() {
        return;
    }
    let i = e.tables.iter().position(|t| t.id == key).unwrap();
    if !e.tables[i].complete() {
        e.open_table(db, i);
    } else {
        e.progress(db);
    }
    e.announce_end(db);
    db.events.list[index] = e;
}

/// Keep published scores intact. An unstarted event without its organizer
/// is cancelled. In an ongoing event, delegate to an active participant.
pub fn withdraw(db: &mut Db, uid: &str) {
    let mut messages = vec![];
    for e in &mut db.events.list {
        e.chat.retain(|m| m.uid != uid);
        e.hosts.retain(|p| p != uid);
        if e.ended || e.cancelled {
            continue;
        }
        if e.round == 0 {
            e.remove_entry(uid);
        }
        if e.owner != uid {
            continue;
        }
        let next = e
            .hosts
            .iter()
            .chain(e.players.iter().flat_map(|p| e.players_at(p)))
            .find(|p| {
                *p != uid
                    && db
                        .users
                        .get(*p)
                        .is_some_and(|u| u.registered() && !u.suspended)
            })
            .cloned();
        let message = if let Some(next) = next {
            e.hosts.retain(|p| p != &next);
            e.owner = next.clone();
            format!(
                "{}の主催者が退会しました。{}さんが進行を引き継ぎます。",
                e.name, db.users[&next].name
            )
        } else {
            e.cancelled = true;
            format!("{}は主催者の退会により中止になりました。", e.name)
        };
        messages.push((e.id.clone(), e.entries.clone(), message));
    }
    for (id, entries, message) in messages {
        for user in entries {
            if user != uid {
                notify(db, &user, "event", &message, &format!("/events/{id}"));
            }
        }
    }
}

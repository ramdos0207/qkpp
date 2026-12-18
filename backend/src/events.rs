//! The host releases one round at a time. Online tables feed the standings
//! from game completion. For in-person tables the host enters the winner.
mod lineups;
mod pairing;
pub(crate) mod postgres;
#[cfg(test)]
mod tests;

use crate::{
    Db, Reply, field, id, notify, now, play, registered,
    social::{identity, member},
    text,
};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Events {
    list: Vec<Event>,
}

fn individual() -> usize {
    1
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Event {
    id: String,
    name: String,
    owner: String,
    about: String,
    start: i64,
    mode: String,
    onsite: bool,
    venue: String,
    rounds: usize,
    preset: String,
    #[serde(default)]
    spectator_hands: bool,
    club: String,
    #[serde(default = "individual")]
    team_size: usize,
    #[serde(default)]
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
    #[serde(default)]
    forfeit: bool,
    #[serde(default)]
    clubs: Vec<String>,
    #[serde(default)]
    role: String,
}

fn missing() -> String {
    "大会が見つかりません。一覧を確認してください。".into()
}

impl Event {
    fn table(&self, key: &str) -> Result<&Table, String> {
        self.tables.iter().find(|t| t.id == key).ok_or_else(missing)
    }
    fn done(&self) -> bool {
        self.tables
            .iter()
            .rev()
            .take_while(|t| t.round == self.round)
            .all(|t| !t.winner.is_empty())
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
            "status":self.status(),"entries":self.entries.len(),"checked":self.checked.len(),
            "round":self.round,"rounds":self.rounds,"onsite":self.onsite,"venue":self.venue,
            "mode":self.mode,"preset":self.preset,"spectatorHands":self.spectator_hands,
            "club":self.club,"joined":self.entries.iter().any(|p|p==uid),
            "teamSize":self.team_size,"teamCount":self.teams.len(),"qualified":qualified,
            "ready":self.checked.iter().any(|p|p==uid),"canAdvance":qualified>=2&&self.done()&&!self.ended&&!self.cancelled})
    }

    fn detail(&self, db: &Db, uid: &str) -> Value {
        let mut v = self.summary(db, uid);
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
                .map(|p| json!({"user":identity(db,p),"checked":self.checked.contains(p),"eligible":self.eligible(db,p)}))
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

    fn result(&mut self, key: &str, winner: &str, previous: &str) -> Result<(), String> {
        let t = self
            .tables
            .iter_mut()
            .find(|t| t.id == key)
            .ok_or_else(missing)?;
        if self.ended
            || self.cancelled
            || t.round != self.round
            || t.players.len() != 2
            || !t.players.iter().any(|p| p == winner)
        {
            return Err(
                "この卓の結果を更新できません。現在の回戦と選手を確認してください。".into(),
            );
        }
        if t.winner != previous {
            return Err("この卓の結果が変わりました。現在の勝者を確認してください。".into());
        }
        t.winner = winner.into();
        if self.done() && self.round >= self.rounds {
            self.ended = true;
        }
        Ok(())
    }

    fn advance(&mut self, db: &mut Db) -> Result<(), String> {
        if !self.done() || self.ended || self.cancelled {
            return Err("各卓の結果が確定してから進めてください。".into());
        }
        if self.round == 0 {
            self.players = self.entrants(db);
            let n = self.players.len();
            if n < 2 {
                return Err(if self.team_size == 1 {
                    "チェックインした選手が2人以上必要です。"
                } else {
                    "選手全員がチェックインしたクラブが2つ以上必要です。"
                }
                .into());
            }
            self.players.shuffle(&mut rand::thread_rng());
            self.rounds = match self.mode.as_str() {
                "league" => (n - 1) | 1,
                "knockout" => n.next_power_of_two().ilog2() as usize,
                _ => self.rounds.min((n - 1) | 1),
            };
        }
        let pairs = self.pairs();
        self.round += 1;
        let mut number = 0;
        for sides in pairs {
            for (board, role) in self.roles().iter().enumerate() {
                let players: Vec<String> = sides
                    .iter()
                    .map(|s| self.players_at(s).get(board).cloned().ok_or_else(missing))
                    .collect::<Result<_, _>>()?;
                let bye = players.len() == 1;
                if !bye {
                    number += 1
                }
                let room = if self.onsite || bye {
                    String::new()
                } else {
                    let room = play::tournament(db, &players, &self.preset, self.spectator_hands)?;
                    let title = format!("第{}回戦 第{number}卓 {role} {}", self.round, self.name);
                    let title: String = title.chars().take(40).collect();
                    play::tournament_title(db, &room, &title)?;
                    room
                };
                let path = if room.is_empty() {
                    format!("/events/{}", self.id)
                } else {
                    format!("/room/{room}")
                };
                let message = if bye {
                    format!("{}の第{}回戦は不戦勝です。", self.name, self.round)
                } else {
                    let seat = if role.is_empty() {
                        String::new()
                    } else {
                        format!("（{role}）")
                    };
                    format!(
                        "{}の第{}回戦、第{number}卓{seat}にお集まりください。",
                        self.name, self.round
                    )
                };
                for user in &players {
                    notify(db, user, "event", &message, &path)
                }
                self.tables.push(Table {
                    id: id(),
                    table: if bye { 0 } else { number },
                    room,
                    round: self.round,
                    winner: if bye {
                        players[0].clone()
                    } else {
                        String::new()
                    },
                    players,
                    forfeit: false,
                    clubs: if self.team_size > 1 {
                        sides.clone()
                    } else {
                        vec![]
                    },
                    role: role.to_string(),
                });
            }
        }
        Ok(())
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
                "host":e.owner==uid,"role":t.role,"clubs":t.clubs,"round":t.round,"winner":t.winner}),
            )
        }
        _ => Err("unknown".into()),
    }
}
pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    registered(db, uid)?;
    if op == "events.create" {
        let preset = field(data, "preset");
        let mode = field(data, "mode");
        let club = field(data, "club");
        let team_size = data
            .get("teamSize")
            .map_or(Some(1), Value::as_u64)
            .unwrap_or(0) as usize;
        let start = data["start"].as_i64().unwrap_or_default();
        let rounds = data["rounds"].as_u64().unwrap_or(5) as usize;
        if !matches!(mode, "swiss" | "league" | "knockout")
            || qk_engine::Settings::preset(preset).preset != preset
            || !(1..=32).contains(&rounds)
            || !matches!(team_size, 1 | 3 | 5)
            || (team_size > 1 && !club.is_empty())
            || start <= 0
            || start > now() + 10 * 366 * 86_400_000_i64
            || (!club.is_empty() && !member(db, club, uid))
        {
            return Err("大会形式、ルール、日程と参加条件を確認してください。".into());
        }
        let about = field(data, "about");
        let venue = field(data, "venue");
        if about.chars().count() > 1000 || venue.chars().count() > 80 {
            return Err("大会説明は1000文字、会場名は80文字以内にしてください。".into());
        }
        let id = id();
        let name = text(data, "name", 48)?;
        db.events.list.push(Event {
            id: id.clone(),
            name,
            owner: uid.into(),
            about: about.into(),
            start,
            mode: mode.into(),
            onsite: data["onsite"] == true,
            venue: venue.into(),
            rounds,
            preset: preset.into(),
            spectator_hands: data["onsite"] != true && data["spectatorHands"] == true,
            club: club.into(),
            team_size,
            teams: vec![],
            entries: vec![],
            checked: vec![],
            players: vec![],
            tables: vec![],
            round: 0,
            ended: false,
            cancelled: false,
        });
        return Ok(json!({"id":id}));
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
    let owner = uid == e.owner;
    match op {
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
            if table.round != e.round || !table.winner.is_empty() {
                return Err("この卓は終了しました。進行中の卓を選んでください。".into());
            }
            let path = if e.onsite {
                format!("/events/{}", e.id)
            } else {
                format!("/room/{}", table.room)
            };
            let message = format!(
                "{}の第{}回戦、第{}卓にお集まりください。",
                e.name, e.round, table.table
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
            let t = e.table(table)?;
            let room = t.room.clone();
            if !t.winner.is_empty() || room.is_empty() {
                return Err("確定済みの卓です。別の卓を選んでください。".into());
            }
            e.result(table, field(data, "winner"), "")?;
            play::cancel_tournament(db, &room)?;
            let t = e.tables.iter_mut().find(|t| t.id == table).unwrap();
            t.forfeit = true;
            for user in &t.players {
                notify(
                    db,
                    user,
                    "event",
                    &format!("{}の第{}回戦は不戦勝で決着しました。", e.name, e.round),
                    &format!("/events/{}", e.id),
                )
            }
        }
        "events.result" if owner && e.onsite => e.result(
            field(data, "tableId"),
            field(data, "winner"),
            field(data, "previous"),
        )?,
        _ => return Err("この操作は使えません。大会の進行状況と権限を確認してください。".into()),
    }
    if e.ended {
        for user in &e.entries {
            notify(
                db,
                user,
                "event",
                &format!("{}が終了しました。最終順位を確認できます。", e.name),
                &format!("/events/{}", e.id),
            );
        }
    }
    db.events.list[index] = e;
    Ok(json!({}))
}

pub fn completed(db: &mut Db, room: &str, winner: &str) {
    // Most games are unrelated to an event. Only clone shared event state
    // when the room belongs to the current round of a running event.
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
                .take_while(|t| t.round == e.round)
                .find(|t| t.room == room)
                .map(|t| (i, t.id.clone()))
        })
    else {
        return;
    };
    let e = &mut db.events.list[index];
    if e.result(&key, winner, "").is_ok() && e.ended {
        let message = format!("{}が終了しました。最終順位を確認できます。", e.name);
        let path = format!("/events/{}", e.id);
        for uid in e.entries.clone() {
            notify(db, &uid, "event", &message, &path)
        }
    }
}

/// Keep published scores intact. An unstarted event without its organizer
/// is cancelled. In an ongoing event, delegate to an active participant.
pub fn withdraw(db: &mut Db, uid: &str) {
    let mut messages = vec![];
    for e in &mut db.events.list {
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
            .players
            .iter()
            .flat_map(|p| e.players_at(p))
            .find(|p| {
                *p != uid
                    && db
                        .users
                        .get(*p)
                        .is_some_and(|u| u.registered() && !u.suspended)
            })
            .cloned();
        let message = if let Some(next) = next {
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

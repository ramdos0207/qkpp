//! The host releases one round at a time. Online tables feed the standings
//! from game completion. For in-person tables the host enters the winner.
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

#[derive(Clone, Serialize, Deserialize)]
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
    club: String,
    entries: Vec<String>,
    checked: Vec<String>,
    players: Vec<String>,
    tables: Vec<Table>,
    round: usize,
    ended: bool,
    cancelled: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Table {
    id: String,
    table: usize,
    round: usize,
    players: Vec<String>,
    room: String,
    winner: String,
    #[serde(default)]
    forfeit: bool,
}
fn missing() -> String {
    "大会が見つかりません。一覧を確認してください。".into()
}
impl Event {
    fn table(&self, key: &str) -> Result<&Table, String> {
        self.tables.iter().find(|t| t.id == key).ok_or_else(missing)
    }
    fn done(&self) -> bool {
        self.tables.iter().all(|t| !t.winner.is_empty())
    }
    fn wins(&self, uid: &str) -> usize {
        self.tables.iter().filter(|t| t.winner == uid).count()
    }
    fn opponents(&self, uid: &str) -> impl Iterator<Item = &String> {
        self.tables
            .iter()
            .filter(move |t| t.players.iter().any(|p| p == uid))
            .flat_map(|t| &t.players)
            .filter(move |p| p.as_str() != uid)
    }
    fn score(&self, uid: &str) -> (usize, usize, usize) {
        let wins = self.wins(uid);
        let buchholz = self.opponents(uid).map(|u| self.wins(u)).sum();
        let reached = if self.mode == "knockout" {
            self.tables
                .iter()
                .filter(|t| t.winner == uid)
                .map(|t| t.round)
                .max()
                .unwrap_or(0)
        } else {
            0
        };
        (reached, wins, buchholz)
    }
    fn ordered(&self) -> Vec<String> {
        let mut users = self.players.clone();
        users.sort_by_cached_key(|u| std::cmp::Reverse(self.score(u)));
        users
    }
    fn pairs(&self) -> Vec<Vec<String>> {
        let mut users = match self.mode.as_str() {
            "knockout" if self.round > 0 => self
                .tables
                .iter()
                .filter(|t| t.round == self.round)
                .map(|t| t.winner.clone())
                .collect(),
            "swiss" => self.ordered(),
            _ => self.players.clone(),
        };
        let mut pairs = vec![];
        if self.mode == "league" {
            if users.len() % 2 == 1 {
                users.push(String::new())
            }
            let n = users.len();
            users[1..].rotate_right(self.round % (n - 1));
            for i in 0..n / 2 {
                let a = &users[i];
                let b = &users[n - 1 - i];
                // A league bye gives no point, unlike a Swiss bye.
                if !a.is_empty() && !b.is_empty() {
                    pairs.push(vec![a.clone(), b.clone()])
                }
            }
        } else if self.mode == "swiss" {
            if users.len() % 2 == 1 {
                let bye = users
                    .iter()
                    .rposition(|u| {
                        !self
                            .tables
                            .iter()
                            .any(|t| t.players.len() == 1 && t.winner == *u)
                    })
                    .unwrap_or(users.len() - 1);
                pairs.push(vec![users.remove(bye)]);
            }
            while !users.is_empty() {
                let a = users.remove(0);
                let b = users
                    .iter()
                    .position(|u| !self.opponents(&a).any(|seen| seen == u))
                    .unwrap_or_default();
                pairs.push(vec![a, users.remove(b)]);
            }
        } else {
            let byes = users.len().next_power_of_two() - users.len();
            for user in users.drain(0..byes) {
                pairs.push(vec![user]);
            }
            pairs.extend(users.chunks(2).map(|p| p.to_vec()));
        }
        pairs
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
        json!({"id":self.id,"name":self.name,"owner":identity(db,&self.owner),"start":self.start,
            "status":self.status(),"entries":self.entries.len(),"checked":self.checked.len(),
            "round":self.round,"rounds":self.rounds,"onsite":self.onsite,"venue":self.venue,
            "mode":self.mode,"preset":self.preset,"club":self.club,"joined":self.entries.iter().any(|p|p==uid),
            "ready":self.checked.iter().any(|p|p==uid),"canAdvance":self.done()&&!self.ended&&!self.cancelled})
    }
    fn detail(&self, db: &Db, uid: &str) -> Value {
        let mut v = self.summary(db, uid);
        v["about"] = json!(self.about);
        v["entrants"] = json!(
            self.entries
                .iter()
                .map(|p| json!({"user":identity(db,p),"checked":self.checked.contains(p)}))
                .collect::<Vec<_>>()
        );
        v["tables"] = json!(self.tables);
        v["standings"] = json!(
            self.ordered()
                .iter()
                .map(|p| {
                    let (_, wins, tie) = self.score(p);
                    let games = self
                        .tables
                        .iter()
                        .filter(|t| !t.winner.is_empty() && t.players.contains(p))
                        .count();
                    json!({"user":identity(db,p),"wins":wins,"losses":games-wins,"tie":tie})
                })
                .collect::<Vec<_>>()
        );
        v
    }
    fn result(&mut self, key: &str, winner: &str) -> Result<(), String> {
        let t = self
            .tables
            .iter_mut()
            .find(|t| t.id == key)
            .ok_or_else(missing)?;
        if self.ended
            || self.cancelled
            || t.round != self.round
            || !t.players.iter().any(|p| p == winner)
        {
            return Err(
                "この卓の結果を更新できません。現在の回戦と選手を確認してください。".into(),
            );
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
            self.players = self
                .checked
                .iter()
                .filter(|u| {
                    db.users
                        .get(*u)
                        .is_some_and(|u| u.registered() && !u.suspended)
                })
                .cloned()
                .collect();
            let n = self.players.len();
            if n < 2 {
                return Err("チェックインした選手が2人以上必要です。".into());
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
        for players in pairs {
            let bye = players.len() == 1;
            if !bye {
                number += 1
            }
            let room = if self.onsite || bye {
                String::new()
            } else {
                play::tournament(db, &players, &self.preset)?
            };
            let path = if room.is_empty() {
                format!("/events/{}", self.id)
            } else {
                format!("/room/{room}")
            };
            let message = if bye {
                format!("{}の第{}回戦は不戦勝です。", self.name, self.round)
            } else {
                format!(
                    "{}の第{}回戦、第{number}卓にお集まりください。",
                    self.name, self.round
                )
            };
            for user in &players {
                notify(db, user, "event", &message, &path)
            }
            let winner = if bye {
                players[0].clone()
            } else {
                String::new()
            };
            self.tables.push(Table {
                id: id(),
                table: if bye { 0 } else { number },
                room,
                round: self.round,
                players,
                winner,
                forfeit: false,
            });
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
                json!({"name":e.name,"table":t.table,"players":t.players.iter().map(|u|identity(db,u)).collect::<Vec<_>>(),"host":e.owner==uid}),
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
        let start = data["start"].as_i64().unwrap_or_default();
        let rounds = data["rounds"].as_u64().unwrap_or(5) as usize;
        if !matches!(mode, "swiss" | "league" | "knockout")
            || qk_engine::Settings::preset(preset).preset != preset
            || !(1..=32).contains(&rounds)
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
            club: club.into(),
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
        "events.enter" if e.round == 0 => {
            if !e.club.is_empty() && !member(db, &e.club, uid) {
                return Err(
                    "この大会はクラブのメンバー専用です。先にクラブへ参加してください。".into(),
                );
            }
            e.entries.retain(|p| p != uid);
            if data["enter"] == true {
                e.entries.push(uid.into());
            } else {
                e.checked.retain(|p| p != uid);
            }
        }
        "events.check" if e.round == 0 => {
            let user = if owner && !field(data, "uid").is_empty() {
                field(data, "uid")
            } else {
                uid
            };
            if !e.entries.iter().any(|p| p == user) {
                return Err("先に参加登録してください。".into());
            }
            e.checked.retain(|p| p != user);
            if data["checked"] == true {
                e.checked.push(user.into());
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
            e.result(table, field(data, "winner"))?;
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
        "events.result" if owner && e.onsite => {
            e.result(field(data, "tableId"), field(data, "winner"))?
        }
        _ => return Err("この操作は使えません。大会の進行状況と権限を確認してください。".into()),
    }
    db.events.list[index] = e;
    Ok(json!({}))
}
pub fn completed(db: &mut Db, room: &str, winner: &str) {
    for e in &mut db.events.list {
        if let Some(t) = e.tables.iter().find(|t| t.room == room) {
            let key = t.id.clone();
            let _ = e.result(&key, winner);
            return;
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
            e.entries.retain(|p| p != uid);
            e.checked.retain(|p| p != uid);
        }
        if e.owner != uid {
            continue;
        }
        let next = e.players.iter().find(|p| {
            *p != uid
                && db
                    .users
                    .get(*p)
                    .is_some_and(|u| u.registered() && !u.suspended)
        });
        let message = if let Some(next) = next {
            e.owner = next.clone();
            format!(
                "{}の主催者が退会しました。{}さんが進行を引き継ぎます。",
                e.name, db.users[next].name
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn event(n: usize, mode: &str) -> Event {
        Event {
            id: id(),
            name: "test".into(),
            owner: "a".into(),
            about: String::new(),
            start: 100,
            mode: mode.into(),
            onsite: true,
            venue: String::new(),
            rounds: 4,
            preset: "standard".into(),
            club: String::new(),
            entries: vec![],
            checked: vec![],
            players: (0..n).map(|i| i.to_string()).collect(),
            tables: vec![],
            round: 0,
            ended: false,
            cancelled: false,
        }
    }
    #[test]
    fn league_meets_once() {
        for n in 2..=20 {
            let mut e = event(n, "league");
            let mut opponents = HashSet::new();
            for r in 0..((n - 1) | 1) {
                e.round = r;
                for mut pair in e.pairs() {
                    pair.sort();
                    assert!(opponents.insert(pair));
                }
            }
            assert_eq!(opponents.len(), n * (n - 1) / 2);
        }
    }
    #[test]
    fn knockout_has_power_of_two_round_two() {
        for n in 2..=20 {
            let pairs = event(n, "knockout").pairs();
            assert!(pairs.len().is_power_of_two());
            assert_eq!(pairs.iter().flatten().count(), n);
        }
    }
    #[test]
    fn organizer_leaves_during_registration_or_play() {
        let mut db = Db::default();
        db.users.insert(
            "1".into(),
            crate::User {
                id: "1".into(),
                name: "次の主催者".into(),
                handle: "next".into(),
                ..Default::default()
            },
        );
        let mut current = event(2, "league");
        current.owner = "0".into();
        current.entries = current.players.clone();
        let mut planned = current.clone();
        planned.players.clear();
        current.round = 1;
        db.events.list = vec![current, planned];
        withdraw(&mut db, "0");
        assert_eq!(db.events.list[0].owner, "1");
        assert_eq!(db.events.list[0].entries.len(), 2);
        assert!(db.events.list[1].cancelled);
        assert_eq!(db.events.list[1].entries, vec!["1"]);
    }
}

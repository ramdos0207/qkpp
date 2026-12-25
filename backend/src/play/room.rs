use super::{
    bot,
    clock::{Clock, Mode, Timers},
};
use crate::{Db, social::rules::PublishedBot};
use qk_engine::{
    Game, Settings,
    events::bot::{Policy, profiles},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, OnceLock},
};

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    #[default]
    Public,
    Private,
    Club,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub title: String,
    pub capacity: usize, // Zero means no fixed seat count.
    pub ranked: bool,
    pub spectator_hands: bool,
    pub access: Access,
    pub club: String,
    pub first: Option<usize>,
    pub clock: Clock,
    pub settings: Settings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            title: String::new(),
            capacity: 0,
            ranked: false,
            spectator_hands: false,
            access: Access::Public,
            club: String::new(),
            first: None,
            clock: Clock::default(),
            settings: Settings::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub uid: String,
    pub level: u8,
    pub policy: Policy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publication: Option<PublishedBot>,
    pub ready: bool,
    pub wins: usize,
}
impl Player {
    pub fn human(uid: &str, ready: bool) -> Self {
        Self {
            uid: uid.into(),
            level: 0,
            policy: Policy::Auto,
            bot_hash: None,
            publication: None,
            ready,
            wins: 0,
        }
    }

    pub fn name(&self, db: &Db) -> String {
        if let Some(bot) = &self.publication {
            return format!("{}（{}）", bot.name, bot.author);
        }
        if self.level > 0 {
            return self.uid.trim_start_matches("bot:").to_owned();
        }
        db.users
            .get(&self.uid)
            .map(|u| u.name.clone())
            .unwrap_or_else(|| "退会したユーザー".into())
    }

    pub fn guest(&self, db: &Db) -> bool {
        self.level == 0 && db.users.get(&self.uid).is_none_or(|u| u.handle.is_empty())
    }

    pub fn public(&self, db: &Db, name: &str) -> Value {
        // Keep the bot binary and build information private.
        let mut value =
            json!({"uid":self.uid,"level":self.level,"ready":self.ready,"wins":self.wins});
        let user = db.users.get(&self.uid);
        value["name"] = json!(name);
        value["guest"] = json!(self.guest(db));
        value["icon"] = json!(user.map_or("", |u| u.icon.as_str()));
        value["handle"] = json!(user.map_or("", |u| u.handle.as_str()));
        value
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub uid: String,
    pub body: String,
    pub at: i64,
    // Never publish earlier private conversations when a host enables ratings.
    pub spectators: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub key: String,
    pub created: i64,
    pub modified: i64,
    // Host succession never transfers the creator's quota.
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub idle_deadline: i64,
    pub host: String,
    pub invited: Vec<String>,
    pub config: Config,
    pub setup_revision: u64,
    pub players: Vec<Player>,
    pub chat: Vec<Message>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_bundle: Option<qk_engine::events::Bundle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_game: Option<qk_engine::events::Table>,
    pub timer: Timers,
    pub result: Value,
    pub tournament: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub event_id: String,
    pub practice: bool,
    pub practice_from: usize,
    pub round: usize,
    pub paused: bool,
    pub rematch: Option<String>,
    pub previous_id: Option<String>,
    pub previous: Vec<usize>,
    #[serde(skip)]
    pub bot: Option<bot::Job>,
    #[serde(skip)]
    pub empty_since: Option<i64>,
    /// The numeric score sheet of a finished standard table, rebuilt from the
    /// committed positions on first use. A finished table never changes.
    #[serde(skip)]
    pub(super) record: OnceLock<Option<Arc<Game>>>,
}

impl Room {
    pub fn new(uid: &str, now: i64) -> Self {
        Self {
            id: super::id(),
            key: super::id(),
            created: now,
            modified: now,
            creator: uid.into(),
            idle_deadline: 0,
            host: uid.into(),
            invited: Vec::new(),
            config: Config::default(),
            setup_revision: 0,
            players: vec![Player::human(uid, true)],
            chat: Vec::new(),
            event_bundle: None,
            rule_hash: None,
            rule_id: None,
            event_game: None,
            timer: Timers::default(),
            result: Value::Null,
            tournament: false,
            event_id: String::new(),
            practice: false,
            practice_from: 0,
            round: 1,
            paused: false,
            rematch: None,
            previous_id: None,
            previous: Vec::new(),
            bot: None,
            empty_since: None,
            record: OnceLock::new(),
        }
    }

    pub fn seat(&self, uid: &str) -> Option<usize> {
        self.players.iter().position(|p| p.uid == uid)
    }

    pub fn visible(&self, db: &Db, uid: &str, key: &str) -> bool {
        if self.seat(uid).is_some() {
            return true;
        }
        match self.config.access {
            Access::Public => true,
            Access::Private => key == self.key || self.invited.iter().any(|id| id == uid),
            Access::Club => crate::member(db, &self.config.club, uid),
        }
    }

    pub fn bot_target(&self) -> Option<&str> {
        if self.standard() {
            Some(&self.config.settings.preset)
        } else {
            self.rule_id.as_deref()
        }
    }

    pub(super) fn default_ranked(&self, db: &Db) -> bool {
        self.standard()
            && self.config.settings.official()
            && self
                .players
                .iter()
                .all(|p| !p.guest(db) && p.policy == Policy::Auto)
    }

    pub fn validate_players(&self, db: &Db) -> Result<(), String> {
        let cfg = &self.config;
        if cfg.capacity > 16 || self.players.len() > 16 {
            return Err("1卓の参加人数は16人までです。".into());
        }
        if cfg.capacity == 1 || cfg.capacity != 0 && cfg.capacity < self.players.len() {
            return Err("定員を参加人数以上、かつ2人以上にしてください。".into());
        }
        if cfg.first.is_some_and(|i| i >= self.players.len()) {
            return Err("先手の席がありません。先手を選び直してください。".into());
        }
        for p in &self.players {
            if p.guest(db) && cfg.ranked {
                return Err(
                    "ゲストはレート戦に参加できません。登録してから参加してください。".into(),
                );
            }
            if p.level != 0 {
                if p.publication
                    .as_ref()
                    .is_some_and(|b| Some(b.target.as_str()) != self.bot_target())
                {
                    return Err(
                        "対象プリセットが違う公開botがいます。先にそのbotを外してください。".into(),
                    );
                }
                if cfg.ranked && p.policy != Policy::Auto {
                    return Err("レート戦では公式botを使ってください。".into());
                }
                continue;
            }
            // Tournament eligibility is checked for the whole draw before round one.
            if !self.tournament
                && cfg.access == Access::Club
                && !crate::member(db, &cfg.club, &p.uid)
            {
                return Err(
                    "クラブに所属していない参加者がいます。参加者を確認してください。".into(),
                );
            }
            if !self.tournament
                && cfg.clock.mode == Mode::Correspondence
                && (p.guest(db) || p.uid != self.host && !crate::friends(db, &self.host, &p.uid))
            {
                return Err("通信対局はフレンド同士で参加してください。".into());
            }
        }
        Ok(())
    }

    pub fn validate(&self, db: &Db) -> Result<(), String> {
        let cfg = &self.config;
        if cfg.title.chars().count() > 40 || cfg.title.contains(char::is_control) {
            return Err("部屋名は改行なしで40文字以内にしてください。".into());
        }
        if cfg.ranked && (self.event_bundle.is_some() || !cfg.settings.official()) {
            return Err(
                "ルールが変更されています。レート戦は公式プリセットを選んでください。".into(),
            );
        }
        self.validate_players(db)?;
        cfg.clock.validate()?;
        cfg.settings.validate()
    }

    // Never start a game with bytecode lacking a server build record.
    pub(super) fn validate_saved_builds(&self) -> Result<(), String> {
        let mut checked = HashSet::new();
        for player in &self.players {
            if let Policy::Custom(wasm) = &player.policy {
                if checked.insert(wasm) {
                    player.policy.validate()?;
                }
                if player.bot_hash.is_none() {
                    return Err(
                        "自作botのビルド記録がありません。ソースを再ビルドして追加し直してください。".into(),
                    );
                }
            }
        }
        if let Some(bundle) = &self.event_bundle {
            bundle.validate()?;
            if self.rule_hash.is_none() {
                return Err(
                    "自作ルールのビルド記録がありません。ソースを開いて再ビルドしてください。"
                        .into(),
                );
            }
        }
        Ok(())
    }

    pub fn add_bots(&mut self, levels: impl IntoIterator<Item = u8>) -> Result<(), String> {
        let used: HashSet<_> = self.players.iter().map(|p| p.uid.clone()).collect();
        let mut counters = [0; 6];
        for level in levels {
            if !(1..=5).contains(&level) {
                return Err("botの強さを1から5の中から選んでください。".into());
            }
            let number = &mut counters[level as usize];
            let name = &profiles()[(level - 1) as usize].name;
            let uid = loop {
                *number += 1;
                let candidate = format!("bot:{name} {number}");
                if !used.contains(&candidate) {
                    break candidate;
                }
            };
            self.players.push(Player {
                uid,
                level,
                policy: Policy::Auto,
                bot_hash: None,
                publication: None,
                ready: true,
                wins: 0,
            });
        }
        Ok(())
    }

    // History identifies a bot by the seat UID even when the room is gone.
    // Keep the publication distinct from an official bot at the same level.
    pub(super) fn set_publication(&mut self, index: usize, bot: &PublishedBot) {
        let mut n = 1;
        let uid = loop {
            let candidate = format!("bot:{}（{}）v{} {n}", bot.name, bot.author, bot.version);
            if self.seat(&candidate).is_none() {
                break candidate;
            }
            n += 1;
        };
        self.players[index].uid = uid;
        self.players[index].publication = Some(bot.clone());
    }

    pub fn change_bot(&mut self, seat: usize, level: u8) -> Result<(), String> {
        if self.config.ranked {
            return Err("レート戦では参加中のbotの強さを変更できません。".into());
        }
        let Some(bot) = self.players.get(seat).filter(|p| p.level > 0) else {
            return Err("強さを変更するbotの席を確認してください。".into());
        };
        if bot.publication.is_some() {
            return Err("公開botの設定は作者が指定します。別のbotを追加してください。".into());
        }
        if bot.level != level {
            // Keep the designated opener, but this bot has a new identity.
            let policy = bot.policy.clone();
            let bot_hash = bot.bot_hash.clone();
            self.add_bots([level])?;
            let p = self.players.last_mut().unwrap();
            p.policy = policy;
            p.bot_hash = bot_hash;
            self.players.swap_remove(seat);
            self.reset_series();
        }
        Ok(())
    }

    pub fn unready(&mut self) {
        self.setup_revision += 1;
        for p in &mut self.players {
            p.ready = p.level > 0 || p.uid == self.host;
        }
    }

    fn former_guest(&self, db: &Db, uid: &str) -> bool {
        self.done()
            && db.users.get(uid).is_some_and(|user| {
                user.predates_account(self.created)
                    && user.predates_account(
                        crate::stats::finished_at(db, &self.id).unwrap_or(self.modified),
                    )
            })
    }

    // Carrying the old seats into a new room would publish the account behind
    // an anonymized guest. A deleted player cannot accept an invitation either.
    pub(super) fn can_repeat_seats(&self, db: &Db) -> bool {
        self.players.iter().all(|p| {
            p.level > 0
                || (db.users.get(&p.uid).is_some_and(|u| !u.deleted)
                    && !self.former_guest(db, &p.uid))
        })
    }
    // Keep aliases distinct within this replay without linking to a later account.
    fn display_id(&self, db: &Db, uid: &str) -> String {
        if self.former_guest(db, uid) {
            format!("guest-{}", self.seat(uid).map_or(0, |seat| seat + 1))
        } else {
            uid.to_owned()
        }
    }

    /// Line breaks, colons and duplicate display names cannot identify players
    /// uniquely in the plain-text score sheet.
    pub fn names(&self, db: &Db) -> Vec<String> {
        let mut names = Vec::with_capacity(self.players.len());
        let mut used = HashMap::new();
        for p in &self.players {
            let raw = if self.former_guest(db, &p.uid) {
                "ゲスト".to_owned()
            } else {
                p.name(db)
            };
            let base = raw.replace(':', "：").replace(char::is_control, " ");
            let mut name = base.clone();
            let mut i = *used.get(&base).unwrap_or(&1);
            while used.contains_key(&name) {
                i += 1;
                name = format!("{base} ({i})");
            }
            if i != 1 {
                used.insert(base, i);
            }
            used.insert(name.clone(), 1);
            names.push(name);
        }
        names
    }

    pub(super) fn label(&self) -> String {
        self.event_bundle
            .as_ref()
            .and_then(|b| b.preset["name"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| self.config.settings.preset_label().to_string())
    }
    pub fn started(&self) -> bool {
        self.event_game.is_some()
    }
    pub fn spectator_chat(&self) -> bool {
        self.config.ranked || self.tournament
    }
    pub fn done(&self) -> bool {
        self.event_game.as_ref().is_some_and(|g| g.finished())
    }
    /// Standard presets, including modified rule details, have a numeric
    /// score sheet for review and records. A custom preset never has one.
    pub fn standard(&self) -> bool {
        self.event_bundle.is_none()
    }
    /// Cache the completed score sheet used by review, records and learning.
    pub fn record(&self) -> Option<Arc<Game>> {
        let table = self
            .event_game
            .as_ref()
            .filter(|t| self.standard() && t.finished())?;
        self.record
            .get_or_init(|| {
                table
                    .record(self.config.settings.clone())
                    .ok()
                    .map(Arc::new)
            })
            .clone()
    }

    pub fn phase(&self) -> &'static str {
        if !self.started() {
            "waiting"
        } else if self.done() {
            "finished"
        } else {
            "playing"
        }
    }

    // Project eligibility for this visitor without handing out a friend list.
    // Joining is still checked against the latest state in validate_players.
    pub(super) fn restriction(&self, db: &Db, uid: &str) -> Option<&'static str> {
        if self.started() || self.seat(uid).is_some() {
            return None;
        }
        let cfg = &self.config;
        let guest = db.users.get(uid).is_none_or(|user| user.handle.is_empty());
        if self.tournament {
            Some("tournament")
        } else if self.players.len() >= 16 || cfg.capacity > 0 && self.players.len() >= cfg.capacity
        {
            Some("full")
        } else if cfg.ranked && guest {
            Some("rated")
        } else if cfg.clock.mode == Mode::Correspondence
            && (guest || !crate::friends(db, &self.host, uid))
        {
            Some("friends")
        } else {
            None
        }
    }

    pub fn summary(&self, db: &Db, uid: &str) -> Value {
        let cfg = &self.config;
        let host = db
            .users
            .get(&self.host)
            .map(|u| u.name.as_str())
            .unwrap_or("退会したユーザー");
        let seat = self.seat(uid);
        json!({
            "id": self.id,
            "host": host,
            "isHost": self.host == uid,
            "title": cfg.title,
            "seats": self.players.len(),
            "capacity": cfg.capacity,
            "ranked": cfg.ranked,
            "access": cfg.access,
            "club": cfg.club,
            "clock": cfg.clock,
            "label": self.label(),
            "official": self.standard() && cfg.settings.official(),
            "openHands": cfg.settings.open_hands,
            "spectatorHands": cfg.spectator_hands,
            "restriction": self.restriction(db, uid),
            "phase": self.phase(),
            "paused": self.paused,
            "joined": seat.is_some(),
            "invited": self.invited.iter().any(|id| id == uid),
            "myTurn": self.event_game.as_ref().is_some_and(|g|!g.finished() && Some(g.turn())==seat),
            "tournament": self.tournament,
            "round": self.round,
            "created": self.created,
            "bots": self.players.iter().filter(|p| p.level>0).count(),
        })
    }

    pub fn view(&self, db: &Db, uid: &str) -> Value {
        let me = self.seat(uid);
        let watch = me.is_none();
        // Play always uses the table's own view. A finished standard table
        // also carries the score sheet used by the result and review pages.
        let record = self.record();
        let view = record.as_ref().map(|game| game.view(me, 0));
        let names = self.names(db);
        let players: Vec<Value> = self
            .players
            .iter()
            .zip(&names)
            .map(|(p, name)| {
                let mut value = p.public(db, name);
                if p.level > 0 {
                    if let Some(bot) = &p.publication {
                        value["botKind"] = json!("published");
                        value["botId"] = json!(bot.id);
                        value["botVersion"] = json!(bot.version);
                    } else if p.policy != Policy::Auto {
                        value["botKind"] = json!("custom");
                    } else if self.standard() {
                        value["botKind"] = json!("official");
                        value["botId"] = json!(profiles()[(p.level - 1) as usize].id);
                    } else {
                        value["botKind"] = json!("auto");
                    }
                    if self.standard()
                        && self.config.settings.official()
                        && p.policy == Policy::Auto
                    {
                        value["botRating"] = json!(crate::stats::bot_rating(
                            &self.config.settings.preset,
                            p.level
                        ));
                    }
                }
                if self.former_guest(db, &p.uid) {
                    value["uid"] = json!(self.display_id(db, &p.uid));
                    value["guest"] = json!(true);
                    value["handle"] = json!("");
                    value["icon"] = json!("");
                } else if let Some(user) = db.users.get(&p.uid) {
                    user.add_icon_url(&mut value);
                }
                value
            })
            .collect();
        let rematch = self.rematch.as_ref().filter(|id| {
            self.can_repeat_seats(db)
                && db
                    .play
                    .rooms
                    .get(*id)
                    .is_some_and(|r| r.visible(db, uid, ""))
        });
        let mut out = json!({
            "id": self.id, "me": me, "host": self.display_id(db,&self.host),
            "botTarget": self.bot_target(),
            "players": players, "config": self.config, "phase": self.phase(),
            "setupRevision": self.setup_revision,
            "official": self.standard() && self.config.settings.official(), "custom": !self.standard(), "label": self.label(),
            "tournament": self.tournament, "practice": self.practice,
            "practiceFrom": self.practice_from, "previous": self.previous,
            "round": self.round, "rematch": rematch, "paused": self.paused,
            "timer": self.timer,
            "view": view,
        });
        if !self.event_id.is_empty() {
            out["eventId"] = json!(self.event_id);
        }
        if let Some(deadline) = self.solo_deadline() {
            out["timer"]["deadline"] = json!(deadline);
        }
        // Never turn a stream link or an invitation to one table into an
        // invitation to another. Guest aliases must not link to new accounts.
        if let Some(id) = self.previous_id.as_ref()
            && let Some(prior) = db.play.rooms.get(id)
            && prior.rematch.as_deref() == Some(self.id.as_str())
            && (self.config.access == Access::Public && prior.config.access == Access::Public
                || me.is_some() && prior.seat(uid).is_some())
            && self.can_repeat_seats(db)
            && prior.can_repeat_seats(db)
        {
            out["previousId"] = json!(id);
        }
        if !watch {
            out["key"] = json!(self.key);
        }
        if !watch || self.spectator_chat() {
            let messages = self.chat.iter().filter(|msg| !watch || msg.spectators);
            out["chat"] = json!(messages.map(|msg| {
                json!({
                    "uid": self.display_id(db,&msg.uid), "body": msg.body, "at": msg.at,
                    "name": if self.former_guest(db,&msg.uid) {"ゲスト"} else {self.seat(&msg.uid).map(|i|names[i].as_str()).unwrap_or_else(|| db.users.get(&msg.uid).map_or("退会したユーザー", |u| u.name.as_str()))},
                })
            }).collect::<Vec<_>>());
        }
        if self.done() {
            if let Some(game) = &record {
                out["score"] = json!(game.score_sheet(&names));
            }
            // The list of new encounters belongs to the player. Only rating
            // deltas, already public for ranked games, are shared with others.
            let mut result = json!({});
            if let Some(entries) = self.result.as_object() {
                for (id, details) in entries {
                    if id == uid {
                        result[id] = details.clone();
                    } else if self.config.ranked {
                        result[id] = json!({"delta":details["delta"]});
                    }
                }
            }
            out["result"] = result;
        }
        out
    }
}

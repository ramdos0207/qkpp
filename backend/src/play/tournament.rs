//! The saved build, not a reference to an editable project, is reused at every board.
use super::*;
use qk_engine::events::Bundle;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tournament {
    pub config: Config,
    bundle: Option<Bundle>,
    rule_hash: Option<String>,
    rule_id: Option<String>,
}

impl Tournament {
    pub fn legacy(preset: &str, spectator_hands: bool) -> Self {
        Self {
            config: Config {
                capacity: 2,
                ranked: true,
                settings: Settings::preset(preset),
                spectator_hands,
                ..Default::default()
            },
            bundle: None,
            rule_hash: None,
            rule_id: None,
        }
    }

    pub fn custom_preset(&self) -> Option<&Value> {
        self.bundle.as_ref().map(|b| &b.preset)
    }

    pub fn custom_name(&self) -> Option<&str> {
        self.bundle
            .as_ref()
            .map(|b| b.preset["name"].as_str().unwrap_or("自作卓"))
    }

    pub fn configure(db: &Db, uid: &str, data: &Value, old: Option<&Self>) -> Result<Self, String> {
        if ["eventBundle", "bundle", "wasm", "botWasm"]
            .iter()
            .any(|k| data.get(k).is_some())
        {
            return Err("ビルドIDを指定してください。".into());
        }
        let preset = string(data, "preset");
        let mut config = Self::legacy(preset, data["spectatorHands"] == true).config;
        if let Some(cfg) = data.get("config") {
            config = parse(cfg)?;
            if cfg.get("settings").is_none() {
                config.settings = Settings::preset(preset);
            }
        }
        if config.settings.preset != preset || config.first.is_some_and(|i| i > 1) {
            return Err("プリセットと先手の席を確認してください。".into());
        }
        config.capacity = 2;
        if config.access != Access::Club {
            config.club.clear();
        } else if !crate::member(db, &config.club, uid)
            && !old.is_some_and(|o| o.config.club == config.club)
        {
            return Err("公開先に所属クラブを選択してください。".into());
        }
        if data["onsite"] == true {
            config.spectator_hands = false;
        }
        let mut trial = Room::new(uid, now());
        trial.tournament = true;
        trial.add_bots([1])?;
        if data["keepPreset"] == true {
            let old = old
                .filter(|o| o.bundle.is_some())
                .ok_or("自作プリセットを選び直してください。")?;
            trial.config = old.config.clone();
            trial.event_bundle = old.bundle.clone();
            trial.rule_hash = old.rule_hash.clone();
            trial.rule_id = old.rule_id.clone();
        }
        configure_room(db, uid, data, &mut trial, config)?;
        trial.validate_saved_builds()?;
        // Catch decks and custom presets that cannot deal to two seats before accepting entries.
        let bundle = match &trial.event_bundle {
            Some(b) => b.clone(),
            None => Bundle::configured(&trial.config.settings)?,
        };
        Table::new(bundle, trial.names(db), 0, trial.config.first)?;
        Ok(Self {
            config: trial.config,
            bundle: trial.event_bundle,
            rule_hash: trial.rule_hash,
            rule_id: trial.rule_id,
        })
    }

    pub fn validate_draw(&self, db: &Db, players: &[&String]) -> Result<(), String> {
        for (i, p) in players.iter().enumerate() {
            if p.starts_with("bot:") {
                continue;
            }
            if self.config.access == Access::Club && !crate::member(db, &self.config.club, p) {
                return Err(
                    "卓の公開先クラブに所属していない選手がいます。公開範囲を確認してください。"
                        .into(),
                );
            }
            if self.config.clock.mode == Mode::Correspondence
                && players[..i]
                    .iter()
                    .any(|other| !other.starts_with("bot:") && !crate::friends(db, other, p))
            {
                return Err("通信対局では対戦する選手同士がフレンドである必要があります。時計か参加者を確認してください。".into());
            }
        }
        Ok(())
    }

    pub fn open(
        &self,
        db: &mut Db,
        owner: &str,
        players: &[String],
        bots: &HashMap<String, u8>,
        title: &str,
        event: (&str, usize),
    ) -> String {
        let host = players
            .iter()
            .find(|p| !bots.contains_key(*p))
            .map_or(owner, String::as_str);
        let mut room = Room::new(host, now());
        room.tournament = true;
        room.event_id = event.0.into();
        room.round = event.1;
        room.config = self.config.clone();
        room.event_bundle = self.bundle.clone();
        room.rule_hash = self.rule_hash.clone();
        room.rule_id = self.rule_id.clone();
        room.config.title = title.chars().take(40).collect();
        room.players = players
            .iter()
            .map(|uid| {
                let level = bots.get(uid).copied().unwrap_or_default();
                Player {
                    level,
                    ..Player::human(uid, level > 0)
                }
            })
            .collect();
        if room.players.iter().all(|p| p.ready) {
            // An invalid custom deal stays in the waiting room for a host ruling.
            if let Err(error) = room.start(db, now()) {
                notify(db, owner, "event", &error, &format!("/room/{}", room.id));
            }
        }
        let id = room.id.clone();
        db.play.rooms.insert(id.clone(), room.into());
        id
    }
}

pub(crate) fn resign_tournament(
    db: &mut Db,
    room: &str,
    uid: &str,
    voluntary: bool,
) -> Result<bool, String> {
    let target = db
        .play
        .rooms
        .get(room)
        .filter(|r| r.tournament && r.seat(uid).is_some())
        .ok_or("大会卓を確認してください。")?;
    if target.started() {
        if !voluntary && !(target.paused && target.players.iter().all(|p| p.level > 0)) {
            return Err("対局中です。未開始の卓か休止中のbot同士の卓を選んでください。".into());
        }
        write(db, uid, "play.leave", &json!({"id":room}))?;
        Ok(true)
    } else {
        cancel_tournament(db, room)?;
        Ok(false)
    }
}

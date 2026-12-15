use super::{
    bot,
    clock::{Mode, Timers},
    room::Room,
};
use crate::{Db, encounter, finish, notify, now};
use qk_engine::{Action, Game};

impl Room {
    pub fn start(&mut self, db: &mut Db, now: i64) -> Result<(), String> {
        if self.players.len() < 2 || self.players.iter().any(|p| !p.ready) {
            return Err("2人以上で全員の準備が整ってから開始してください。".into());
        }
        self.validate(db)?;
        let cfg = &self.config;
        let mut game = Game::new(cfg.settings.clone(), self.players.len(), cfg.first)?;
        if cfg.settings.preset == "classic" && !self.previous.is_empty() {
            game.exchange(&self.previous)?;
        }
        self.begin(db, game, now);
        Ok(())
    }

    pub fn begin(&mut self, db: &mut Db, game: Game, now: i64) {
        self.timer = Timers::new(self.config.clock, self.players.len(), now);
        self.notify_turn(db, game.turn);
        self.game = Some(game);
    }

    fn notify_turn(&self, db: &mut Db, seat: usize) {
        let p = &self.players[seat];
        if p.level > 0 || self.practice {
            return;
        }
        let path = format!("/room/{}", self.id);
        let correspondence = self.config.clock.mode == Mode::Correspondence;
        if correspondence || !db.online.contains(&p.uid) {
            let kind = if correspondence { "async" } else { "turn" };
            let label = if correspondence {
                "通信対局"
            } else {
                "対局"
            };
            notify(
                db,
                &p.uid,
                kind,
                &format!("{label}であなたの手番です。"),
                &path,
            );
        }
    }

    fn conclude(&mut self, db: &mut Db) {
        let game = self.game.as_ref().unwrap();
        for &winner in game.rank.iter().take(if game.team() { 2 } else { 1 }) {
            self.players[winner].wins += 1;
        }
        if self.practice {
            if self.config.settings.preset == "classic" {
                return;
            }
            for (i, m) in game.log.iter().enumerate() {
                let p = &self.players[m.seat];
                if p.level != 0 || m.penalty || m.value.is_empty() || m.value == "X" {
                    continue;
                }
                if let Action::Play { cards, .. } = &m.action {
                    let made = cards
                        .iter()
                        .filter_map(|c| c.chars().next())
                        .collect::<String>();
                    let path = format!("/replay/{}/{}", self.id, i + 1);
                    encounter(db, &p.uid, "learn", &m.value, &made, &path);
                }
            }
        } else {
            let uids = self
                .players
                .iter()
                .map(|p| p.uid.clone())
                .collect::<Vec<_>>();
            self.result = finish(db, &self.id, game, &uids, self.config.ranked);
        }
    }

    pub fn act(
        &mut self,
        db: &mut Db,
        seat: usize,
        action: Action,
        now: i64,
    ) -> Result<(), String> {
        let game = self
            .game
            .as_mut()
            .ok_or("対局前です。開始までお待ちください。")?;
        if game.finished() {
            return Err("対局は終了しました。結果をご確認ください。".into());
        }
        let from = game.turn;
        let timeout = matches!(action, Action::Timeout);
        // A draw or face-up card transfer uses the rest of the current turn,
        // so it must not reset a deadline or receive a Fischer increment.
        let same_turn = matches!(
            action,
            Action::Draw | Action::Give { .. } | Action::Discard { .. }
        );
        if from != seat && !matches!(action, Action::Leave) {
            return Err("今は相手の手番です。自分の手番をお待ちください。".into());
        }
        game.act(seat, action)?;
        self.bot = None;
        self.modified = now;
        if game.finished() {
            self.timer.deadline = None;
            self.conclude(db);
        } else if !same_turn && (seat == from || game.turn != from) {
            let to = game.turn;
            self.timer
                .advance(self.config.clock, from, to, now, timeout);
            self.notify_turn(db, to);
        }
        Ok(())
    }

    /// A room whose human participants have all disconnected must not produce
    /// timeout records forever. Pause only on the boundary between turns.
    fn abandoned(&self, db: &Db) -> bool {
        if self.config.clock.mode == Mode::Correspondence {
            return false;
        }
        let game = self.game.as_ref().unwrap();
        let mut absent = false;
        for (i, p) in self.players.iter().enumerate() {
            if p.level > 0 || game.left.contains(&i) || game.rank.contains(&i) {
                continue;
            }
            if self.timer.misses[i] < 2 || db.online.contains(&p.uid) {
                return false;
            }
            absent = true;
        }
        absent
    }

    pub fn resume(&mut self, now: i64) {
        self.paused = false;
        if let Some(deadline) = &mut self.timer.deadline {
            *deadline += now - self.timer.since;
        }
        self.timer.since = now;
    }
}

/// Process at most one action per table in a tick. Expiry always wins races
/// against a delayed bot. On restart an in-flight bot can safely think again.
pub fn tick(db: &mut Db) -> bool {
    tick_at(db, now())
}

pub(super) fn tick_at(db: &mut Db, now: i64) -> bool {
    let before = db.play.rooms.len();
    db.play.rooms.retain(|_, room| {
        if room.game.is_some() || room.tournament {
            return true;
        }
        if room.players.iter().any(|p| db.online.contains(&p.uid)) {
            room.empty_since = None;
            return true;
        }
        let empty_since = room.empty_since.get_or_insert(now);
        let grace = if room.config.clock.mode == Mode::Correspondence {
            7 * 86_400_000
        } else {
            900_000
        };
        now - *empty_since < grace
    });
    let mut moves = Vec::new();
    for (id, room) in &mut db.play.rooms {
        let Some(game) = &room.game else { continue };
        if game.finished() || room.paused {
            continue;
        }
        let level = room.players[game.turn].level;
        if room.timer.expired(now) {
            moves.push((id.clone(), game.turn, None));
        } else if level > 0
            && let Some(action) = bot::poll(&mut room.bot, game, level, now)
        {
            moves.push((id.clone(), game.turn, Some(action)));
        }
    }
    let mut changed = db.play.rooms.len() != before;
    for (id, seat, action) in moves {
        if let Some(action) = action {
            // Run the identical JSON command, player and revision checks as a
            // WebSocket peer, without creating a second privileged move path.
            let room = &db.play.rooms[&id];
            let uid = room.players[seat].uid.clone();
            let index = room.game.as_ref().unwrap().log.len();
            for proposed in [action, Action::Pass] {
                let data = serde_json::json!({"id":id, "index":index, "action":proposed});
                if super::write_at(db, &uid, "play.action", &data, now).is_ok() {
                    changed = true;
                    break;
                }
            }
        } else {
            let mut room = db.play.rooms[&id].clone();
            if room.act(db, seat, Action::Timeout, now).is_ok() {
                changed = true;
                if !room.done() && room.abandoned(db) {
                    room.paused = true;
                }
                db.play.rooms.insert(id, room);
            }
        }
    }
    changed
}

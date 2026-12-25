use super::{
    bot,
    clock::{Mode, Timers},
    room::Room,
};
use crate::{Db, encounter, finish, notify, now};
use qk_engine::{
    Action,
    events::{Bundle, Table},
};

const IDLE_MS: i64 = 15 * 60_000;
const DAY_MS: i64 = 24 * 60 * 60_000;
pub(super) const WEEK_MS: i64 = 7 * DAY_MS;

enum IdleAction {
    Discard,
    Resign,
    ResumeBot,
}

impl Room {
    fn retention(&self) -> i64 {
        if self.practice { DAY_MS } else { WEEK_MS }
    }

    // Independent of the turn clock. Check even while paused, before polling
    // bots, and on a late request racing the next tick.
    fn idle_action(&self, now: i64) -> Option<IdleAction> {
        if now < self.idle_deadline
            || self.tournament
            || self.config.clock.mode == Mode::Correspondence
        {
            return None;
        }
        let game = self.event_game.as_ref()?;
        if game.finished() {
            return None;
        }
        if !self.config.ranked
            || !self
                .players
                .iter()
                .enumerate()
                .any(|(i, p)| p.level == 0 && game.active(i))
        {
            return Some(IdleAction::Discard);
        }
        if self.rated_solo() {
            return None; // Existing 24-hour or consecutive-miss rule.
        }
        if self.players[game.turn()].level > 0 {
            return self.paused.then_some(IdleAction::ResumeBot);
        }
        Some(IdleAction::Resign)
    }

    pub(super) fn idle_expired(&self, now: i64) -> bool {
        self.idle_action(now).is_some()
    }

    // Use the original seats, even if other humans have since left or won.
    fn rated_solo(&self) -> bool {
        self.config.ranked && self.players.iter().filter(|p| p.level == 0).count() == 1
    }

    fn playing_solo(&self, uid: &str) -> bool {
        self.host == uid
            && self.event_game.as_ref().is_some_and(|game| {
                !game.finished()
                    && self.rated_solo()
                    && self.seat(uid).is_some_and(|i| game.active(i))
            })
    }

    // Derive this from the persisted turn start, including for existing games.
    // Chat, draws and reconnects must not move the deadline.
    pub(super) fn solo_deadline(&self) -> Option<i64> {
        let game = self.event_game.as_ref()?;
        (self.config.clock.mode == Mode::None
            && !game.finished()
            && self.players[game.turn()].level == 0
            && self.rated_solo())
        .then(|| self.timer.since + DAY_MS)
    }

    pub(super) fn expired(&self, now: i64) -> bool {
        self.timer.expired(now) || self.solo_deadline().is_some_and(|end| now >= end)
    }

    pub fn start(&mut self, db: &mut Db, now: i64) -> Result<(), String> {
        if self.rated_solo() && db.play.rooms.values().any(|r| r.playing_solo(&self.host)) {
            return Err("進行中のbotとのレート戦があります。ロビーの「参加・招待」から再開するか、投了してください。".into());
        }
        self.start_with_seed(db, now, rand::random())
    }

    pub(super) fn start_with_seed(
        &mut self,
        db: &mut Db,
        now: i64,
        seed: u64,
    ) -> Result<(), String> {
        if self.players.len() < 2 || self.players.iter().any(|p| !p.ready) {
            return Err("2人以上で全員の準備が整ってから開始してください。".into());
        }
        self.validate(db)?;
        self.validate_saved_builds()?;
        let settings = &self.config.settings;
        let bundle = match &self.event_bundle {
            Some(bundle) => bundle.clone(),
            None => Bundle::configured(settings)?,
        };
        let names = self.names(db);
        let mut game = if let Some(previous) = self
            .previous_id
            .as_ref()
            .and_then(|k| db.play.rooms.get(k))
            .filter(|room| {
                room.config.settings == *settings
                    && room.event_bundle == self.event_bundle
                    && room
                        .players
                        .iter()
                        .map(|p| &p.uid)
                        .eq(self.players.iter().map(|p| &p.uid))
            })
            .and_then(|room| room.event_game.as_ref())
        {
            let mut game = previous.clone();
            game.restore()?;
            if self.standard() {
                game.use_builtin_bot(&settings.preset)?;
            }
            game.rematch(seed, self.config.first)?;
            game
        } else {
            let mut game = Table::new(bundle, names.clone(), seed, self.config.first)?;
            if self.standard() {
                game.use_builtin_bot(&settings.preset)?;
            }
            game
        };
        game.set_names(names)?;
        game.view(Some(game.turn()), Default::default())?;
        self.begin(db, game, now);
        Ok(())
    }

    /// Start play on a prepared table: a new deal, a rematch or a practice
    /// position. Every table is driven by the same event engine.
    pub fn begin(&mut self, db: &mut Db, game: Table, now: i64) {
        self.idle_deadline = now + self.retention();
        self.timer = Timers::new(self.config.clock, self.players.len(), now);
        self.notify_turn(db, game.turn());
        self.bot = None;
        self.event_game = Some(game);
    }

    pub(super) fn event_step(
        &mut self,
        db: &mut Db,
        seat: usize,
        action: Option<(usize, qk_engine::events::Input)>,
        timeout: bool,
        now: i64,
    ) -> Result<(), String> {
        let retention = self.retention();
        let game = self.event_game.as_mut().ok_or("対局前です。")?;
        game.restore()?;
        let from = game.turn();
        let turn = game.turn_number();
        let elapsed = (now - self.timer.since).clamp(0, i32::MAX as i64) as u32;
        if timeout {
            game.timeup(elapsed)?
        } else if let Some((index, input)) = action {
            game.act(seat, index, input, elapsed)?
        } else {
            game.leave(seat)?
        }
        self.bot = None;
        self.modified = now;
        // Automatic passes and stalled bots cannot keep a room alive.
        if !timeout && (self.players[seat].level == 0 || game.idle_turns() == 0) {
            self.idle_deadline = now + retention;
        }
        let finished = game.finished();
        if finished || game.turn_number() != turn {
            if !self.practice {
                crate::social::clear_turn(db, &self.players[from].uid, &self.id);
            }
            if finished {
                self.timer.deadline = None;
                self.paused = false;
                self.finish(db);
            } else {
                let to = game.turn();
                self.timer
                    .advance(self.config.clock, from, to, now, timeout);
                self.notify_turn(db, to);
                if self.stalled_bots() {
                    self.paused = true;
                }
            }
        }
        Ok(())
    }

    fn notify_turn(&self, db: &mut Db, seat: usize) {
        let p = &self.players[seat];
        if p.level > 0 || self.practice {
            return;
        }
        let path = format!("/room/{}", self.id);
        let correspondence = self.config.clock.mode == Mode::Correspondence;
        // An online user may be browsing another page. The table suppresses
        // duplicate popups locally. A turn notice expires at the next move.
        let kind = if correspondence { "async" } else { "turn" };
        let label = match self.config.title.as_str() {
            "" if correspondence => "通信対局",
            "" => "対局",
            title => title,
        };
        notify(
            db,
            &p.uid,
            kind,
            &format!("{label}であなたの手番です。"),
            &path,
        );
    }

    pub(super) fn finish(&mut self, db: &mut Db) {
        if let Some(batch) = &mut db.pending {
            batch.finished.push(self.id.clone());
        } else {
            self.conclude(db);
        }
    }

    pub(super) fn conclude(&mut self, db: &mut Db) {
        let table = self.event_game.as_ref().unwrap();
        for (p, &rank) in self.players.iter_mut().zip(table.ranks()) {
            if rank == 1 {
                p.wins += 1
            }
        }
        let record = self.record();
        if self.practice {
            let Some(game) = record.filter(|g| !g.settings.is_classic()) else {
                return;
            };
            for (i, m) in game.log.iter().enumerate().skip(self.practice_from) {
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
            return;
        }
        let uids = self
            .players
            .iter()
            .map(|p| p.uid.clone())
            .collect::<Vec<_>>();
        self.result = match record {
            Some(game) => finish(db, &self.id, &game, &uids, self.config.ranked),
            None => crate::stats::finish_events(db, &self.id, table, &uids),
        };
        if self.tournament {
            let winner = match table.ranks() {
                [a, b] if a < b => Some(0),
                [a, b] if b < a => Some(1),
                _ => None,
            };
            crate::events::completed(db, &self.id, winner.map_or("", |i| &uids[i]));
        }
    }

    /// A custom deck or a no-draw rule can leave bots with nothing to play.
    /// When only bots remain and no card has moved for two complete circuits,
    /// stop; a manual resume then grants two more circuits.
    fn stalled_bots(&self) -> bool {
        let table = self.event_game.as_ref().unwrap();
        if self.players[table.turn()].level == 0 {
            return false;
        }
        let mut remaining = 0;
        for (seat, player) in self.players.iter().enumerate() {
            if !table.active(seat) {
                continue;
            }
            if player.level == 0 {
                return false;
            }
            remaining += 1;
        }
        let idle = table.idle_turns();
        remaining >= 2 && idle > 0 && idle.is_multiple_of(remaining * 2)
    }

    /// A lobby tab can keep a player online indefinitely. In ordinary games
    /// use missed turns, leaving tournament reconnection rules unchanged.
    fn abandoned(&self, db: &Db) -> bool {
        if self.config.clock.mode == Mode::Correspondence || self.rated_solo() {
            return false;
        }
        let table = self.event_game.as_ref().unwrap();
        let mut absent = false;
        for (i, p) in self.players.iter().enumerate() {
            if p.level > 0 || !table.active(i) {
                continue;
            }
            if self.timer.misses[i] < 2 || self.tournament && db.online.contains(&p.uid) {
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
pub fn tick(db: &mut Db) -> Option<Db> {
    pending(db, now())
}

#[cfg(test)]
pub(super) fn tick_at(db: &mut Db, now: i64) -> bool {
    if let Some(next) = pending(db, now) {
        *db = next;
        true
    } else {
        false
    }
}

fn pending(current: &mut Db, now: i64) -> Option<Db> {
    // Poll only ephemeral state in place. No game, user or log needs to be
    // copied to advance an idle clock. Stage persistent edits separately.
    let mut expired = vec![];
    let mut pauses = vec![];
    let mut moves = vec![];
    for (id, room) in current.play.rooms.iter_mut() {
        let Some(game) = &room.event_game else {
            if !room.tournament {
                if room.players.iter().any(|p| current.online.contains(&p.uid)) {
                    if room.empty_since.is_some() {
                        room.empty_since = None;
                    }
                } else {
                    let grace = if room.config.clock.mode == Mode::Correspondence {
                        WEEK_MS
                    } else {
                        IDLE_MS
                    };
                    if now - *room.empty_since.get_or_insert(now) >= grace {
                        expired.push(id.clone());
                    }
                }
            }
            continue;
        };
        if game.finished() {
            continue;
        }
        let turn = game.turn();
        if let Some(action) = room.idle_action(now) {
            match action {
                IdleAction::Discard => expired.push(id.clone()),
                IdleAction::Resign => moves.push((id.clone(), turn, None)),
                IdleAction::ResumeBot => pauses.push((id.clone(), false)),
            }
            continue;
        }
        if room.paused {
            // Older servers paused rated solo games after two misses, often
            // on a bot turn. Give the player a chance to finish the game.
            if room.playing_solo(&room.host) && room.timer.misses.iter().any(|&m| m >= 2) {
                pauses.push((id.clone(), false));
            }
            continue;
        }
        let level = room.players[turn].level;
        if room.expired(now) {
            moves.push((id.clone(), turn, None));
        } else if level == 0
            && room.config.clock.mode == Mode::None
            && !room.practice
            && !room.tournament
            && !room.rated_solo()
            && now - room.timer.since >= IDLE_MS
        {
            pauses.push((id.clone(), true));
        } else if level > 0 {
            if let Some(job) = &room.bot {
                if let Some(request) = job.poll(now) {
                    moves.push((id.clone(), turn, Some(request)));
                    room.bot = None;
                }
            } else {
                room.bot = bot::start(room, now);
            }
        }
    }
    if expired.is_empty() && moves.is_empty() && pauses.is_empty() {
        return None;
    }
    let mut staged = current.clone();
    let db = &mut staged;
    let mut changed = !expired.is_empty() || !pauses.is_empty();
    for id in expired {
        let room = db.play.rooms.remove(&id).unwrap();
        if let Some(game) = &room.event_game {
            crate::social::clear_turn(db, &room.players[game.turn()].uid, &id);
        }
    }
    for (id, pause) in pauses {
        let room = db.play.rooms.get_mut(&id).unwrap();
        if pause {
            room.paused = true;
        } else {
            room.resume(now);
        }
    }
    for (id, seat, request) in moves {
        if let Some(mut request) = request {
            // Bot names repeat across rooms. Bind this channel to the one
            // room it was created for and accept only a play.action command.
            if request["op"] != "play.action" || request["data"]["id"] != id {
                continue;
            }
            let room = &db.play.rooms[&id];
            let uid = room.players[seat].uid.clone();
            let data = &mut request["data"];
            if !data["action"].is_null()
                && super::write_at(db, &uid, "play.action", data, now).is_ok()
            {
                changed = true;
                continue;
            }
            // Nothing acceptable was found, or a rule rejected the proposal.
            // End this exact turn like a timeout; never touch a later turn.
            let mut room = db.play.rooms[&id].clone();
            let current = room.event_game.as_ref().is_some_and(|g| {
                !g.finished() && g.turn() == seat && data["index"] == g.revision()
            });
            if current && room.event_step(db, seat, None, true, now).is_ok() {
                changed = true;
                db.play.rooms.insert(id, room);
            }
        } else {
            let mut room = db.play.rooms[&id].clone();
            let idle = matches!(room.idle_action(now), Some(IdleAction::Resign));
            let resign = idle
                || room.players[seat].level == 0
                    && room.rated_solo()
                    && (room.config.clock.mode == Mode::None || room.timer.misses[seat] >= 1);
            if idle {
                room.paused = false;
            }
            if room.event_step(db, seat, None, !resign, now).is_err()
                || !idle && !room.done() && room.abandoned(db)
            {
                room.paused = true;
            }
            changed = true;
            db.play.rooms.insert(id, room);
        }
    }
    changed.then_some(staged)
}

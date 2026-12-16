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
        let settings = &self.config.settings;
        let custom = self.event_bundle.is_some();
        let bundle = match &self.event_bundle {
            Some(bundle) => bundle.clone(),
            None => qk_engine::events::Bundle::configured(settings)?,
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
            game.rematch(rand::random(), self.config.first)?;
            game
        } else {
            qk_engine::events::Table::new(bundle, names.clone(), rand::random(), self.config.first)?
        };
        game.set_names(names)?;
        game.view(Some(game.turn()), Default::default())?;
        self.timer = Timers::new(self.config.clock, self.players.len(), now);
        self.notify_turn(db, game.turn());
        if !custom {
            self.game = Some(game.opening(settings.clone())?);
        }
        self.event_game = Some(game);
        Ok(())
    }

    pub(super) fn event_step(
        &mut self,
        db: &mut Db,
        seat: usize,
        action: Option<(usize, qk_engine::events::Input)>,
        timeout: bool,
        now: i64,
    ) -> Result<(), String> {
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
        if let Some(projection) = &mut self.game {
            game.project_move(projection)?;
        }
        self.delayed.take();
        self.bot = None;
        self.modified = now;
        if game.finished() || game.turn_number() != turn {
            crate::social::clear_turn(db, &self.players[from].uid, &self.id);
            if game.finished() {
                self.timer.deadline = None;
                self.paused = false;
                if self.game.is_some() {
                    self.conclude(db);
                } else {
                    for (p, &rank) in self.players.iter_mut().zip(game.ranks()) {
                        if rank == 1 {
                            p.wins += 1
                        }
                    }
                    let players = self
                        .players
                        .iter()
                        .map(|p| p.uid.clone())
                        .collect::<Vec<_>>();
                    self.result = crate::stats::finish_events(db, &self.id, game, &players);
                }
            } else {
                let to = game.turn();
                self.timer
                    .advance(self.config.clock, from, to, now, timeout);
                self.notify_turn(db, to);
                if self.game.is_some() && self.stalled_bots() {
                    self.paused = true;
                }
            }
        }
        Ok(())
    }
    pub fn begin(&mut self, db: &mut Db, game: Game, now: i64) {
        self.timer = Timers::new(self.config.clock, self.players.len(), now);
        self.notify_turn(db, game.turn);
        self.delayed.take();
        self.game = Some(game);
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

    fn conclude(&mut self, db: &mut Db) {
        let game = self.game.as_ref().unwrap();
        for &winner in game.rank.iter().take(if game.team() { 2 } else { 1 }) {
            self.players[winner].wins += 1;
        }
        if self.practice {
            if self.config.settings.is_classic() {
                return;
            }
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
        if let Some(table) = &self.event_game {
            let timeout = action == Action::Timeout;
            let input = if timeout || action == Action::Leave {
                None
            } else {
                Some((table.revision(), table.action_input(seat, action)?))
            };
            return self.event_step(db, seat, input, timeout, now);
        }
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
        self.delayed.take();
        if !self.practice
            && (game.finished() || (!same_turn && (seat == from || game.turn != from)))
        {
            crate::social::clear_turn(db, &self.players[from].uid, &self.id);
        }
        self.bot = None;
        self.modified = now;
        if game.finished() {
            self.timer.deadline = None;
            self.paused = false;
            self.conclude(db);
        } else if !same_turn && (seat == from || game.turn != from) {
            let to = game.turn;
            self.timer
                .advance(self.config.clock, from, to, now, timeout);
            self.notify_turn(db, to);
            if self.stalled_bots() {
                self.paused = true;
            }
        }
        Ok(())
    }

    /// A custom deck or a no-draw rule can leave bots with no legal plays.
    /// Stop at every second complete circuit; a manual resume then grants two
    /// more circuits without changing the cards, ranking, or score sheet.
    fn stalled_bots(&self) -> bool {
        let game = self.game.as_ref().unwrap();
        if game.field.is_some() || self.players[game.turn].level == 0 {
            return false;
        }
        let mut remaining = 0;
        for (seat, player) in self.players.iter().enumerate() {
            if game.rank.contains(&seat) || game.left.contains(&seat) {
                continue;
            }
            if player.level == 0 {
                return false;
            }
            remaining += 1;
        }
        // Count complete turns, not individual operations. Cards can cycle
        // between bots indefinitely via Give or a discard followed by a draw.
        // An ordinary draw or discard changes the stock and resets the count.
        let mut rows = game.log.iter().rev().peekable();
        let mut passes = 0_usize;
        while let Some(last) = rows.next() {
            if last.clear || !matches!(last.action, Action::Pass | Action::Timeout) {
                break;
            }
            let (mut drew, mut discarded) = (false, false);
            while let Some(extra) = rows.next_if(|m| {
                matches!(
                    m.action,
                    Action::Draw | Action::Give { .. } | Action::Discard { .. }
                )
            }) {
                drew |= matches!(extra.action, Action::Draw);
                discarded |= matches!(extra.action, Action::Discard { .. });
            }
            if drew != discarded
                || (discarded && (game.settings.is_classic() || game.settings.refill == "none"))
            {
                break;
            }
            passes += 1;
        }
        remaining >= 2 && passes > 0 && passes.is_multiple_of(remaining * 2)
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
    let mut moves = vec![];
    let mut clients = vec![];
    for (id, room) in current.play.rooms.iter_mut() {
        if let Some(g) = &room.event_game
            && room.game.is_none()
        {
            if !g.finished() && !room.paused && room.timer.expired(now) {
                moves.push((id.clone(), g.turn(), None));
            }
            continue;
        }
        let Some(game) = &room.game else {
            if !room.tournament {
                if room.players.iter().any(|p| current.online.contains(&p.uid)) {
                    if room.empty_since.is_some() {
                        room.empty_since = None;
                    }
                } else {
                    let grace = if room.config.clock.mode == Mode::Correspondence {
                        7 * 86_400_000
                    } else {
                        900_000
                    };
                    if now - *room.empty_since.get_or_insert(now) >= grace {
                        expired.push(id.clone());
                    }
                }
            }
            continue;
        };
        if game.finished() || room.paused {
            continue;
        }
        let level = room.players[game.turn].level;
        if room.timer.expired(now) {
            moves.push((id.clone(), game.turn, None));
        } else if level > 0 {
            if let Some(job) = &room.bot {
                if let Some(request) = job.poll(now) {
                    moves.push((id.clone(), game.turn, Some(request)));
                    room.bot = None;
                }
            } else {
                clients.push((id.clone(), room.players[game.turn].uid.clone(), level));
            }
        }
    }
    for (id, uid, level) in clients {
        if let Ok(snapshot) = super::read(current, &uid, "play.room", &serde_json::json!({"id":id}))
            && let Some(job) = bot::start(snapshot, level, now)
        {
            current.play.rooms.get_mut(&id).unwrap().bot = Some(job);
        }
    }
    if expired.is_empty() && moves.is_empty() {
        return None;
    }
    let mut staged = current.clone();
    let db = &mut staged;
    let mut changed = !expired.is_empty();
    for id in expired {
        db.play.rooms.remove(&id);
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
            if super::write_at(db, &uid, "play.action", data, now).is_ok() {
                changed = true;
            } else {
                // A speculative play can be rejected by a custom rule. The
                // fallback is subject to the very same revision and clock.
                data["action"] = serde_json::json!(Action::Pass);
                changed |= super::write_at(db, &uid, "play.action", data, now).is_ok();
            }
        } else {
            let mut room = db.play.rooms[&id].clone();
            if room.event_game.is_some() && room.game.is_none() {
                if room.event_step(db, seat, None, true, now).is_err()
                    || !room.done()
                        && room.config.clock.mode != Mode::Correspondence
                        && room.players.iter().enumerate().all(|(i, p)| {
                            !room.event_game.as_ref().unwrap().active(i)
                                || (room.timer.misses[i] >= 2 && !db.online.contains(&p.uid))
                        })
                {
                    room.paused = true;
                }
                changed = true;
                db.play.rooms.insert(id, room);
            } else if room.act(db, seat, Action::Timeout, now).is_ok() {
                changed = true;
                if !room.done() && room.abandoned(db) {
                    room.paused = true;
                }
                db.play.rooms.insert(id, room);
            }
        }
    }
    changed.then_some(staged)
}

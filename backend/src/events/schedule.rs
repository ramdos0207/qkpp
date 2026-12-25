use super::*;
use rand::seq::SliceRandom;
use std::collections::HashSet;

impl Event {
    pub(super) fn result(&mut self, key: &str, winner: &str, previous: &str) -> Result<(), String> {
        if self.mode == "league" && self.target > 1 && !previous.is_empty() {
            let old = self.table(key)?;
            if self
                .tables
                .iter()
                .any(|t| !t.complete() && t.players.iter().any(|p| old.players.contains(p)))
            {
                return Err(
                    "次の対戦が組まれたため訂正できません。組み合わせを確認してください。".into(),
                );
            }
        }
        let t = self
            .tables
            .iter_mut()
            .find(|t| t.id == key)
            .ok_or_else(missing)?;
        if self.ended
            || self.cancelled
            || t.forfeit
            || (self.mode != "league" && t.round != self.round)
            || t.players.len() != 2
            || !(t.players.iter().any(|p| p == winner) || !self.onsite && winner.is_empty())
        {
            return Err(
                "この卓の結果を更新できません。現在の回戦と選手を確認してください。".into(),
            );
        }
        if t.winner != previous {
            return Err("この卓の結果が変わりました。現在の勝者を確認してください。".into());
        }
        if !previous.is_empty() {
            t.games.pop();
            t.winner.clear();
        }
        t.games.push(Game {
            winner: winner.into(),
            room: t.room.clone(),
        });
        if !winner.is_empty()
            && t.games.iter().filter(|g| g.winner == winner).count() >= self.target
        {
            t.winner = winner.into();
        }
        Ok(())
    }

    pub(super) fn advance(&mut self, db: &mut Db) -> Result<(), String> {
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
            if !self.onsite {
                for board in 0..self.team_size {
                    let players = self
                        .players
                        .iter()
                        .map(|p| &self.players_at(p)[board])
                        .collect::<Vec<_>>();
                    self.setup().validate_draw(db, &players)?;
                }
            }
            self.players.shuffle(&mut rand::thread_rng());
            self.rounds = match self.mode.as_str() {
                "league" => (n - 1) | 1,
                "knockout" => n.next_power_of_two().ilog2() as usize,
                _ => self.rounds.min((n - 1) | 1),
            };
        }
        if self.mode != "league" {
            let pairs = self.pairs();
            self.round += 1;
            let mut number = 0;
            for sides in pairs {
                self.add_fixture(db, self.round, &sides, &mut number);
            }
        }
        self.progress(db);
        Ok(())
    }

    pub(super) fn progress(&mut self, db: &mut Db) {
        if self.mode == "league" {
            self.release_league(db);
            self.ended = self.done();
        } else if self.done() {
            self.ended = self.round >= self.rounds || self.pairs().iter().flatten().count() < 2;
        }
    }

    // Keep the circle draw stable even for a league loaded from an older server.
    // A round and either side uniquely identify a fixture. A club is busy until
    // all its boards (including every game in a series) have finished.
    fn release_league(&mut self, db: &mut Db) {
        let mut busy = HashSet::new();
        let mut assigned = HashSet::new();
        for t in &self.tables {
            let sides = if t.clubs.is_empty() {
                &t.players
            } else {
                &t.clubs
            };
            for side in sides {
                assigned.insert((t.round, side.clone()));
                if !t.complete() {
                    busy.insert(side.clone());
                }
            }
        }
        for round in 1..=self.rounds {
            let mut number = 0;
            for sides in self.league_pairs(round - 1) {
                if assigned.contains(&(round, sides[0].clone()))
                    || sides
                        .iter()
                        .any(|s| busy.contains(s) || self.withdrawn.contains(s))
                {
                    number += self.team_size;
                    continue;
                }
                self.round = self.round.max(round);
                let start = self.tables.len();
                self.add_fixture(db, round, &sides, &mut number);
                if self.tables[start..].iter().any(|t| !t.complete()) {
                    busy.extend(sides);
                }
            }
            if busy.len() + 1 >= self.players.len() {
                break;
            }
        }
    }

    fn add_fixture(&mut self, db: &mut Db, round: usize, sides: &[String], number: &mut usize) {
        for (board, role) in self.roles().iter().enumerate() {
            let players: Vec<_> = sides
                .iter()
                .map(|s| self.players_at(s)[board].clone())
                .collect();
            let bye = players.len() == 1;
            if !bye {
                *number += 1;
            }
            let forfeit = !bye && players.iter().any(|p| self.withdrawn.contains(p));
            let winner = if bye {
                players[0].clone()
            } else if forfeit {
                players
                    .iter()
                    .find(|p| !self.withdrawn.contains(p))
                    .cloned()
                    .unwrap_or_default()
            } else {
                String::new()
            };
            self.tables.push(Table {
                id: id(),
                table: if bye { 0 } else { *number },
                round,
                players,
                room: String::new(),
                winner,
                forfeit,
                clubs: if self.team_size > 1 {
                    sides.to_vec()
                } else {
                    vec![]
                },
                role: role.to_string(),
                games: vec![],
            });
            self.open_table(db, self.tables.len() - 1);
        }
    }

    pub(super) fn open_table(&mut self, db: &mut Db, index: usize) {
        let t = &self.tables[index];
        let game = if self.target > 1 || !t.games.is_empty() {
            format!(" 第{}局", t.games.len() + 1)
        } else {
            String::new()
        };
        let label = format!("第{}回戦 第{}卓 {}{}", t.round, t.table, t.role, game);
        let room = if self.onsite || t.complete() {
            String::new()
        } else {
            let setup = self.setup();
            let title = if setup.config.title.is_empty() {
                &self.name
            } else {
                &setup.config.title
            };
            setup.open(
                db,
                &self.owner,
                &t.players,
                &self.bots,
                &format!("{label} {title}"),
                (&self.id, t.games.len() + 1),
            )
        };
        let path = if room.is_empty() {
            format!("/events/{}", self.id)
        } else {
            format!("/room/{room}")
        };
        let message = if t.complete() {
            if t.winner.is_empty() {
                return;
            }
            format!("{}の第{}回戦は不戦勝です。", self.name, t.round)
        } else {
            format!("{}の{label}にお集まりください。", self.name)
        };
        for user in &t.players {
            if !self.withdrawn.contains(user) {
                notify(db, user, "event", &message, &path);
            }
        }
        self.tables[index].room = room;
    }
}

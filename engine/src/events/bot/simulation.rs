//! Build a hypothetical position from scratch. Shuffling a copy of the
//! actual table would retain hidden State, prior games, secret declarations,
//! and (in edited positions) even the exact multiset of hidden cards.
use super::*;

const REJECTED: i32 = -1_000_000;
const EXHAUSTED: i32 = -1_000_001;
const FOUL: i32 = -500_000;
type TrialResult<T> = std::result::Result<T, i32>;

fn remove_visible(pool: &mut Vec<String>, view: &Value) {
    let visible = items(&view["hands"])
        .iter()
        .flat_map(items)
        .map(|c| &c["card"])
        .chain(
            items(&view["field"])
                .iter()
                .flat_map(|f| items(&f["cards"])),
        )
        .chain(items(&view["discard"]))
        .chain(items(&view["deck"]));
    for name in visible.map(string).filter(|s| *s != "?") {
        if let Some(i) = pool
            .iter()
            .position(|s| s == name || name.len() == 1 && s.starts_with(name))
        {
            pool.swap_remove(i);
        }
    }
}

pub(super) struct Simulation {
    pub(super) root: Table,
    pub(super) pool: Vec<String>,
    pub(super) deck_counts: [i32; 15],
    hidden: Vec<usize>,
    pub(super) forms: forms::Options,
    pub(super) rng: StdRng,
    steps: usize,
    deadline: std::time::Instant,
}

impl Simulation {
    // Only FIFO makes the oldest discard the next card without a shuffle.
    pub(super) fn next_card(&self) -> Option<&str> {
        let pos = &self.root.pos;
        let id = pos.deck.first().or_else(|| {
            if self.root.preset()["params"]["refill"] == "fifo" {
                pos.discard.first()
            } else {
                None
            }
        })?;
        Some(&pos.cards[*id])
    }

    pub(super) fn new(table: &Table, v: &Value, steps: usize, rng: StdRng) -> Result<Self> {
        let seat = table.turn();
        let hands = items(&v["hands"]);
        let size = hands.iter().map(|h| items(h).len()).sum::<usize>()
            + items(&v["deck"]).len()
            + items(&v["discard"]).len()
            + items(&v["field"])
                .iter()
                .map(|f| items(&f["cards"]).len())
                .sum::<usize>();
        let mut p = Position {
            turn: seat,
            number: table.turn_number(),
            ..Default::default()
        };
        let own = items(&hands[seat])
            .iter()
            .filter_map(|c| c["id"].as_u64().map(|i| i as usize))
            .collect::<BTreeSet<_>>();
        let mut ids = (0..size).filter(|id| !own.contains(id));
        let mut catalog = vec![String::new(); size];
        let mut hidden = vec![];
        let mut add = |name: &Value, id: Option<usize>| {
            let i = id.unwrap_or_else(|| ids.next().unwrap());
            catalog[i] = string(name).to_owned();
            if name == "?" {
                hidden.push(i)
            }
            i
        };
        for (i, hand) in hands.iter().enumerate() {
            let player = &v["players"][i];
            let mut s = Seat {
                hand: items(hand)
                    .iter()
                    .map(|c| add(&c["card"], c["id"].as_u64().map(|n| n as usize)))
                    .collect(),
                place: player["place"].as_u64().unwrap_or_default() as usize,
                left: player["left"] == true,
                ..Default::default()
            };
            s.disqualified = !s.left && s.place == 0 && player["active"] == false;
            p.seats.push(s)
        }
        for row in items(&v["field"]) {
            let mut play = Play {
                owner: row["seat"].as_u64().map(|i| i as usize),
                ..Default::default()
            };
            for (j, c) in items(&row["cards"]).iter().enumerate() {
                let id = add(c, None);
                if let Some(n) = row["declarations"][j].as_i64() {
                    p.declarations.insert(id, n as i32);
                }
                play.cards.push(id)
            }
            p.field.push(play)
        }
        p.deck = items(&v["deck"]).iter().map(|c| add(c, None)).collect();
        p.discard = items(&v["discard"]).iter().map(|c| add(c, None)).collect();
        p.cards = catalog;
        // Only our own action IDs are projected. They are needed by perTurn.
        // Keep private notation out of the simulated opponents' views.
        for row in items(&v["log"]) {
            p.history.push(Record {
                input: Input {
                    id: string(&row["id"]).into(),
                    ..Default::default()
                },
                actor: row["seat"].as_u64().unwrap_or_default() as usize,
                turn: row["turn"].as_u64().unwrap_or_default() as usize,
                join_next: row["joinNext"] == true,
                ..Default::default()
            })
        }
        let mut pool = table.undealt(hands.len(), 0)?.cards;
        let mut deck_counts = [0; 15];
        for card in &pool {
            deck_counts[crate::cards::standard_rank(card) as usize] += 1;
        }
        remove_visible(&mut pool, v);
        // Edited positions need not be subsets of a single physical deck.
        if hidden.len() > pool.len() {
            let deck = table.undealt(hands.len(), 0)?.cards;
            while pool.len() < hidden.len() {
                pool.extend_from_slice(&deck)
            }
        }
        restore_public_state(&mut p, v, table.preset());
        let root = Table {
            strategy: None,
            bundle: table.bundle.clone(),
            names: table.names.clone(),
            pos: p,
            module: table.module.clone(),
            games: vec![],
            series: None,
            replay: Default::default(),
        };
        Ok(Self {
            root,
            pool,
            deck_counts,
            hidden,
            forms: forms::Options::default(),
            rng,
            steps,
            deadline: std::time::Instant::now() + std::time::Duration::from_millis(900),
        })
    }

    pub(super) fn use_deadline(&mut self, deadline: std::time::Instant) {
        // The scheduler now yields after each sample, including failed trials.
        self.deadline = deadline;
        self.steps = usize::MAX;
    }

    fn deal(&mut self) -> Table {
        let mut t = self.root.sandbox();
        self.pool.shuffle(&mut self.rng);
        for (&id, name) in self.hidden.iter().zip(&self.pool) {
            t.pos.cards[id].clone_from(name)
        }
        t.pos.seed = self.rng.gen();
        t
    }

    fn step(&mut self, t: &mut Table, input: Input, viewer: Option<usize>) -> TrialResult<()> {
        if self.steps == 0 {
            return Err(EXHAUSTED);
        }
        if std::time::Instant::now() >= self.deadline {
            self.steps = 0;
            return Err(EXHAUSTED);
        }
        self.steps -= 1;
        t.apply(t.turn(), t.revision(), input, 0, Recording::Trial(viewer))
            .map_err(|_| REJECTED)
    }

    fn start_sample(&mut self, input: &Input, viewer: Option<usize>) -> TrialResult<Table> {
        if self.steps == 0 {
            return Err(EXHAUSTED);
        }
        let mut t = self.deal();
        self.step(&mut t, input.clone(), viewer)?;
        Ok(t)
    }

    fn advance(&mut self, t: &mut Table, depth: usize, viewer: Option<usize>) {
        for _ in 0..depth {
            if t.finished() || self.steps == 0 {
                break;
            }
            let Ok(v) = t.view(Some(t.turn()), Input::default()) else {
                break;
            };
            let mut moves = forms::choices(t, &v, self.forms, 0, &mut self.rng);
            moves.shuffle(&mut self.rng);
            moves.sort_by_key(|c| c.input.id == "pass");
            if !moves
                .into_iter()
                .take(3)
                .any(|c| self.step(t, c.input, viewer).is_ok())
            {
                break;
            }
        }
    }

    // Never switch the evaluator's perspective to a simulated opponent.
    pub(super) fn project(
        &mut self,
        input: &Input,
        depth: usize,
        before: &Value,
    ) -> TrialResult<Value> {
        let viewer = Some(self.root.turn());
        let mut t = self.start_sample(input, viewer)?;
        self.advance(&mut t, depth, viewer);
        let mut after = t.view(viewer, Input::default()).map_err(|_| REJECTED)?;
        for (i, row) in items(&before["log"]).iter().enumerate() {
            after["log"][i]["text"].clone_from(&row["text"]);
        }
        Ok(after)
    }

    pub(super) fn sample(&mut self, input: &Input, depth: usize) -> i32 {
        let mut t = match self.start_sample(input, None) {
            Ok(t) => t,
            Err(code) => return code,
        };
        if t.pos.history.last().is_some_and(|r| r.tag == "foul") {
            return FOUL;
        }
        let seat = self.root.turn();
        let lead = t.turn() == seat;
        self.advance(&mut t, depth, None);
        let p = &t.pos.seats[seat];
        if p.disqualified {
            return REJECTED;
        }
        if p.place > 0 {
            // Compare only with the players still competing before this trial.
            let beaten = self
                .root
                .pos
                .seats
                .iter()
                .zip(&t.pos.seats)
                .any(|(before, after)| before.active() && after.place > 0 && after.place < p.place);
            return if beaten { -10000 } else { 10000 };
        }
        let mut score = 0;
        for (i, next) in t.pos.seats.iter().enumerate() {
            let before = &self.root.pos.seats[i];
            if !before.active() {
                continue;
            }
            let gain = before.hand.len() as i32 - next.hand.len() as i32;
            score += if i == seat {
                100 * gain
            } else if next.place > 0 {
                -1500
            } else {
                -45 * gain
            };
        }
        score + if lead { 70 } else { 0 }
    }
}

fn restore_public_state(p: &mut Position, v: &Value, preset: &Value) {
    for d in items(&v["displays"]) {
        let Some(spec) = items(&preset["displays"])
            .iter()
            .find(|s| s["id"] == d["id"])
        else {
            continue;
        };
        let src = &spec["value"];
        let state = match string(&src["state"]) {
            "gameState" => &mut p.game_state,
            "turnState" => &mut p.turn_state,
            "fieldState" => &mut p.field_state,
            "playerState" => &mut p.seats[d["seat"].as_u64().unwrap() as usize].state,
            _ => continue,
        };
        state.insert(string(&src["key"]).into(), string(&d["value"]).into());
    }
    let mode = preset["simulation"]
        .as_str()
        .unwrap_or_else(|| string(&preset["bot"]["simulation"]));
    if matches!(mode, "numbers" | "classic") {
        standard::restore_public_state(
            p,
            v,
            mode == "classic",
            preset["params"]["openHands"] == true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_second_place_after_the_first_player_is_out_scores_as_a_win() {
        let g = Game::position(
            crate::Settings::preset("classic"),
            vec![vec!["3d".into()], vec!["6h".into()], vec!["7s".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        let mut table = Table::practice(&g, vec!["A".into(), "B".into(), "C".into()]).unwrap();
        let single = |card: &str| Action::Play {
            cards: vec![card.into()],
            jokers: vec![],
            factors: vec![],
        };
        table.play_action(0, single("3d")).unwrap();
        let view = table.view(Some(1), Input::default()).unwrap();
        let mut sim = Simulation::new(&table, &view, 2, StdRng::seed_from_u64(57)).unwrap();
        let finish = table.action_input(1, single("6h")).unwrap();
        assert_eq!(sim.sample(&finish, 0), 10000);
        assert_eq!(
            sim.sample(&table.action_input(1, Action::Pass).unwrap(), 0),
            0
        );
    }

    #[test]
    fn resampling_randomizes_returned_cards_and_penalty_draws() {
        let g = Game::position(
            crate::Settings::default(),
            vec![
                vec!["Ks".into(), "4h".into(), "6s".into()],
                vec!["8d".into()],
            ],
            vec!["As".into(), "7s".into(), "Qd".into()],
            None,
            0,
            false,
        )
        .unwrap();
        let mut table = Table::practice(&g, vec!["A".into(), "B".into()]).unwrap();
        table
            .play_action(
                0,
                Action::Play {
                    cards: vec!["4h".into(), "6s".into()],
                    jokers: vec![],
                    factors: vec![],
                },
            )
            .unwrap();
        let view = table.view(Some(1), Input::default()).unwrap();
        let mut sim = Simulation::new(&table, &view, 5, StdRng::seed_from_u64(57)).unwrap();
        let mut returned = BTreeSet::new();
        let mut draws = BTreeSet::new();
        for _ in 0..24 {
            let t = sim.deal();
            let hand = &t.pos.seats[0].hand;
            let cards = &t.pos.cards;
            returned.insert((cards[hand[1]].clone(), cards[hand[2]].clone()));
            assert_eq!(cards.iter().collect::<BTreeSet<_>>().len(), cards.len());
            draws.insert(cards[hand[3]].clone());
            let projected = t.view(Some(1), Input::default()).unwrap();
            assert_eq!(projected["hands"], view["hands"]);
        }
        assert!(returned.len() > 1);
        assert!(draws.len() > 1);
    }
}

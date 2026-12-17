//! Build a hypothetical position from scratch. Shuffling a copy of the
//! actual table would retain hidden State, prior games, secret declarations,
//! and (in edited positions) even the exact multiset of hidden cards.
use super::*;
use crate::cards;

const REJECTED: i32 = -1_000_000;
const FOUL: i32 = -500_000;

pub(super) fn unseen(table: &Table, view: &Value) -> Result<Vec<String>> {
    let mut pool = table.undealt(table.names.len(), 0)?.cards;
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
    Ok(pool)
}

pub(super) struct Simulation {
    root: Table,
    pool: Vec<String>,
    hidden: Vec<usize>,
    settings: Option<Settings>,
    rng: StdRng,
    steps: usize,
    #[cfg(not(target_arch = "wasm32"))]
    start: std::time::Instant,
}

impl Simulation {
    pub(super) fn new(
        table: &Table,
        v: &Value,
        settings: Option<&Settings>,
        level: u8,
        rng: StdRng,
    ) -> Result<Self> {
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
            if i != seat && settings.is_some_and(|s| !s.is_classic() && !s.open_hands) {
                let marks: String = items(hand)
                    .iter()
                    .map(|c| if c["card"] == "?" { '0' } else { '1' })
                    .collect();
                if marks.contains('1') {
                    s.state.insert("revealed".into(), marks);
                }
            }
            if s.left {
                s.state.insert("leftPlace".into(), hands.len().to_string());
            }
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
        // Keep public record numbers and actors. A seat's notation can
        // include private draws, so do not give those lines to other seats.
        for row in items(&v["log"]) {
            p.history.push(Record {
                actor: row["seat"].as_u64().unwrap_or_default() as usize,
                turn: row["turn"].as_u64().unwrap_or_default() as usize,
                join_next: row["joinNext"] == true,
                ..Default::default()
            })
        }
        let mut pool = unseen(table, v)?;
        // Edited positions need not be subsets of a single physical deck.
        if hidden.len() > pool.len() {
            let deck = table.undealt(hands.len(), 0)?.cards;
            while pool.len() < hidden.len() {
                pool.extend_from_slice(&deck)
            }
        }
        restore_public_state(&mut p, v, table.preset(), settings);
        let root = Table {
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
            hidden,
            settings: settings.cloned(),
            rng,
            steps: if settings.is_none() {
                4 + level as usize * 2
            } else {
                18 + level as usize * 9
            },
            #[cfg(not(target_arch = "wasm32"))]
            start: std::time::Instant::now(),
        })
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

    fn step(&mut self, t: &mut Table, input: Input) -> bool {
        if self.steps == 0 {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.start.elapsed().as_millis() >= 900 {
            self.steps = 0;
            return false;
        }
        self.steps -= 1;
        t.apply(t.turn(), t.revision(), input, 0, Some(&mut vec![]))
            .is_ok()
    }

    pub(super) fn sample(&mut self, input: &Input, depth: usize) -> i32 {
        if self.steps == 0 {
            return REJECTED;
        }
        let mut t = self.deal();
        let seat = t.turn();
        if !self.step(&mut t, input.clone()) {
            return REJECTED;
        }
        if t.pos.history.last().is_some_and(|r| r.tag == "foul") {
            return FOUL;
        }
        let lead = t.turn() == seat;
        for _ in 0..depth {
            if t.finished() || self.steps == 0 {
                break;
            }
            let Ok(v) = t.view(Some(t.turn()), Input::default()) else {
                break;
            };
            let mut moves = forms::choices(&t, &v, self.settings.as_ref(), 0, &mut self.rng);
            moves.shuffle(&mut self.rng);
            moves.sort_by_key(|c| c.input.id == "pass");
            if !moves
                .into_iter()
                .take(3)
                .any(|c| self.step(&mut t, c.input))
            {
                break;
            }
        }
        let p = &t.pos.seats[seat];
        if p.place > 0 {
            return if p.place == 1 { 10000 } else { -10000 };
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

fn restore_public_state(p: &mut Position, v: &Value, preset: &Value, settings: Option<&Settings>) {
    let shown = |id: &str| items(&v["displays"]).iter().any(|d| d["id"] == id);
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
    if shown("drawn") {
        p.turn_state.insert("drawn".into(), "1".into());
    }
    let revolution = shown("revolution");
    if revolution {
        p.game_state.insert("revolution".into(), "1".into());
    }
    let classic = settings.is_some_and(Settings::is_classic);
    let Some(top) = p.field.last_mut() else {
        return;
    };
    if classic {
        let values = top
            .cards
            .iter()
            .map(|&i| cards::rank(&p.cards[i]))
            .filter(|&r| r < 14)
            .map(|r| ((r + 10) % 13) as usize);
        let mut low = values.clone().min().unwrap_or(13);
        let high = values.max().unwrap_or(0);
        if low < high {
            top.state.insert("stair".into(), "1".into());
            low = if revolution {
                (high + 1).saturating_sub(top.cards.len())
            } else {
                low.min(13usize.saturating_sub(top.cards.len()))
            };
        }
        top.state.insert("strength".into(), low.to_string());
    }
    if settings.is_some() {
        for row in items(&v["log"]).iter().rev() {
            let line = string(&row["text"]);
            if line.starts_with("D(") {
                continue;
            }
            if line != "%" && !line.contains(",P(") {
                break;
            }
            let state = if classic {
                &mut p.field_state
            } else {
                &mut top.state
            };
            state.insert(format!("pass:{}", row["seat"]), "1".into());
        }
    }
    if shown("question") || shown("result") {
        p.field_state.insert(
            "phase".into(),
            if shown("question") { "check" } else { "open" }.into(),
        );
        if let Some(owner) = top.owner {
            top.state.insert("seat".into(), owner.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_preserves_the_exact_exposed_hand_and_randomizes_penalty_draws() {
        let settings = Settings::default();
        let g = Game::position(
            settings.clone(),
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
        let mut sim =
            Simulation::new(&table, &view, Some(&settings), 5, StdRng::seed_from_u64(57)).unwrap();
        let mut draws = BTreeSet::new();
        for _ in 0..24 {
            let t = sim.deal();
            let hand = &t.pos.seats[0].hand;
            let cards = &t.pos.cards;
            assert_eq!(cards[hand[1]], "4h");
            assert_eq!(cards[hand[2]], "6s");
            assert_eq!(cards.iter().collect::<BTreeSet<_>>().len(), cards.len());
            draws.insert(cards[hand[3]].clone());
            let projected = t.view(Some(1), Input::default()).unwrap();
            assert_eq!(projected["hands"], view["hands"]);
        }
        assert!(draws.len() > 1);
    }
}

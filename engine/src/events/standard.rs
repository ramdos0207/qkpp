//! Adapter for the existing hand composer, score sheets and analysis tools.
//! Only server-selected presets have a numeric / classic projection. The
//! event table is the authority for ownership, legality, effects and results.
use super::*;
use crate::{cards, Action, Factor, Field, Game, MoveRecord, Settings};
use std::sync::OnceLock;

impl Bundle {
    pub fn builtin(id: &str) -> Result<Self> {
        static CATALOG: OnceLock<BTreeMap<String, Bundle>> = OnceLock::new();
        CATALOG
            .get_or_init(|| {
                serde_json::from_str(include_str!("../../../rules/events.json"))
                    .expect("generated event catalog")
            })
            .get(id)
            .cloned()
            .ok_or("プリセットがありません。".into())
    }

    /// Convert the room's standard options to data for the packaged modules.
    /// Never use a display name or client-supplied Wasm as official code.
    pub fn configured(s: &Settings) -> Result<Self> {
        let mut b = Self::builtin(&s.preset)?;
        if !s.official() {
            let p = &mut b.preset;
            let deck = s.make_deck()?;
            let mut counts = BTreeMap::new();
            for rank in "A23456789TJQK".chars() {
                for suit in "shdc".chars() {
                    let name = format!("{rank}{suit}");
                    let count = deck.iter().filter(|c| **c == name).count();
                    if count != 1 {
                        counts.insert(name, count);
                    }
                }
            }
            p["deck"]["cards"] = json!(counts);
            p["deck"]["jokers"] = json!(deck.iter().filter(|c| *c == "X").count());
            if s.decks > 0 {
                p["deck"]["copies"] = json!(s.decks);
            } else {
                p["deck"]["copies"]["minCardsPerPlayer"] =
                    json!(if s.is_classic() { 1 } else { s.hand_size });
            }
            if p["params"].is_null() {
                p["params"] = json!({})
            }
            let params = &mut p["params"];
            params["openHands"] = json!(s.open_hands);
            params["handSize"] = json!(s.hand_size);
            params["penalty"] = json!(s.penalty);
            params["base"] = json!(s.base);
            params["refill"] = json!(s.refill);
            params["kind"] = json!(s.allow.join(","));
            if !s.is_classic() {
                p["events"]["onPlay"].as_array_mut().unwrap().retain(|id| {
                    (id != "cut" || s.cut57)
                        && (id != "revolution" || s.revolution1729)
                        && (id != "factors" || s.factors)
                });
                if !s.factors {
                    p["actions"][0]["inputs"]
                        .as_array_mut()
                        .unwrap()
                        .truncate(1);
                }
            }
        }
        Ok(b)
    }
}

impl Table {
    pub fn preset(&self) -> &Value {
        &self.bundle.preset
    }

    pub fn action_input(&self, seat: usize, action: Action) -> Result<Input> {
        let p = &self.pos;
        let mut hand = p.seats.get(seat).ok_or("席がありません。")?.hand.clone();
        let mut input = Input::default();
        match action {
            Action::Draw => input.id = "draw".into(),
            Action::Pass => input.id = "pass".into(),
            Action::Play {
                cards,
                factors,
                jokers,
            } => {
                input.id = "play".into();
                let mut xs = jokers.into_iter();
                let mut group = |name: String, values: Vec<String>| -> Result<()> {
                    let mut ids = vec![];
                    for card in values {
                        let index = hand
                            .iter()
                            .position(|&i| p.cards[i] == card)
                            .ok_or("手札にない札があります。")?;
                        let id = hand.remove(index);
                        if card == "X" {
                            if let Some(x) = xs.next() {
                                input.declarations.insert(id, x.into());
                            }
                        }
                        ids.push(id)
                    }
                    input.cards.insert(name, ids);
                    Ok(())
                };
                group("cards".into(), cards)?;
                if !factors.is_empty() {
                    input.rows.insert("factors".into(), factors.len());
                }
                for (i, f) in factors.into_iter().enumerate() {
                    group(format!("factors.{i}.base"), f.cards)?;
                    group(format!("factors.{i}.exponent"), f.exponent)?;
                }
                if xs.next().is_some() {
                    return Err("宣言が多すぎます。".into());
                }
            }
            _ => return Err("操作を確認してください。".into()),
        }
        Ok(input)
    }

    pub fn opening(&self, settings: Settings) -> Result<Game> {
        let p = &self.pos;
        let names = |ids: &[usize]| ids.iter().map(|&i| p.cards[i].clone()).collect();
        let mut g = Game::position(
            settings,
            p.seats.iter().map(|s| names(&s.hand)).collect(),
            names(&p.deck),
            None,
            p.turn,
            false,
        )?;
        let mut previous = vec![];
        if let Some(prev) = self.games.last() {
            previous = (0..prev.seats.len()).collect();
            previous.sort_by_key(|&i| prev.seats[i].place);
        }
        g.set_seed(p.seed, previous);
        Ok(g)
    }

    /// Append the committed event without executing any old play rules.
    pub fn project_move(&self, g: &mut Game) -> Result<()> {
        let p = &self.pos;
        let r = p.history.last().ok_or("操作履歴がありません。")?;
        g.seed = p.seed;
        let seat = r.actor;
        let names = |ids: &[usize]| ids.iter().map(|&i| p.cards[i].clone()).collect::<Vec<_>>();
        let group = |key: &str| {
            r.input
                .cards
                .get(key)
                .map_or_else(Vec::new, |ids| names(ids))
        };
        let stair = g.settings.is_classic() && r.tag.ends_with('s');
        let mut value = String::new();

        let penalty = r.tag == "foul";
        let action = match r.input.id.as_str() {
            "draw" => Action::Draw,
            "pass" => Action::Pass,
            "$timeout" => Action::Timeout,
            "$leave" => {
                g.left.push(seat);
                Action::Leave
            }
            "play" => {
                let cards = group("cards");
                let jokers: Vec<_> = r
                    .all
                    .iter()
                    .filter_map(|id| r.input.declarations.get(id).map(|&n| n as u8))
                    .collect();
                let n = r.input.rows.get("factors").copied().unwrap_or_default();
                let factors = (0..n)
                    .map(|i| Factor {
                        cards: group(&format!("factors.{i}.base")),
                        exponent: group(&format!("factors.{i}.exponent")),
                    })
                    .collect();
                value = if cards == ["X"] && n == 0 {
                    "X".into()
                } else if g.settings.is_classic() {
                    r.tag.trim_end_matches('s').to_string()
                } else {
                    cards::number(&cards, &mut jokers.as_slice(), g.settings.base)?.to_string()
                };
                if !penalty {
                    g.single_jokers = if value == "X" { g.single_jokers + 1 } else { 0 };
                    g.field = Some(Field {
                        seat,
                        cards: cards.clone(),
                        jokers: jokers
                            .iter()
                            .take(cards.iter().filter(|c| *c == "X").count())
                            .copied()
                            .collect(),
                        value: value.clone(),
                        stair,
                    });
                }
                Action::Play {
                    cards,
                    jokers,
                    factors,
                }
            }
            _ => return Err("未対応の入力です。".into()),
        };
        let clear = g.field.is_some() && p.field.is_empty();
        if clear {
            g.field = None;
        }
        let revolution = p.game_state.contains_key("revolution");
        g.revolution = revolution;
        g.drew = p.turn_state.contains_key("drawn") && !self.finished();
        g.turn = p.turn;
        g.deck = names(&p.deck).into();
        g.discard = names(&p.discard).into();
        g.hands = p.seats.iter().map(|s| names(&s.hand)).collect();
        g.pile = p
            .field
            .iter()
            .take(p.field.len().saturating_sub(1))
            .flat_map(|row| names(&row.cards))
            .collect();
        g.passed = (0..p.seats.len())
            .filter(|i| {
                let key = format!("pass:{i}");
                p.field_state.contains_key(&key)
                    || p.field
                        .last()
                        .is_some_and(|row| row.state.contains_key(&key))
            })
            .collect();
        g.rank = (0..p.seats.len())
            .filter(|&i| p.seats[i].place > 0)
            .collect();
        g.rank.sort_by_key(|&i| p.seats[i].place);
        let drawn: Vec<_> = r
            .moves
            .iter()
            .filter(|m| m.2 == seat as i32)
            .map(|m| p.cards[m.0].clone())
            .collect();
        let out = matches!(action, Action::Play { .. }) && g.hands[seat].is_empty();
        let mut row = MoveRecord {
            seat,
            give_to: None,
            lead_to: None,
            draw_to: None,
            draw_requested: None,
            draw_count: None,
            action,
            value,
            penalty,
            drawn,
            clear,
            revolution,
            out,
            text: String::new(),
        };
        row.text = row.notation();
        g.log.push(row);

        Ok(())
    }

    /// Self-reported numeric entries only. Never interpret arbitrary hidden
    /// cards (for example a bluff) as a number played by another seat.
    pub fn declarations(&self) -> impl Iterator<Item = (usize, usize, String, String)> + '_ {
        self.pos.history.iter().enumerate().filter_map(|(i, row)| {
            if !self.finished()
                || row.input.id != "play"
                || row.tag == "foul"
                || self.preset()["book"]["type"] != "decimal"
            {
                return None;
            }
            let cards: Vec<_> = row
                .input
                .cards
                .get("cards")?
                .iter()
                .map(|&id| self.pos.cards[id].clone())
                .collect();
            let xs: Vec<_> = row.input.cards["cards"]
                .iter()
                .filter_map(|id| u8::try_from(*row.input.declarations.get(id)?).ok())
                .collect();
            let n = cards::number(&cards, &mut xs.as_slice(), 10)
                .ok()?
                .to_string();
            (n.len() <= 64 && n != "1").then(|| (row.actor, i + 1, n, cards::chars(&cards)))
        })
    }

    pub fn left(&self) -> Vec<usize> {
        self.pos
            .history
            .iter()
            .filter(|r| r.input.id == "$leave")
            .map(|r| r.actor)
            .collect()
    }
    pub fn play_count(&self) -> usize {
        self.pos
            .history
            .iter()
            .filter(|r| r.input.id == "play")
            .count()
    }
}

// Training positions and branches have card names, not the original IDs.
// Allocate one ID per physical card and restore the official rules' State.
impl Table {
    fn standard(settings: &Settings, n: usize) -> Result<Self> {
        use std::cell::RefCell;
        thread_local! {static CACHE:RefCell<Option<(Settings,Bundle,Module)>>=const{RefCell::new(None)};}
        let (bundle, module) = CACHE.with(|cell| -> Result<_> {
            let mut cache = cell.borrow_mut();
            if cache.as_ref().is_none_or(|(s, _, _)| s != settings) {
                let b = Bundle::configured(settings)?;
                let m = compile(&b)?;
                *cache = Some((settings.clone(), b, m));
            }
            let (_, b, m) = cache.as_ref().unwrap();
            Ok((b.clone(), Some(m.clone())))
        })?;
        Ok(Self {
            bundle,
            module,
            names: (1..=n).map(|i| format!("席{i}")).collect(),
            pos: Position::default(),
            games: vec![],
            replay: Default::default(),
            series: None,
        })
    }
    pub(crate) fn deal(
        s: &Settings,
        n: usize,
        seed: u64,
        first: Option<usize>,
        previous: &[usize],
    ) -> Result<Self> {
        if n > MAX_PLAYERS {
            return Err("参加人数が多すぎます。".into());
        }
        let mut t = Self::standard(s, n)?;
        if !previous.is_empty() {
            let mut prev = Position {
                seats: vec![Seat::default(); n],
                ..Default::default()
            };
            for (i, &seat) in previous.iter().enumerate() {
                prev.seats[seat].place = i + 1;
            }
            t.games.push(prev);
        }
        t.start(seed, first)?;
        Ok(t)
    }
    pub(crate) fn simulate(
        &mut self,
        seat: usize,
        action: Action,
        trace: &mut Vec<String>,
    ) -> Result<()> {
        let input = self.action_input(seat, action)?;
        self.apply(seat, 0, input, 0, Some(trace))
    }
    pub(crate) fn from_board(g: &Game) -> Result<Self> {
        let n = g.hands.len();
        let mut t = Self::standard(&g.settings, n)?;
        let mut p = Position {
            turn: g.turn,
            number: g.log.len() + 1,
            seed: g.seed,
            ..Default::default()
        };
        let mut add = |cards: &[String]| {
            let start = p.cards.len();
            p.cards.extend_from_slice(cards);
            (start..p.cards.len()).collect::<Vec<_>>()
        };
        for (i, h) in g.hands.iter().enumerate() {
            let mut seat = Seat {
                hand: add(h),
                place: g.rank.iter().position(|&v| v == i).map_or(0, |j| j + 1),
                ..Default::default()
            };
            if let Some(j) = g.left.iter().position(|&v| v == i) {
                seat.left = true;
                seat.state.insert("leftPlace".into(), (n - j).to_string());
            }
            p.seats.push(seat);
        }
        p.deck = add(&g.deck.iter().cloned().collect::<Vec<_>>());
        p.discard = add(&g.discard.iter().cloned().collect::<Vec<_>>());
        if !g.pile.is_empty() {
            p.field.push(Play {
                cards: add(&g.pile),
                ..Default::default()
            });
        }
        if let Some(f) = &g.field {
            let mut row = Play {
                cards: add(&f.cards),
                owner: Some(f.seat),
                ..Default::default()
            };
            let classic = g.settings.is_classic();
            if classic {
                row.state.insert(
                    "strength".into(),
                    if f.value == "X" {
                        "13".into()
                    } else {
                        f.value.clone()
                    },
                );
                if f.stair {
                    row.state.insert("stair".into(), "1".into());
                }
            } else {
                p.field_state.insert("number".into(), f.value.clone());
            }
            let passes = if classic {
                &mut p.field_state
            } else {
                &mut row.state
            };
            for i in &g.passed {
                passes.insert(format!("pass:{i}"), "1".into());
            }
            p.field.push(row);
        }
        if g.drew {
            p.turn_state.insert("drawn".into(), "1".into());
        }
        if g.revolution {
            p.game_state.insert("revolution".into(), "1".into());
        }
        t.pos = p;
        Ok(t)
    }
}

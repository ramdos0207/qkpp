//! Adapter for the existing hand composer, score sheets and analysis tools.
//! Only server-selected presets have a numeric / classic projection. The
//! event table is the authority for ownership, legality, effects and results.
use super::*;
use crate::{cards, Action, Factor, Field, Game, MoveRecord, Settings};
use std::sync::OnceLock;

impl Bundle {
    pub(super) fn catalog() -> &'static BTreeMap<String, Bundle> {
        static CATALOG: OnceLock<BTreeMap<String, Bundle>> = OnceLock::new();
        CATALOG.get_or_init(|| {
            serde_json::from_str(include_str!("../../../rules/events.json"))
                .expect("generated event catalog")
        })
    }

    pub fn builtin(id: &str) -> Result<Self> {
        Self::catalog()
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
            if !s.is_classic() && !(s.cut57 && s.revolution1729 && s.factors) {
                // The compiler numbers exports before the quick settings are applied.
                // Keep the filtered names for traces and bots, and the original slots for calls.
                let hooks = p["events"]["onPlay"].as_array_mut().unwrap();
                (b.on_play_slots, *hooks) = std::mem::take(hooks)
                    .into_iter()
                    .enumerate()
                    .filter(|(_, id)| {
                        (id != "cut" || s.cut57)
                            && (id != "revolution" || s.revolution1729)
                            && (id != "factors" || s.factors)
                    })
                    .unzip();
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
    /// For a new branch or rematch of a server-selected preset, keep the
    /// recorded rules and position but run the current packaged strategy.
    pub fn use_builtin_bot(&mut self, id: &str) -> Result<()> {
        bot::strategy(id).ok_or("公式botがありません。")?;
        self.bundle.bot_wasm = None;
        self.strategy = Some(id.to_owned());
        Ok(())
    }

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
                    f.check_levels()?;
                    group(format!("factors.{i}.base"), f.cards)?;
                    group(format!("factors.{i}.exponent"), f.exponent)?;
                    for (j, level) in f.tower.into_iter().enumerate() {
                        group(format!("factors.{i}.exponent{}", j + 2), level)?;
                    }
                }
                if xs.next().is_some() {
                    return Err("宣言が多すぎます。".into());
                }
            }
            _ => return Err("操作を確認してください。".into()),
        }
        Ok(input)
    }

    pub(crate) fn opening(&self, settings: Settings) -> Result<Game> {
        let p = &self.pos;
        let names = |ids: &[usize]| ids.iter().map(|&i| p.cards[i].clone()).collect();
        // A practice position may begin with cards on the field. Its value is
        // recomputed from the cards and declared jokers, never from State.
        let field = p.field.last().and_then(|row| {
            Some(Field {
                seat: row.owner?,
                cards: names(&row.cards),
                jokers: row
                    .cards
                    .iter()
                    .filter_map(|i| p.declarations.get(i).map(|&v| v as u8))
                    .collect(),
                value: String::new(),
                stair: false,
            })
        });
        let mut g = Game::position(
            settings,
            p.seats.iter().map(|s| names(&s.hand)).collect(),
            names(&p.deck),
            field,
            p.turn,
            p.game_state.contains_key("revolution"),
        )?;
        let mut previous = vec![];
        if let Some(prev) = self.games.last() {
            previous = (0..prev.seats.len()).collect();
            previous.sort_by_key(|&i| prev.seats[i].place);
        }
        g.set_seed(p.seed, previous);
        Ok(g)
    }

    /// The committed position before operation `index`. The last index is the
    /// current position. Frames omit the card catalogue and the history.
    fn frame_at(&self, index: usize) -> Result<Position> {
        let n = self.revision();
        if index == n {
            return Ok(self.pos.clone());
        }
        let frame = index
            .checked_sub(n - self.replay.len())
            .and_then(|i| self.replay.get(i))
            .ok_or("古い局面が保存範囲外のため、この卓は検討できません。")?;
        let mut p: Position = serde_json::from_str(frame).map_err(|_| "局面を復元できません。")?;
        p.cards.clone_from(&self.pos.cards);
        p.history = self.pos.history[..index].to_vec();
        Ok(p)
    }
    fn prior_games(&self) -> Vec<Position> {
        let n = self.games.len() - usize::from(self.finished());
        self.games[..n].to_vec()
    }

    /// Rebuild the numeric score sheet of a server-configured preset from the
    /// committed positions. No rule callback runs again, so a later update of
    /// the packaged rules cannot rewrite a finished game.
    pub fn record(&self, settings: Settings) -> Result<Game> {
        let n = self.revision();
        let mut t = Self {
            strategy: None,
            bundle: Bundle {
                preset: Value::Null,
                wasm: String::new(),
                bot_wasm: None,
                on_play_slots: vec![],
            },
            names: self.names.clone(),
            pos: self.frame_at(0)?,
            games: self.prior_games(),
            replay: Default::default(),
            series: None,
            module: None,
        };
        let mut g = t.opening(settings)?;
        // Review and variations replay actions after projection. Keep their
        // original callbacks when the packaged rules have since changed.
        if Bundle::catalog()
            .get(&g.settings.preset)
            .is_some_and(|b| b.wasm != self.bundle.wasm)
        {
            g.archived_rules = Some(ArchivedRules::new((
                self.bundle.clone(),
                self.module.clone(),
            )));
        }
        for i in 1..=n {
            t.pos = self.frame_at(i)?;
            t.project_move(&mut g)?;
        }
        Ok(g)
    }

    /// Continue a finished game from the committed position before
    /// operation `index`. The prefix stays in the history, so the practice
    /// table can still be reviewed from the original deal.
    pub fn branch(&self, index: usize) -> Result<Self> {
        if !self.finished() || index >= self.revision() {
            return Err("終局した対局から、決着する前の手順を選んでください。".into());
        }
        let mut t = self.clone();
        t.pos = self.frame_at(index)?;
        t.replay
            .truncate(index - (self.revision() - self.replay.len()));
        t.games = self.prior_games();
        t.series = None;
        t.restore()?;
        if t.finished() {
            return Err("この局面では決着しています。前の手順を選んでください。".into());
        }
        Ok(t)
    }

    /// A practice table from an edited position of a standard preset.
    pub fn practice(g: &Game, names: Vec<String>) -> Result<Self> {
        let mut t = Self::from_board(g)?;
        t.set_names(names)?;
        Ok(t)
    }

    /// Apply a score-sheet operation as the authoritative input. Used for
    /// replay branches, where each line was checked against the same rules.
    pub fn play_action(&mut self, seat: usize, action: Action) -> Result<()> {
        match action {
            Action::Leave => self.leave(seat),
            Action::Timeout => self.timeup(0),
            action => {
                let input = self.action_input(seat, action)?;
                self.apply(seat, self.revision(), input, 0, Recording::Commit)
            }
        }
    }

    // The same physical order is used in a bot proposal and a score sheet.
    pub(super) fn numeric_play(&self, input: &Input) -> Result<Action> {
        let mut jokers = vec![];
        let mut group = |key: &str| -> Result<Vec<String>> {
            input
                .cards
                .get(key)
                .into_iter()
                .flatten()
                .map(|id| {
                    if let Some(value) = input.declarations.get(id) {
                        jokers.push(*value as u8)
                    }
                    self.pos
                        .cards
                        .get(*id)
                        .cloned()
                        .ok_or_else(|| "札がありません。".into())
                })
                .collect()
        };
        let cards = group("cards")?;
        let n = input.rows.get("factors").copied().unwrap_or_default();
        let factors = (0..n)
            .map(|i| {
                Ok(Factor {
                    cards: group(&format!("factors.{i}.base"))?,
                    exponent: group(&format!("factors.{i}.exponent"))?,
                    tower: (2..=3)
                        .map(|level| group(&format!("factors.{i}.exponent{level}")))
                        .filter(|cards| !matches!(cards, Ok(v) if v.is_empty()))
                        .collect::<Result<_>>()?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Action::Play {
            cards,
            jokers,
            factors,
        })
    }

    /// Append the committed event without executing any old play rules.
    pub(crate) fn project_move(&self, g: &mut Game) -> Result<()> {
        let p = &self.pos;
        let r = p.history.last().ok_or("操作履歴がありません。")?;
        g.seed = p.seed;
        let seat = r.actor;
        let hand_before = g.hands[seat].len();
        let names = |ids: &[usize]| ids.iter().map(|&i| p.cards[i].clone()).collect::<Vec<_>>();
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
                let Action::Play {
                    cards,
                    jokers,
                    factors,
                } = self.numeric_play(&r.input)?
                else {
                    unreachable!()
                };
                value = if cards == ["X"] && factors.is_empty() {
                    "X".into()
                } else if g.settings.is_classic() {
                    r.tag.trim_end_matches('s').to_string()
                } else {
                    cards::number(&cards, &mut jokers.as_slice(), g.settings.base)?.to_string()
                };
                if !penalty {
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
        let revolution_changed = g.revolution != revolution;
        g.revolution = revolution;
        g.drew = p.turn_state.contains_key("drawn") && !self.finished();
        g.turn = p.turn;
        g.single_jokers = p.seats[p.turn]
            .state
            .get("singleJokers")
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        g.deck = names(&p.deck).into();
        g.discard = names(&p.discard).into();
        g.hands = p.seats.iter().map(|s| names(&s.hand)).collect();
        g.revealed = p
            .seats
            .iter()
            .map(|s| s.state.get("revealed").cloned().unwrap_or_default())
            .collect();
        if g.revealed.iter().all(String::is_empty) {
            g.revealed.clear()
        }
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
        let disqualified = p.seats[seat].disqualified;
        let out =
            !disqualified && matches!(action, Action::Play { .. }) && g.hands[seat].is_empty();
        let mut row = MoveRecord {
            seat,
            hand_before,
            emptied_deck: !drawn.is_empty() && p.deck.is_empty(),
            revolution_changed,
            next_turn: (!self.finished()).then_some(p.turn),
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
            disqualified,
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
    /// The seat that made operation `index` (zero-based).
    pub fn actor(&self, index: usize) -> Option<usize> {
        self.pos.history.get(index).map(|r| r.actor)
    }
    /// Consecutive latest turns in which no card moved at all. A departure
    /// neither counts nor interrupts the run.
    pub fn idle_turns(&self) -> usize {
        let mut turns: Vec<usize> = vec![];
        for r in self.pos.history.iter().rev() {
            if r.input.id == "$leave" {
                continue;
            }
            if !r.moves.is_empty() {
                turns.retain(|&t| t != r.turn);
                break;
            }
            if turns.last() != Some(&r.turn) {
                turns.push(r.turn)
            }
        }
        turns.len()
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
    pub(super) fn standard(settings: &Settings, n: usize) -> Result<Self> {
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
            strategy: Some(settings.preset.clone()),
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
        self.apply(seat, 0, input, 0, Recording::Trace(trace))
    }
    pub(crate) fn from_board(g: &Game) -> Result<Self> {
        let n = g.hands.len();
        let mut t = Self::standard(&g.settings, n)?;
        if let Some(rules) = &g.archived_rules {
            t.bundle.clone_from(&rules.0);
            t.module.clone_from(&rules.1);
            t.restore()?;
        }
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
                left: g.left.contains(&i),
                ..Default::default()
            };
            if let Some(mask) = g.revealed.get(i).filter(|m| !m.is_empty()) {
                seat.state.insert("revealed".into(), mask.clone());
            }
            p.seats.push(seat);
        }
        if !g.settings.is_classic() && g.single_jokers > 0 {
            p.seats[g.turn]
                .state
                .insert("singleJokers".into(), g.single_jokers.to_string());
        }
        for m in g.log.iter().filter(|m| m.disqualified) {
            p.seats
                .get_mut(m.seat)
                .ok_or("失格した席を確認してください。")?
                .disqualified = true;
        }
        restore_bottom_places(
            &mut p.seats,
            g.log
                .iter()
                .rev()
                .map(|m| m.seat)
                .chain(g.left.iter().rev().copied()),
        );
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
            let jokers = row.cards.iter().filter(|&&i| p.cards[i] == "X");
            for (&id, &value) in jokers.zip(&f.jokers) {
                p.declarations.insert(id, value.into());
            }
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

// The last action of each eliminated player gives the combined order of
// departures and disqualifications. A simulated position may have no log.
fn restore_bottom_places(seats: &mut [Seat], latest_first: impl Iterator<Item = usize>) {
    let mut last = seats.iter().filter(|s| !s.left && !s.disqualified).count();
    if last == seats.len() {
        return;
    }
    for i in latest_first.chain(0..seats.len()) {
        let Some(seat) = seats.get_mut(i) else {
            continue;
        };
        if (seat.left || seat.disqualified) && !seat.state.contains_key("leftPlace") {
            last += 1;
            seat.state.insert("leftPlace".into(), last.to_string());
        }
    }
}

// Rebuild only effects encoded by the public notation and displays.
pub(super) fn restore_public_state(p: &mut Position, v: &Value, classic: bool, open_hands: bool) {
    let shown = |id: &str| items(&v["displays"]).iter().any(|d| d["id"] == id);
    restore_bottom_places(
        &mut p.seats,
        items(&v["log"])
            .iter()
            .rev()
            .filter_map(|row| row["seat"].as_u64().map(|i| i as usize)),
    );
    if !classic && !open_hands {
        for (i, hand) in items(&v["hands"]).iter().enumerate() {
            if i == p.turn {
                continue;
            }
            let marks: String = items(hand)
                .iter()
                .map(|c| if c["card"] == "?" { '0' } else { '1' })
                .collect();
            if marks.contains('1') {
                p.seats[i].state.insert("revealed".into(), marks);
            }
        }
    }
    if shown("drawn") {
        p.turn_state.insert("drawn".into(), "1".into());
    }
    if !classic && !p.deck.is_empty() && p.deck.iter().all(|&id| p.cards[id] != "?") {
        p.game_state.insert("recycled".into(), "1".into());
    }
    let revolution = shown("revolution");
    if revolution {
        p.game_state.insert("revolution".into(), "1".into());
    }
    // In classic a pass lasts for the whole field. In the numbers games
    // only passes since the most recent successful play still count.
    let mut plays_left = if classic { p.field.len() } else { 1 };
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
            // A five-card (or longer) run flipped the direction after scoring.
            low = if revolution != (top.cards.len() >= 5) {
                (high + 1).saturating_sub(top.cards.len())
            } else {
                low.min(13usize.saturating_sub(top.cards.len()))
            };
        }
        top.state.insert("strength".into(), low.to_string());
    }
    for row in items(&v["log"]).iter().rev() {
        let line = string(&row["text"]);
        if line.starts_with("D(") || line == "% leave" {
            continue;
        }
        if !matches!(line, "%" | "@pass()" | "% timeout") && !line.contains(",P(") {
            plays_left -= 1;
            if plays_left == 0 {
                break;
            }
            continue;
        }
        let state = if classic {
            &mut p.field_state
        } else {
            &mut top.state
        };
        state.insert(format!("pass:{}", row["seat"]), "1".into());
    }
}

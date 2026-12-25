//! Transactional turn engine for TOML presets. Serialize Table only to trusted
//! storage. All live views go through the same per-viewer projection.
pub mod bot;
mod capacity;
mod history;
mod host;
mod standard;
mod ui;
use base64::{engine::general_purpose::STANDARD, Engine as _};
pub use history::{FieldRun, TurnSummary};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;
use wasmi::{Config, Engine, Module};

type Result<T> = std::result::Result<T, String>;
type State = BTreeMap<String, String>;
type Cards = Vec<usize>;
enum Projection {
    Live,
    SpectatorHands,
    Replay,
}
enum Recording<'a> {
    Commit,
    // Keep each seat's notation for subsequent bots without replay frames.
    SelfPlay,
    Trace(&'a mut Vec<String>),
    Trial(Option<usize>),
}
const MAX_PLAYERS: usize = 16;
const MAX_CARDS: usize = 864;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub preset: Value,
    pub wasm: String,
    /// Indices of the original Wasm exports when a preset disables some onPlay hooks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_play_slots: Vec<usize>,
}

// Only retained in memory when reviewing a table built with older rules.
pub(crate) type ArchivedRules = std::sync::Arc<(Bundle, Option<Module>)>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub id: String,
    pub cards: BTreeMap<String, Cards>,
    pub values: BTreeMap<String, i32>,
    pub rows: BTreeMap<String, usize>,
    pub declarations: BTreeMap<usize, i32>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Seat {
    hand: Cards,
    place: usize,
    left: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    disqualified: bool,
    state: State,
}
impl Seat {
    fn active(&self) -> bool {
        !self.left && !self.disqualified && self.place == 0
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Play {
    cards: Cards,
    owner: Option<usize>,
    index: Option<usize>,
    state: State,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Record {
    input: Input,
    all: Cards,
    actor: usize,
    turn: usize,
    next: Option<usize>,
    tag: String,
    moves: Vec<(usize, i32, i32)>,
    elapsed: u32,
    lines: Vec<String>,
    join_next: bool,
    #[serde(skip)]
    recorded_bytes: OnceLock<usize>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Position {
    cards: Vec<String>,
    deck: Cards,
    discard: Cards,
    field: Vec<Play>,
    seats: Vec<Seat>,
    game_state: State,
    turn_state: State,
    field_state: State,
    declarations: BTreeMap<usize, i32>,
    turn: usize,
    number: usize,
    seed: u64,
    ranks: Vec<usize>,
    history: Vec<Record>,
    #[serde(skip)]
    archived_bytes: OnceLock<usize>,
}
impl Position {
    fn row(&self, id: i32) -> Option<&Play> {
        self.field.get((-4i32).checked_sub(id)? as usize)
    }
    fn zone(&self, id: i32) -> Option<&Cards> {
        match id {
            -1 => Some(&self.deck),
            -2 => Some(&self.discard),
            0.. => self.seats.get(id as usize).map(|s| &s.hand),
            _ => self.row(id).map(|r| &r.cards),
        }
    }
    fn next(&self, seat: usize) -> Result<usize> {
        let n = self.seats.len();
        (1..=n)
            .map(|i| (seat + i) % n)
            .find(|&i| self.seats[i].active())
            .ok_or("手番にできる席がありません。".into())
    }
    fn rng(&mut self) -> StdRng {
        let mut rng = StdRng::seed_from_u64(self.seed);
        self.seed = rng.gen();
        rng
    }
}

// One format covers the live position, prior deals and encoded replay frames.
// Check it before interpreting any of those frames with the current engine.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum TableFormat {
    #[serde(rename = "QK++/table/1")]
    V1,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Table {
    format: TableFormat,
    bundle: Bundle,
    strategy: Option<bot::Strategy>,
    names: Vec<String>,
    pos: Position,
    games: Vec<Position>,
    // Prior positions omit the immutable card catalogue and append-only log.
    // A byte bound prevents custom State from multiplying without limit.
    replay: VecDeque<String>,
    series: Option<Vec<usize>>,
    #[serde(skip)]
    module: Option<Module>,
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Start,
    Turn,
    Play,
    Click,
    Timeout,
    Leave,
    Resolve,
    End,
    View,
    Query,
    Notation,
}
const RULE_FUEL: u64 = 16_000_000;
const CALLBACK_FUEL: u64 = 3_000_000;

#[derive(Default, Serialize)]
struct RuleFuel {
    used: u64,
    peak: u64,
    callback: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
}

struct Run<'a> {
    module: &'a Module,
    preset: &'a Value,
    on_play_slots: &'a [usize],
    names: &'a [String],
    games: &'a [Position],
    p: Position,
    pending: Record,
    phase: Phase,
    viewer: i32,
    visible: Vec<bool>,
    next: i32,
    verdict: Option<Result<()>>,
    output: String,
    generations: Vec<i32>,
    series: Option<Vec<usize>>,
    fuel: RuleFuel,
    primes: usize,
    play_steps: usize,
}

fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
const RULE_SDK_VERSION: u8 = 1;

fn check_sdk(module: &Module, name: &str, version: u8, kind: &str) -> Result<()> {
    let mut sections = module.custom_sections().filter(|s| s.name() == name);
    if sections.next().is_none_or(|s| s.data() != [version]) || sections.next().is_some() {
        return Err(format!(
            "この{kind}はSDK v{version}に対応していません。ソースを開いて再ビルドしてください。"
        ));
    }
    Ok(())
}

fn compile(bundle: &Bundle) -> Result<Module> {
    if bundle.wasm.len() > 140_000 || bundle.preset.to_string().len() > 65536 {
        return Err("プリセットが大きすぎます。".into());
    }
    ui::check(&bundle.preset)?;
    let mut config = Config::default();
    config.consume_fuel(true);
    let bytes = STANDARD
        .decode(&bundle.wasm)
        .map_err(|_| "Wasmの形式を確認してください。")?;
    let module = Module::new(&Engine::new(&config), bytes.as_slice())
        .map_err(|_| "Wasmを読み込めません。")?;
    check_sdk(&module, "qk.rule.sdk", RULE_SDK_VERSION, "ルール")?;
    Ok(module)
}
impl Bundle {
    pub fn validate(&self) -> Result<()> {
        compile(self).map(|_| ())
    }
}
impl Table {
    pub fn series_finished(&self) -> bool {
        self.series.is_some()
    }
    pub fn set_names(&mut self, names: Vec<String>) -> Result<()> {
        if names.len() != self.names.len() {
            return Err("参加人数が変わりました。".into());
        }
        self.names = names;
        Ok(())
    }
    pub fn new(
        bundle: Bundle,
        names: Vec<String>,
        seed: u64,
        first: Option<usize>,
    ) -> Result<Self> {
        Self::new_with_fuel(bundle, names, seed, first).map(|(table, _)| table)
    }
    fn new_with_fuel(
        bundle: Bundle,
        names: Vec<String>,
        seed: u64,
        first: Option<usize>,
    ) -> Result<(Self, RuleFuel)> {
        let n = names.len();
        if !(2..=MAX_PLAYERS).contains(&n) || first.is_some_and(|i| i >= n) {
            return Err("人数と先手を確認してください。".into());
        }
        let module = Some(compile(&bundle)?);
        // Exact copies can use a distributed strategy without gaining official
        // room status. Modified configurations are selected by the server.
        let strategy = Bundle::catalog()
            .iter()
            .find(|(_, item)| *item == &bundle)
            .map(|(id, _)| bot::Strategy::V1(id.clone()));
        let mut t = Self {
            format: TableFormat::V1,
            strategy,
            bundle,
            names,
            pos: Position::default(),
            games: vec![],
            replay: Default::default(),
            series: None,
            module,
        };
        let fuel = t.start(seed, first)?;
        Ok((t, fuel))
    }
    fn undealt(&self, n: usize, seed: u64) -> Result<Position> {
        let deck = &self.bundle.preset["deck"];
        let copies = match deck.get("copies") {
            None => 1,
            Some(v) if v.is_object() => n.div_ceil(
                v["playersPerCopy"]
                    .as_u64()
                    .filter(|&x| (1..=16).contains(&x))
                    .ok_or("組数の人数指定が不正です。")? as usize,
            ),
            Some(v) => v
                .as_u64()
                .filter(|&x| (1..=16).contains(&x))
                .ok_or("組数が不正です。")? as usize,
        };
        let jokers = deck
            .get("jokers")
            .map_or(Some(2), Value::as_u64)
            .filter(|&v| v <= 54)
            .ok_or("Xの枚数が不正です。")?;
        let mut p = Position {
            seed,
            seats: vec![Seat::default(); n],
            ..Default::default()
        };
        {
            for rank in "A23456789TJQK".chars() {
                for suit in "shdc".chars() {
                    let name = format!("{rank}{suit}");
                    let count = deck["cards"]
                        .get(&name)
                        .map_or(Some(1), Value::as_u64)
                        .filter(|&v| v <= 16)
                        .ok_or("札の枚数が不正です。")?;
                    for _ in 0..count {
                        p.cards.push(name.clone())
                    }
                }
            }
            if let Some(cards) = deck["cards"].as_object() {
                for (name, value) in cards {
                    if crate::cards::numeric_face(name).is_none() {
                        continue;
                    }
                    let count = value
                        .as_u64()
                        .filter(|&v| v <= 16)
                        .ok_or("札の枚数が不正です。")?;
                    p.cards
                        .extend(std::iter::repeat_n(name.clone(), count as usize));
                }
            }
            for _ in 0..jokers {
                p.cards.push("X".into())
            }
        }
        let minimum = deck
            .get("copies")
            .and_then(|v| v.get("minCardsPerPlayer"))
            .map_or(Some(0), Value::as_u64)
            .filter(|&x| x <= MAX_CARDS as u64)
            .ok_or("札の最低枚数が不正です。")? as usize;
        let copies = copies.max((minimum * n).div_ceil(p.cards.len().max(1)));
        if p.cards.is_empty() || copies > 16 || p.cards.len() * copies > MAX_CARDS {
            return Err("札の総数を確認してください。".into());
        }
        let size = p.cards.len();
        for _ in 1..copies {
            p.cards.extend_from_within(..size);
        }
        Ok(p)
    }
    fn start(&mut self, seed: u64, first: Option<usize>) -> Result<RuleFuel> {
        let n = self.names.len();
        let mut p = self.undealt(n, seed)?;
        let mut rng = p.rng();
        p.cards.shuffle(&mut rng);
        p.deck = (0..p.cards.len()).collect();
        p.deck.shuffle(&mut rng);
        p.turn = first.unwrap_or_else(|| rng.gen_range(0..n));
        let mut r = self.run(p)?;
        r.events("onStart", Phase::Start)?;
        if r.next >= 0 {
            r.p.turn = r.next as usize
        }
        r.p.number = 1;
        r.events("onTurnStart", Phase::Turn)?;
        capacity::check(&self.games, &mut r.p)?;
        let (pos, fuel) = (r.p, r.fuel);
        self.pos = pos;
        self.replay.clear();
        Ok(fuel)
    }
    fn run(&self, p: Position) -> Result<Run<'_>> {
        let n = p.cards.len();
        Ok(Run {
            module: self.module.as_ref().ok_or("Wasmが未読込です。")?,
            preset: &self.bundle.preset,
            on_play_slots: &self.bundle.on_play_slots,
            names: &self.names,
            games: &self.games,
            p,
            pending: Record::default(),
            phase: Phase::Query,
            viewer: -1,
            visible: vec![false; n],
            next: -1,
            verdict: None,
            output: String::new(),
            generations: vec![0; n],
            series: None,
            fuel: RuleFuel::default(),
            primes: 0,
            play_steps: 0,
        })
    }
    pub fn restore(&mut self) -> Result<()> {
        if self.module.is_none() {
            self.module = Some(compile(&self.bundle)?)
        }
        Ok(())
    }
    pub fn turn(&self) -> usize {
        self.pos.turn
    }
    pub fn turn_number(&self) -> usize {
        self.pos.number
    }
    pub fn revision(&self) -> usize {
        self.pos.history.len()
    }
    pub fn finished(&self) -> bool {
        !self.pos.ranks.is_empty()
    }
    pub fn ranks(&self) -> &[usize] {
        &self.pos.ranks
    }
    pub fn active(&self, i: usize) -> bool {
        self.pos.seats.get(i).is_some_and(Seat::active)
    }
    pub fn rematch(&mut self, seed: u64, first: Option<usize>) -> Result<()> {
        self.rematch_with_fuel(seed, first).map(drop)
    }
    fn rematch_with_fuel(&mut self, seed: u64, first: Option<usize>) -> Result<RuleFuel> {
        if !self.finished()
            || self.series.is_some()
            || self.games.len() >= 32
            || first.is_some_and(|s| s >= self.names.len())
        {
            return Err("連戦を開始できません。".into());
        }
        self.start(seed, first)
    }
    pub fn view(&self, viewer: Option<usize>, form: Input) -> Result<Value> {
        self.current_view(viewer, form, Projection::Live)
            .map(|(view, _)| view)
    }
    /// Reveal only current hand faces to an authorized spectator. Keep the
    /// spectator's onView, notation, hidden field cards and lack of card IDs.
    pub fn spectator_with_hands(&self) -> Result<Value> {
        self.current_view(None, Input::default(), Projection::SpectatorHands)
            .map(|(view, _)| view)
    }
    fn current_view(
        &self,
        viewer: Option<usize>,
        form: Input,
        mode: Projection,
    ) -> Result<(Value, RuleFuel)> {
        if viewer.is_some_and(|s| s >= self.names.len()) {
            return Err("席がありません。".into());
        }
        let mut r = self.run(self.pos.clone())?;
        let mut view = r.project(viewer, form, mode)?;
        if self.finished() {
            view["replayFrom"] = json!(self.revision() - self.replay.len());
        }
        view["seriesFinished"] = json!(self.series.is_some());
        view["seriesRanks"] = json!(self.series);
        Ok((view, r.fuel))
    }
    pub fn replay(&self, viewer: Option<usize>, index: usize) -> Result<Value> {
        if !self.finished() || viewer.is_some_and(|i| i >= self.names.len()) {
            return Err("終局した卓を指定してください。".into());
        }
        if index == self.revision() {
            return self.view(viewer, Input::default());
        }
        let frame = index
            .checked_sub(self.revision() - self.replay.len())
            .and_then(|i| self.replay.get(i))
            .ok_or("指定した局面がありません。")?;
        let mut p: Position = serde_json::from_str(frame).map_err(|_| "局面を復元できません。")?;
        p.cards.clone_from(&self.pos.cards);
        p.history = self.pos.history[..index].to_vec();
        let mut r = self.run(p)?;
        // The current result was not yet known at this point.
        r.games = &self.games[..self.games.len() - 1];
        let mut view = r.project(viewer, Input::default(), Projection::Replay)?;
        view["seriesFinished"] = json!(false);
        view["seriesRanks"] = Value::Null;
        Ok(view)
    }
    fn remember(&mut self) {
        let cards = std::mem::take(&mut self.pos.cards);
        let history = std::mem::take(&mut self.pos.history);
        let frame = serde_json::to_string(&self.pos).expect("serializable position");
        self.pos.cards = cards;
        self.pos.history = history;
        self.replay.push_back(frame);
        let mut bytes = self.replay.iter().map(String::len).sum::<usize>();
        while bytes > 8 * 1024 * 1024 {
            bytes -= self.replay.pop_front().unwrap().len();
        }
    }
    pub fn act(&mut self, seat: usize, revision: usize, input: Input, elapsed: u32) -> Result<()> {
        self.act_with_fuel(seat, revision, input, elapsed).map(drop)
    }
    fn act_with_fuel(
        &mut self,
        seat: usize,
        revision: usize,
        input: Input,
        elapsed: u32,
    ) -> Result<RuleFuel> {
        if input.id.starts_with('$') {
            return Err("手番と操作を確認してください。".into());
        }
        self.apply(seat, revision, input, elapsed, Recording::Commit)
    }
    pub fn timeup(&mut self, elapsed: u32) -> Result<()> {
        self.system_action(self.turn(), "$timeout", elapsed)
            .map(drop)
    }
    pub fn leave(&mut self, seat: usize) -> Result<()> {
        self.system_action(seat, "$leave", 0).map(drop)
    }
    // A broken callback cannot veto a resignation or extend an expired turn.
    // Discard all its effects and commit only the mandatory system transition.
    fn system_action(&mut self, seat: usize, id: &str, elapsed: u32) -> Result<RuleFuel> {
        if self.finished() || !self.active(seat) {
            return Err("この席の対局は終了しています。".into());
        }
        let input = Input {
            id: id.into(),
            ..Default::default()
        };
        let error = match self.apply(
            seat,
            self.revision(),
            input.clone(),
            elapsed,
            Recording::Commit,
        ) {
            Ok(fuel) => return Ok(fuel),
            Err(error) => error,
        };
        let mut p = self.pos.clone();
        let turn = p.number;
        let leave = id == "$leave";
        if leave {
            p.seats[seat].left = true;
        }
        let remaining = p.seats.iter().filter(|s| s.active()).count();
        let stop = remaining <= 1
            || p.history.len() >= 2047
            || !capacity::can_recover_twice(&self.games, &mut p);
        if stop {
            let first = 1 + p.seats.iter().filter(|s| s.place > 0).count();
            for player in &mut p.seats {
                if player.place == 0 {
                    player.place = if player.left || player.disqualified {
                        first + remaining
                    } else {
                        first
                    };
                }
                p.ranks.push(player.place);
            }
        } else if seat == p.turn {
            p.turn = p.next(seat)?;
            p.number += 1;
            p.turn_state.clear();
        }
        let label = if leave { "leave" } else { "timeout" };
        p.history.push(Record {
            actor: seat,
            input,
            turn,
            elapsed,
            next: (!stop).then_some(p.turn),
            lines: vec![format!("% {label}（ルール実行失敗）"); self.names.len() + 1],
            ..Default::default()
        });
        capacity::check(&self.games, &mut p)?;
        self.remember();
        self.pos = p;
        if stop {
            self.games.push(self.pos.clone());
            self.series = Some(vec![]);
        }
        Ok(RuleFuel {
            warning: Some(error),
            ..Default::default()
        })
    }
    fn apply(
        &mut self,
        seat: usize,
        revision: usize,
        input: Input,
        elapsed: u32,
        mut recording: Recording<'_>,
    ) -> Result<RuleFuel> {
        if self.finished() || !self.active(seat) || revision != self.revision() || revision >= 2048
        {
            return Err("局面が変わりました。最新の手番を確認してください。".into());
        }
        if seat != self.turn() && input.id != "$leave" {
            return Err("自分の手番をお待ちください。".into());
        }
        let simulation = !matches!(recording, Recording::Commit);
        let mut r = self.run(self.pos.clone())?;
        r.pending = Record {
            actor: seat,
            turn: r.p.number,
            input,
            elapsed,
            ..Default::default()
        };
        let id = r.pending.input.id.clone();
        let mut notation = String::new();
        match id.as_str() {
            "$leave" => {
                r.p.seats[seat].left = true;
                r.next = if seat == r.p.turn { -1 } else { -2 };
                r.events("onLeave", Phase::Leave)?;
            }
            "$timeout" => {
                r.events("onTimeup", Phase::Timeout)?;
            }
            _ => {
                // Only owned, non-duplicated cards may be referenced by callbacks.
                r.prepare()?;
                r.mask(Some(seat))?;
                r.phase = Phase::Query;
                let action = r.validate()?;
                notation = string(&action["notation"]).into();
                r.pending.join_next = action["joinNext"] == true;
                if id == "play" {
                    r.events("onPlay", Phase::Play)?;
                    if let Recording::Trace(trace) = &mut recording {
                        trace.extend(
                            items(&r.preset["events"]["onPlay"])
                                .iter()
                                .take(r.play_steps)
                                .map(|v| string(v).to_owned()),
                        );
                    }
                    if r.verdict.is_none() {
                        return Err("この出し方は受理されませんでした。".into());
                    }
                } else {
                    r.next = -2;
                    r.phase = Phase::Click;
                    r.call_ui(string(&action["onClick"]), seat)?;
                }
                if let Some(Err(msg)) = r.verdict.take() {
                    return Err(msg);
                }
            }
        }
        r.events("onResolve", Phase::Resolve)?;
        if r.p.ranks.is_empty() {
            if r.next == -2 && id == "$timeout" {
                return Err("時間切れの手番は継続できません。".into());
            }
            if r.next != -2 || !r.p.seats[r.p.turn].active() {
                let target = if r.next >= 0 {
                    r.next as usize
                } else {
                    r.p.turn
                };
                r.p.turn = if r.next >= 0 && r.p.seats[target].active() {
                    target
                } else {
                    r.p.next(target)?
                };
                r.p.number += 1;
                r.p.turn_state.clear();
                r.events("onTurnStart", Phase::Turn)?;
            }
            r.pending.next = Some(r.p.turn);
        }
        if r.p.history.len() >= 2047 && r.p.ranks.is_empty() {
            return Err("この局の操作数が上限に達しました。".into());
        }
        r.p.history.push(r.pending.clone());
        let viewers = match recording {
            Recording::Commit | Recording::SelfPlay => 0..self.names.len() + 1,
            Recording::Trial(Some(i)) => i..i + 1,
            _ => 0..0,
        };
        if !viewers.is_empty() {
            let mut lines = vec![String::new(); viewers.end];
            for i in viewers {
                r.mask(if i == self.names.len() { None } else { Some(i) })?;
                r.phase = Phase::Notation;
                let line = if notation.is_empty() {
                    r.fallback()
                } else {
                    match r.call_ui(&notation, seat) {
                        Ok(_) => r.output.clone(),
                        Err(error) => {
                            r.fuel.warning = Some(error);
                            r.fallback()
                        }
                    }
                };
                lines[i] = line.replace(['\r', '\n'], " ");
            }
            r.p.history.last_mut().unwrap().lines = lines;
        }
        if !r.p.ranks.is_empty() {
            r.events("onGameEnd", Phase::End)?;
        }
        capacity::check(&self.games, &mut r.p)?;
        let (p, series, fuel) = (r.p, r.series, r.fuel);
        if !simulation {
            self.remember();
        }
        if !p.ranks.is_empty() {
            self.games.push(p.clone());
            self.series = if self.games.len() >= 32 {
                Some(series.unwrap_or_default())
            } else {
                series
            };
        }
        self.pos = p;
        Ok(fuel)
    }
}

impl Run<'_> {
    fn events(&mut self, key: &str, phase: Phase) -> Result<()> {
        self.phase = phase;
        for (i, id) in items(&self.preset["events"][key]).iter().enumerate() {
            let before = (phase == Phase::Play).then(|| {
                (
                    self.p.clone(),
                    self.pending.clone(),
                    self.next,
                    self.generations.clone(),
                )
            });
            let slot = if phase == Phase::Play {
                self.on_play_slots.get(i).copied().unwrap_or(i)
            } else {
                i
            };
            self.call(
                &format!("{key}_{slot}"),
                self.pending.actor,
                format_args!("{}.{key}", string(id)),
            )?;
            if let Some((p, record, next, generations)) = before {
                self.play_steps = i + 1;
                if self.verdict.is_some() {
                    break;
                }
                self.p = p;
                self.pending = record;
                self.next = next;
                self.generations = generations
            }
            if (phase == Phase::Resolve && !self.p.ranks.is_empty())
                || (phase == Phase::End && self.series.is_some())
            {
                break;
            }
        }
        Ok(())
    }
    fn mask(&mut self, viewer: Option<usize>) -> Result<()> {
        self.viewer = viewer.map_or(-1, |i| i as i32);
        self.visible.fill(false);
        for c in self
            .p
            .field
            .iter()
            .flat_map(|f| &f.cards)
            .chain(&self.p.discard)
            .chain(viewer.into_iter().flat_map(|i| &self.p.seats[i].hand))
        {
            self.visible[*c] = true
        }
        self.events("onView", Phase::View)
    }
    fn fallback(&self) -> String {
        match self.pending.input.id.as_str() {
            "$timeout" => "% timeout".into(),
            "$leave" => "% leave".into(),
            id => {
                let mut values = vec![];
                for (name, cards) in &self.pending.input.cards {
                    let symbols: String = cards
                        .iter()
                        .map(|&i| {
                            if self.visible[i] {
                                self.p.cards[i].chars().next().unwrap()
                            } else {
                                '?'
                            }
                        })
                        .collect();
                    values.push(format!("{name}={symbols}"));
                }
                for (key, value) in &self.pending.input.values {
                    values.push(format!("{key}={value}"));
                }
                format!("@{id}({})", values.join(","))
            }
        }
    }
}

struct MoveFuel {
    rule: RuleFuel,
    bot: Option<bot::BotFuel>,
}

// Trial undo reuses the table's size-limited replay frames. Each redo
// frame carries just the removed move, not a copy of the entire log.
#[derive(Default)]
pub(crate) struct Trial {
    table: Option<Table>,
    reference: Option<bot::Policy>,
    current: bot::Policy,
    redo: Vec<(Position, Option<Vec<usize>>)>,
    // In replay order: undoable positions, current position, then redoable positions.
    fuel: VecDeque<MoveFuel>,
}
impl Trial {
    pub fn active(&self) -> bool {
        self.table.is_some()
    }
    pub fn execute(&mut self, cmd: Value) -> Result<Value> {
        let op = string(&cmd["op"]);
        let input: Input =
            serde_json::from_value(cmd.get("input").cloned().unwrap_or_else(|| json!({})))
                .map_err(|_| "入力の形式を確認してください。")?;
        if op == "events.validate" {
            let bundle: Bundle = serde_json::from_value(cmd["bundle"].clone())
                .map_err(|_| "プリセットの形式を確認してください。")?;
            bundle.validate()?;
            return Ok(json!(true));
        }
        if op == "events.start" {
            let bundle = serde_json::from_value(cmd["bundle"].clone())
                .map_err(|_| "プリセットの形式を確認してください。")?;
            let n = cmd
                .get("players")
                .map_or(Some(2), Value::as_u64)
                .filter(|n| (2..=16).contains(n))
                .ok_or("試し対局の人数は2〜16人です。")?;
            let names = (1..=n).map(|i| format!("席{i}")).collect();
            let (table, rule) =
                Table::new_with_fuel(bundle, names, cmd["seed"].as_u64().unwrap_or(57), Some(0))?;
            let fuel = MoveFuel { rule, bot: None };
            let view = Self::render(
                &table,
                Some(&fuel),
                &cmd,
                Input::default(),
                false,
                cmd["wasm"].is_string(),
            )?;
            let current = match cmd["wasm"].as_str() {
                Some(wasm) => bot::Policy::Custom(wasm.to_owned()),
                None => bot::Policy::Auto,
            };
            current.validate()?;
            self.current = current;
            self.table = Some(table);
            self.fuel = VecDeque::from([fuel]);
            self.reference = None;
            self.redo.clear();
            return Ok(view);
        }
        let table = self.table.as_mut().ok_or("試し対局を開始してください。")?;
        if cmd
            .get("revision")
            .is_some_and(|value| value.as_u64() != Some(table.revision() as u64))
        {
            return Err("局面が変わりました。最新の手番を確認してください。".into());
        }
        let seat = cmd["seat"].as_u64().unwrap_or(table.turn() as u64) as usize;
        if cmd["viewer"]
            .as_u64()
            .is_some_and(|v| v >= table.names.len() as u64)
        {
            return Err("席がありません。".into());
        }
        let mut form = Input::default();
        match op {
            "events.estimates" => {
                if cmd.get("revision").is_none() {
                    return Err("局面番号を指定してください。".into());
                }
                let level = cmd
                    .get("level")
                    .map_or(Some(3), Value::as_u64)
                    .filter(|n| (1..=5).contains(n))
                    .ok_or("botの強さは1〜5で指定してください。")?;
                return Ok(json!(table.win_estimates(&self.current, level as u8)?));
            }
            "events.reference" => {
                let policy = bot::Policy::Custom(string(&cmd["wasm"]).into());
                policy.validate()?;
                self.reference = Some(policy);
                return Ok(json!(true));
            }
            "events.restart" => {
                // Start an independent game with the same compiled rules and opponent.
                let games = std::mem::take(&mut table.games);
                let series = table.series.take();
                let rule = table
                    .start(cmd["seed"].as_u64().unwrap_or(57), Some(0))
                    .inspect_err(|_| {
                        table.games = games;
                        table.series = series;
                    })?;
                self.fuel = VecDeque::from([MoveFuel { rule, bot: None }]);
                self.redo.clear();
            }
            "events.undo" => {
                let frame = table.replay.back().ok_or("移動できる局面がありません。")?;
                let mut previous: Position =
                    serde_json::from_str(frame).map_err(|_| "局面を復元できません。")?;
                table.replay.pop_back();
                if table.finished() {
                    table.games.pop();
                }
                previous.cards = std::mem::take(&mut table.pos.cards);
                previous.history = std::mem::take(&mut table.pos.history);
                table
                    .pos
                    .history
                    .push(previous.history.pop().expect("move for replay frame"));
                self.redo.push((
                    std::mem::replace(&mut table.pos, previous),
                    table.series.take(),
                ));
            }
            "events.redo" => {
                let (mut next, series) = self.redo.pop().ok_or("移動できる局面がありません。")?;
                table.remember();
                next.cards = std::mem::take(&mut table.pos.cards);
                table.pos.history.append(&mut next.history);
                next.history = std::mem::take(&mut table.pos.history);
                if !next.ranks.is_empty() {
                    table.games.push(next.clone());
                }
                table.pos = next;
                table.series = series;
            }
            "events.next" => {
                let rule = table.rematch_with_fuel(cmd["seed"].as_u64().unwrap_or(57), Some(0))?;
                self.fuel = VecDeque::from([MoveFuel { rule, bot: None }]);
                self.redo.clear();
            }
            "events.view" => form = input,
            _ => {
                let batch = op == "events.bot" && cmd["batch"] == true;
                let mut bot = None;
                let rule = match op {
                    "events.act" => table.act_with_fuel(
                        seat,
                        cmd["revision"]
                            .as_u64()
                            .ok_or("局面番号を指定してください。")?
                            as usize,
                        input,
                        0,
                    )?,
                    "events.bot" => {
                        let revision = cmd["revision"]
                            .as_u64()
                            .ok_or("局面番号を指定してください。")?;
                        let seed = cmd["seed"].as_u64().unwrap_or(57).wrapping_add(revision);
                        let level = match cmd.get("level") {
                            Some(v) => v
                                .as_u64()
                                .filter(|n| (1..=5).contains(n))
                                .ok_or("botの強さは1〜5で指定してください。")?
                                as u8,
                            None => 3,
                        };
                        let policy = if cmd["reference"] == true {
                            self.reference
                                .as_ref()
                                .ok_or("比較用botを設定してください。")?
                        } else {
                            &self.current
                        };
                        let (input, usage) =
                            table.trial_bot(seat, level, seed, policy, cmd["botsOnly"] == true)?;
                        bot = Some(usage);
                        table.act_with_fuel(seat, revision as usize, input, 0)?
                    }
                    "events.leave" => table.system_action(seat, "$leave", 0)?,
                    "events.timeout" => table.system_action(table.turn(), "$timeout", 0)?,
                    _ => return Err("操作がありません。".into()),
                };
                if batch {
                    table.replay.clear();
                } else if table.replay.len() > 64 {
                    table.replay.pop_front();
                }
                self.fuel
                    .truncate(self.fuel.len().saturating_sub(self.redo.len()));
                self.redo.clear();
                self.fuel.push_back(MoveFuel { rule, bot });
                // Batch play and the replay byte cap can discard several frames at once.
                while self.fuel.len() > table.replay.len() + 1 {
                    self.fuel.pop_front();
                }
            }
        }
        Self::render(
            table,
            self.fuel.get(table.replay.len()),
            &cmd,
            form,
            !self.redo.is_empty(),
            self.current != bot::Policy::Auto,
        )
    }

    fn render(
        table: &Table,
        fuel: Option<&MoveFuel>,
        cmd: &Value,
        form: Input,
        redo: bool,
        current: bool,
    ) -> Result<Value> {
        if cmd["batch"] == true {
            return Ok(json!({
                "turn": table.turn(), "revision": table.revision(), "ranks": table.ranks()
            }));
        }
        let fuel = fuel.ok_or("処理量を取得できません。試し対局を開始し直してください。")?;
        let viewer = match cmd["viewer"].as_i64() {
            Some(-1) => None,
            Some(n) if n >= 0 => Some(n as usize),
            _ if cmd["bots"][table.turn()] == true => None,
            _ => Some(table.turn()),
        };
        let (mut view, display) = table.current_view(viewer, form, Projection::Live)?;
        view["fuel"] = json!({
            "limit": RULE_FUEL, "callbackLimit": CALLBACK_FUEL,
            "rule": fuel.rule, "view": display, "bot": fuel.bot,
        });
        view["hasBot"] = json!(current || table.has_bot());
        view["undo"] = json!(!table.replay.is_empty());
        view["redo"] = json!(redo);
        Ok(view)
    }
}

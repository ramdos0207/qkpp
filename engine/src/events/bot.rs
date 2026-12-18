//! Each policy gets a fresh Wasm store. No rule imports, live position,
//! original shuffle seed, credentials or replay frames cross this boundary.
mod book;
mod forms;
mod simulation;
mod vm;
use super::*;
use crate::{cards, Action, Candidate, Game};
use simulation::Simulation;
pub(crate) use vm::patterns;
pub(super) use vm::validate;
pub use vm::{profiles, strategy, Thinking};

const MAX_CHOICES: usize = 200;

fn number_base(table: &Table) -> u32 {
    table.preset()["params"]["base"]
        .as_u64()
        .filter(|base| (2..=36).contains(base))
        .unwrap_or(10) as u32
}

// Candidates and book matches share the value of the main card group.
fn number(main: &[String], mut jokers: &[u8], base: u32) -> String {
    if main.len() == 1 && main[0] == "X" && jokers.is_empty() {
        return "X".into();
    }
    cards::number(main, &mut jokers, base)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Policy {
    #[default]
    Auto,
    Custom(String),
}

impl Policy {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Auto => Ok(()),
            Self::Custom(wasm) => vm::validate(wasm),
        }
    }
}

#[derive(Default)]
struct Choice {
    input: Input,
    number: String,
    plan: i32,
    replies: i32,
    guess: bool,
}
struct Search {
    view: Value,
    choices: Vec<Choice>,
    simulation: Simulation,
    book: book::Book,
    level: u8,
    delay: u64,
    submitted: Option<Input>,
    built_in_bots_only: bool,
    play_count: usize,
}

impl Table {
    pub fn sandbox(&self) -> Self {
        Self {
            bundle: self.bundle.clone(),
            strategy: self.strategy.clone(),
            names: self.names.clone(),
            pos: self.pos.clone(),
            games: self.games.clone(),
            replay: Default::default(),
            series: self.series.clone(),
            module: self.module.clone(),
        }
    }

    pub fn bot_input(&mut self, seat: usize, level: u8, seed: u64) -> Result<Input> {
        self.bot_turn(seat, level, seed, &Policy::Auto).map(|v| v.0)
    }

    pub fn bot_turn(
        &mut self,
        seat: usize,
        level: u8,
        seed: u64,
        policy: &Policy,
    ) -> Result<(Input, u64)> {
        self.bot_turn_in_room(seat, level, seed, policy, false)
    }

    pub fn bot_turn_in_room(
        &mut self,
        seat: usize,
        level: u8,
        seed: u64,
        policy: &Policy,
        built_in_bots_only: bool,
    ) -> Result<(Input, u64)> {
        let (program, search) =
            self.bot_search(seat, level, seed, policy, built_in_bots_only, false)?;
        let mut turn = program.start(search, level, seed, None)?;
        turn.step()?
            .ok_or_else(|| "botの処理量が上限を超えました。".into())
    }

    pub(super) fn trial_bot(
        &mut self,
        seat: usize,
        level: u8,
        seed: u64,
        policy: &Policy,
        bots_only: bool,
    ) -> Result<Input> {
        let (program, search) = self.bot_search(seat, level, seed, policy, bots_only, true)?;
        program
            .start(search, level, seed, None)?
            .step()?
            .map(|turn| turn.0)
            .ok_or_else(|| "botの処理量が上限を超えました。".into())
    }

    fn default_bot(&self, level: u8) -> Option<&str> {
        self.bundle
            .bot_wasm
            .as_deref()
            .or_else(|| self.strategy.as_deref().and_then(|id| strategy(id, level)))
    }

    pub fn has_bot(&self) -> bool {
        self.bundle.bot_wasm.is_some() || self.strategy.is_some()
    }

    pub fn uses_custom_bot(&self, policy: &Policy) -> bool {
        matches!(policy, Policy::Custom(_))
            || self
                .bundle
                .bot_wasm
                .as_deref()
                .is_some_and(|wasm| !vm::is_packaged(wasm))
    }

    /// Prepare a server-side turn that can be paused and resumed off the room lock.
    pub fn start_custom_bot(
        &mut self,
        level: u8,
        seed: u64,
        policy: &Policy,
        built_in_bots_only: bool,
        deadline: std::time::Instant,
    ) -> Result<Thinking> {
        if !self.uses_custom_bot(policy) {
            return Err("自作botを指定してください。".into());
        }
        let (program, mut search) =
            self.bot_search(self.turn(), level, seed, policy, built_in_bots_only, false)?;
        search.simulation.use_deadline(deadline);
        program.start(search, level, seed, Some(deadline))
    }

    fn bot_search(
        &mut self,
        seat: usize,
        level: u8,
        seed: u64,
        policy: &Policy,
        built_in_bots_only: bool,
        trial: bool,
    ) -> Result<(vm::Program, Search)> {
        if self.finished() || self.turn() != seat || !(1..=5).contains(&level) {
            return Err("botの手番と強さを確認してください。".into());
        }
        self.restore()?;
        let view = self.view(Some(seat), Input::default())?;
        let wasm = match policy {
            Policy::Auto => self.default_bot(level),
            Policy::Custom(wasm) => Some(wasm.as_str()),
        };
        let program = vm::Program::new(wasm, trial)?;
        let rng = StdRng::seed_from_u64(seed);
        let mut search = Search {
            simulation: Simulation::new(self, &view, program.steps(level), rng)?,
            book: book::Book::default(),
            level,
            view,
            choices: Vec::new(),
            delay: 750,
            submitted: None,
            built_in_bots_only,
            play_count: self.play_count(),
        };
        if !program.generates() {
            // A choose-only strategy can always use the generic form candidates.
            search = vm::Program::new(None, false)?.generate(search, level, seed)?;
        }
        Ok((program, search))
    }
}

impl Search {
    fn decision(&mut self, index: i32) -> Result<(Input, u64)> {
        let input = if index == -2 {
            self.submitted.take()
        } else {
            self.choices.get(index as usize).map(|c| c.input.clone())
        }
        .ok_or("botが選べる操作がありません。")?;
        if input.id.starts_with('$') {
            return Err("無効なbotの操作です。".into());
        }
        Ok((input, self.delay))
    }
}

// The position editor and the paired tournament use the same Wasm
// policy as the online room. Project the chosen move only after selection.
pub(crate) fn play(g: &Game, level: u8, seed: u64) -> Result<(Action, u64)> {
    let mut public = g.bot_position();
    // The stock and other hands stay masked. The cards played to the field
    // and discard pile in the numeric games are public.
    public.pile.clone_from(&g.pile);
    public.discard.clone_from(&g.discard);
    public.deck.truncate(g.deck.len());
    let mut table = Table::from_board(&public)?;
    table.pos.history = public
        .log
        .iter()
        .map(|row| {
            let mut lines = vec![String::new(); g.hands.len() + 1];
            lines[g.turn] = row.text.clone();
            Record {
                actor: row.seat,
                lines,
                ..Default::default()
            }
        })
        .collect();
    if let Some(card) = crate::advice::tactics::recycled(g) {
        if let Some(&id) = table.pos.deck.first() {
            // A masked trial may know just the top of the recycled stock.
            table.pos.cards[id] = card;
            table.pos.game_state.insert("recycled".into(), "1".into());
        }
    }
    let (input, delay) = table.bot_turn(g.turn, level, seed, &Policy::Auto)?;
    let action = match input.id.as_str() {
        "pass" => Action::Pass,
        "draw" => Action::Draw,
        "play" => table.numeric_play(&input)?,
        _ => return Err("未対応の操作です。".into()),
    };
    Ok((action, delay))
}

// Review excludes speculative declarations. Use a stable seed for both
// batch and single-position suggestions, independent of the real deal.
pub(crate) fn preferred(g: &Game, level: u8, plans: &[(i32, Candidate)]) -> Result<usize> {
    if plans.len() < 2 {
        return Ok(0);
    }
    let table = Table::from_board(g)?;
    let view = table.view(Some(g.turn), Input::default())?;
    let seed = 1729;
    let choices = plans
        .iter()
        .take(160)
        .map(|(plan, c)| {
            let input = table.action_input(g.turn, c.action.clone())?;
            Ok(forms::choice(input, &view, number_base(&table), *plan))
        })
        .collect::<Result<Vec<_>>>()?;
    let program = vm::Program::new(table.default_bot(level), false)?;
    let simulation = Simulation::new(&table, &view, program.steps(1), StdRng::seed_from_u64(seed))?;
    let search = Search {
        view,
        choices,
        simulation,
        book: book::Book::default(),
        level,
        delay: 750,
        submitted: None,
        built_in_bots_only: false,
        play_count: table.play_count(),
    };
    let i = program.review(search, level, seed)? as usize;
    Ok(if i < plans.len() { i } else { 0 })
}

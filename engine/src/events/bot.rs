//! Each policy gets a fresh Wasm store. No rule imports, live position,
//! original shuffle seed, credentials or replay frames cross this boundary.
mod forms;
mod prime;
mod simulation;
mod vm;
use super::*;
use crate::{Action, Candidate, Game, Settings};
use simulation::Simulation;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Policy {
    #[default]
    Auto,
    General,
    Family,
    Prime,
    Custom(String),
}

impl Policy {
    pub fn resolve(&self, settings: Option<&Settings>) -> Self {
        match self {
            Self::Auto => match settings {
                None => Self::General,
                Some(s) if s.official() && !s.is_classic() && s.allow == ["prime"] => Self::Prime,
                Some(_) => Self::Family,
            },
            other => other.clone(),
        }
    }

    pub fn validate(&self, settings: Option<&Settings>) -> Result<()> {
        match self {
            Self::Prime if Self::Auto.resolve(settings) != Self::Prime => {
                Err("素数大富豪botは公式の素数大富豪で使えます。".into())
            }
            Self::Custom(wasm) => vm::validate(wasm),
            _ => Ok(()),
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
    simulation: Option<Simulation>,
    delay: u64,
    submitted: Option<Input>,
}

impl Table {
    pub fn sandbox(&self) -> Self {
        Self {
            bundle: self.bundle.clone(),
            names: self.names.clone(),
            pos: self.pos.clone(),
            games: self.games.clone(),
            replay: Default::default(),
            series: self.series.clone(),
            module: self.module.clone(),
        }
    }

    // Convenience for standalone engine callers. Room code supplies the
    // server's own settings explicitly (None for uploaded presets).
    pub fn bot_input(&mut self, seat: usize, level: u8, seed: u64) -> Result<Input> {
        let settings = ["standard", "beginner", "extended", "semiprime", "classic"]
            .into_iter()
            .find(|id| Bundle::builtin(id).is_ok_and(|b| b == self.bundle))
            .map(Settings::preset);
        self.bot_turn(seat, level, seed, &Policy::Auto, settings.as_ref())
            .map(|v| v.0)
    }

    pub fn bot_turn(
        &mut self,
        seat: usize,
        level: u8,
        seed: u64,
        policy: &Policy,
        settings: Option<&Settings>,
    ) -> Result<(Input, u64)> {
        if self.finished() || self.turn() != seat || !(1..=5).contains(&level) {
            return Err("botの手番と強さを確認してください。".into());
        }
        self.restore()?;
        let view = self.view(Some(seat), Input::default())?;
        let policy = policy.resolve(settings);
        let mut rng = StdRng::seed_from_u64(seed);
        let prime = Policy::Auto.resolve(settings) == Policy::Prime;
        let choices = if policy == Policy::Prime || prime && matches!(policy, Policy::Custom(_)) {
            Policy::Prime.validate(settings)?;
            let game = prime::position(&view, settings.unwrap().clone())?;
            prime::choices(self, &game, &view, level, &mut rng)?
        } else {
            let mut moves = forms::choices(self, &view, settings, level, &mut rng);
            if let Some(s) = settings.filter(|s| {
                s.official() && s.preset == "semiprime" && items(&view["hands"][seat]).len() <= 16
            }) {
                let g = prime::position(&view, s.clone())?;
                // Include special roles, equations and wildcards as well as
                // the general permutations. The actual preset checks each.
                for (plan, c) in crate::advice::strategy::known(&g, level)
                    .into_iter()
                    .take(6)
                    .rev()
                {
                    moves.insert(
                        0,
                        Choice {
                            input: self.action_input(seat, c.action)?,
                            number: c.value,
                            plan,
                            ..Default::default()
                        },
                    );
                }
            }
            moves
        };
        let simulation = if policy == Policy::Prime {
            None
        } else {
            Some(Simulation::new(self, &view, settings, level, rng)?)
        };
        let mut search = Search {
            view,
            choices,
            simulation,
            delay: 750,
            submitted: None,
        };
        let index = vm::choose(&policy, &mut search, level, seed)?;
        let input = if index == -2 {
            search.submitted
        } else {
            search.choices.get(index as usize).map(|c| c.input.clone())
        }
        .ok_or("botが選べる操作がありません。")?;
        if input.id.starts_with('$') {
            return Err("無効なbotの操作です。".into());
        }
        Ok((input, search.delay))
    }
}

// The local position editor and the paired tournament use the same Wasm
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
            // A masked local trial may know just the top of the recycled stock.
            table.pos.cards[id] = card;
            table.pos.game_state.insert("recycled".into(), "1".into());
        }
    }
    let (input, delay) = table.bot_turn(g.turn, level, seed, &Policy::Auto, Some(&g.settings))?;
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
    if plans.len() < 2 || !g.settings.official() {
        return Ok(0);
    }
    let table = Table::from_board(g)?;
    let view = table.view(Some(g.turn), Input::default())?;
    let seed = 1729;
    let mut rng = StdRng::seed_from_u64(seed);
    let policy = Policy::Auto.resolve(Some(&g.settings));
    let choices = prime::evaluate(&table, g, &view, level, &mut rng, plans)?;
    let simulation = if policy == Policy::Family {
        Some(Simulation::new(&table, &view, Some(&g.settings), 1, rng)?)
    } else {
        None
    };
    let mut search = Search {
        view,
        choices,
        simulation,
        delay: 750,
        submitted: None,
    };
    let i = vm::choose(&policy, &mut search, level, seed)? as usize;
    Ok(if i < plans.len() { i } else { 0 })
}

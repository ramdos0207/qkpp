//! Server-authoritative QK++ turns, deterministic replay, analysis and puzzles.
//! Serialize a Game only for durable storage. Send Game::view to each peer.
mod advice;
mod cards;
mod estimate;
pub mod events;
mod game;
mod rules;
mod settings;
mod solve;
mod trial;

fn default_rng() -> impl rand::Rng {
    rand::thread_rng()
}

pub use game::Game;
use serde::{Deserialize, Serialize};
pub use settings::Settings;
pub use solve::Solution;
pub use trial::Trial;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub struct Factor {
    pub cards: Vec<String>,
    #[serde(default)]
    pub exponent: Vec<String>,
    /// Further exponent levels, in card order after the first exponent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tower: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Draw,
    Give {
        cards: Vec<String>,
    },
    Discard {
        cards: Vec<String>,
    },
    Pass,
    Timeout,
    Leave,
    Play {
        cards: Vec<String>,
        #[serde(default)]
        jokers: Vec<u8>,
        #[serde(default)]
        factors: Vec<Factor>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub struct Field {
    pub seat: usize,
    pub cards: Vec<String>,
    #[serde(default)]
    pub jokers: Vec<u8>,
    pub value: String,
    #[serde(default)]
    pub stair: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MoveRecord {
    pub seat: usize,
    /// Facts from the committed positions, available when projecting a
    /// score sheet. They do not change the saved or public move format.
    #[serde(skip)]
    pub hand_before: usize,
    #[serde(skip)]
    pub emptied_deck: bool,
    #[serde(skip)]
    pub revolution_changed: bool,
    /// Seat on turn in the committed position after this action, unless finished.
    #[serde(skip)]
    pub next_turn: Option<usize>,
    #[serde(default, rename = "giveTo", skip_serializing_if = "Option::is_none")]
    pub give_to: Option<usize>,
    /// A changed lead on the newly empty table. Older games and ordinary
    /// clears use the owner of the field or their next active neighbour.
    #[serde(default, rename = "leadTo", skip_serializing_if = "Option::is_none")]
    pub lead_to: Option<usize>,
    /// An extra draw for another player never exposes cards in the log.
    /// The actual count can be smaller than requested, including zero.
    #[serde(default, rename = "drawTo", skip_serializing_if = "Option::is_none")]
    pub draw_to: Option<usize>,
    #[serde(
        default,
        rename = "drawRequested",
        skip_serializing_if = "Option::is_none"
    )]
    pub draw_requested: Option<usize>,
    #[serde(default, rename = "drawCount", skip_serializing_if = "Option::is_none")]
    pub draw_count: Option<usize>,
    pub action: Action,
    pub value: String,
    pub penalty: bool,
    pub drawn: Vec<String>,
    pub clear: bool,
    pub revolution: bool,
    pub out: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disqualified: bool,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(default)]
    pub single_jokers: usize,
    #[serde(default)]
    pub give_to: Option<usize>,
    #[serde(default)]
    pub can_discard: bool,
    pub team: bool,
    pub no_draw: bool,
    pub reverse: bool,
    pub turn: usize,
    pub rank: Vec<usize>,
    pub left: Vec<usize>,
    pub passed: Vec<usize>,
    pub hands: Vec<Vec<String>>,
    pub field: Option<Field>,
    pub revolution: bool,
    pub drew: bool,
    pub remaining: usize,
    pub finished: bool,
    pub log: Vec<MoveRecord>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Candidate {
    pub action: Action,
    pub value: String,
    pub text: String,
    pub reason: String,
    /// A replayable route to shedding the remaining cards. Explicit Pass
    /// actions are assumptions about opponents, never predicted responses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<Action>,
}

/// Lightweight projection for moving through multiple review positions.
/// Hand, deck, and prior move lists are intentionally not repeated here.
#[derive(Clone, Debug, Serialize)]
pub struct DecisionReview {
    pub index: usize,
    pub mistake: bool,
    pub comment: String,
    pub options: usize,
    pub finishing: bool,
    pub suggestion: Option<Candidate>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    #[serde(default)]
    pub visible_seats: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_hands: Option<Vec<Vec<String>>>,
    pub view: View,
    pub deck: Vec<String>,
    pub candidates: Vec<Candidate>,
    pub win_rates: Vec<f32>,
    pub mistake: bool,
    #[serde(default)]
    pub estimate: String,
    #[serde(default)]
    pub comment: String,
}

/// One row per retained position, starting at operation number `from`.
#[derive(Serialize)]
pub struct WinEstimates {
    pub from: usize,
    pub history: Vec<Vec<f32>>,
    pub estimate: String,
}

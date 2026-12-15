use crate::Action;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Solution {
    pub best: Action,
    pub winning: Vec<Action>,
    pub line: Vec<Action>,
    pub winner: Option<usize>,
}

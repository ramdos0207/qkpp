//! Fast filters for bot candidate search and hand analysis. Authoritative
//! play, including every move made by a bot, goes through events::Table.
use crate::{
    cards::{expression, number, rank, suit},
    Action, Field, Game, Settings,
};
pub(crate) const CLEAR: i32 = 256;
pub(crate) const FLIP: i32 = 512;
pub(crate) const END: i32 = 8192;
pub(crate) struct Verdict {
    pub field: Field,
    pub flags: i32,
    pub penalty: bool,
}
pub(crate) fn classification(s: &Settings) -> (bool, bool) {
    (
        s.allow.iter().any(|v| v == "prime"),
        s.allow.iter().any(|v| v == "semiprime"),
    )
}
impl Game {
    pub(crate) fn evaluate(&self, seat: usize, action: &Action) -> Result<Verdict, String> {
        self.evaluate_inner(seat, action, false)
    }

    // Only for a finite, precomputed prime repertoire. Still check width,
    // joker syntax, ordering and special roles. Never use for a guessed play.
    pub(crate) fn recalled(&self, action: &Action) -> Result<Verdict, String> {
        self.evaluate_inner(self.turn, action, true)
    }

    fn evaluate_inner(
        &self,
        seat: usize,
        action: &Action,
        memorized: bool,
    ) -> Result<Verdict, String> {
        let Action::Play {
            cards,
            jokers,
            factors,
        } = action
        else {
            return Err("札を選んでください。".into());
        };
        let s = &self.settings;
        let width = cards.len();
        if width == 0
            || action.used().len() > 128
            || self.field.as_ref().is_some_and(|f| f.cards.len() != width)
        {
            return Err("札の枚数を確認してください。".into());
        }
        let mut stair = false;
        let mut flags = 0;
        let mut penalty = false;
        let mut xs = &jokers[..];
        let value = if s.is_classic() {
            if !factors.is_empty() {
                return Err("式は使えません。".into());
            }
            let strengths = cards
                .iter()
                .filter(|c| rank(c) < 14)
                .map(|c| ((rank(c) + 10) % 13, suit(c)))
                .collect::<Vec<_>>();
            let mut low = strengths.iter().map(|v| v.0).min().unwrap_or(13);
            let high = strengths.iter().map(|v| v.0).max().unwrap_or(0);
            stair = low < high;
            if stair {
                if !(3..=13).contains(&width)
                    || usize::from(high - low) >= width
                    || strengths.iter().enumerate().any(|(i, c)| {
                        c.1 == 0 || c.1 != strengths[0].1 || strengths[..i].contains(c)
                    })
                {
                    return Err("階段を確認してください。".into());
                }
                low = if self.revolution {
                    (high + 1).saturating_sub(width as u8)
                } else {
                    low.min(13 - width as u8)
                };
            }
            if let Some(f) = &self.field {
                let before = f.value.parse::<u8>().unwrap_or(13);
                if before == 13 && cards == &["3s"] {
                    flags |= CLEAR
                } else if stair != f.stair
                    || before == 13
                    || low != 13 && (low == before || (low > before) == self.revolution)
                {
                    return Err("場と強さを確認してください。".into());
                }
            }
            if low <= 5 && (low == 5 || stair && usize::from(low) + width > 5) {
                flags |= CLEAR
            }
            if width >= if stair { 5 } else { 4 } {
                flags |= FLIP
            }
            if cards == &["X"] {
                "X".into()
            } else {
                low.to_string()
            }
        } else if cards == &["X"] && factors.is_empty() {
            // A repeated cut can lose even with an empty hand. Ask the
            // preset before treating it as a winning move in search/review.
            if seat == self.turn && self.single_jokers > 0 {
                let mut next = self.clone();
                next.act(seat, action.clone())?;
                if next.log.last().is_some_and(|m| m.disqualified) {
                    return Err("この手で失格になります。".into());
                }
            }
            flags |= CLEAR;
            "X".into()
        } else {
            let n = number(cards, &mut xs, s.base)?;
            if let Some(f) = &self.field {
                let prev = f.value.parse().map_err(|_| "場の数を確認してください。")?;
                if n == prev || (n > prev) == self.revolution {
                    return Err("場の数との大小を確認してください。".into());
                }
            }
            if !factors.is_empty() {
                penalty = !s.factors || !expression(&n, factors, &mut xs, s.base)?
            } else if s.cut57 && n == 57u32.into() {
                flags |= CLEAR
            } else if s.revolution1729 && n == 1729u32.into() {
                flags |= FLIP
            } else if !memorized {
                let prime = qk_math::is_prime(&n);
                penalty = !s.allow.iter().any(|kind| match kind.as_str() {
                    "prime" => prime,
                    "semiprime" => !prime && qk_math::check_semiprime(&n) == Some(true),
                    "composite" => !prime && n > 1u32.into(),
                    _ => false,
                })
            }
            n.to_string()
        };
        if !xs.is_empty() {
            return Err("宣言を確認してください。".into());
        }
        Ok(Verdict {
            field: Field {
                cards: cards.clone(),
                seat,
                jokers: jokers.clone(),
                value,
                stair,
            },
            flags,
            penalty,
        })
    }
}

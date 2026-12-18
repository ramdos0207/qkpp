//! A limited repertoire, current hand and public facts are sufficient
//! for bot decisions and post-game review. The bot request additionally
//! masks private data at the boundary.
pub(crate) mod repertoire;
mod review;
mod strategy;
pub(crate) mod tactics;
#[cfg(test)]
mod tests;
mod variants;

use crate::{Action, Game, Review};
use rand::Rng;
use strategy::ranked;

const FINISH: i32 = 100_000;

impl Game {
    pub fn candidates(&self) -> Vec<Action> {
        ranked(self, 5).into_iter().map(|(_, c)| c.action).collect()
    }
    pub fn bot(&self, level: u8) -> (Action, u64) {
        self.bot_with_rng(level, &mut crate::default_rng())
    }

    /// Deterministic policy testing when supplied with a seeded RNG.
    pub fn bot_with_rng(&self, level: u8, rng: &mut impl Rng) -> (Action, u64) {
        crate::events::bot::play(self, level.clamp(1, 5), rng.gen()).unwrap_or((Action::Pass, 750))
    }

    pub fn review(&self, index: usize) -> Review {
        self.review_at_level(index, 5)
    }

    /// Reconstruct the recorded table first. Candidate generation only
    /// receives the acting seat's perspective and the selected repertoire.
    pub fn review_at_level(&self, index: usize, level: u8) -> Review {
        let level = level.clamp(1, 5);
        let g = self.at(index);
        let public = g.bot_position();
        let visible_seats = public
            .hands
            .iter()
            .enumerate()
            .filter_map(|(seat, h)| {
                (seat == g.turn || !h.is_empty() && h.iter().all(|c| c != "?")).then_some(seat)
            })
            .collect();
        let candidates = review::candidates(&public, level);
        let (mistake, comment) = self.log.get(index).map_or_else(Default::default, |m| {
            review::feedback(&public, m, &candidates)
        });
        let estimator = crate::estimate::Estimator::for_game(&g);
        let win_rates = estimator.rates(&g);
        let deck = g
            .deck
            .iter()
            .chain(&g.discard)
            .take(g.remaining())
            .cloned()
            .collect();
        let partial = public
            .hands
            .iter()
            .any(|h| h.iter().any(|c| c == "?") && h.iter().any(|c| c != "?"));
        Review {
            visible_seats,
            visible_hands: partial.then_some(public.hands),
            view: g.redact(None, true),
            deck,
            win_rates,
            candidates,
            mistake,
            comment,
            estimate: estimator.description(),
        }
    }

    /// Indexes are positions *before* the corresponding move. Traverse the
    /// recorded effects once per batch, then reuse the very same analysis as
    /// single-position review without exposing anyone else's cards to it.
    pub fn review_decisions(&self, indexes: &[usize], level: u8) -> Vec<crate::DecisionReview> {
        let Some(&last) = indexes.last() else {
            return Vec::new();
        };
        let mut rows = Vec::with_capacity(indexes.len());
        self.replay(last, |position| {
            let index = position.log.len();
            if indexes.get(rows.len()) != Some(&index) {
                return;
            }
            let Some(record) = self.log.get(index) else {
                return;
            };
            let public = position.bot_position();
            let candidates = review::candidates(&public, level.clamp(1, 5));
            let (mistake, comment) = review::feedback(&public, record, &candidates);
            let hand = position.hands[position.turn].len();
            let finish = candidates
                .iter()
                .position(|c| c.action.used().len() == hand);
            let options = candidates.len();
            rows.push(crate::DecisionReview {
                index,
                mistake,
                comment,
                options,
                finishing: finish.is_some(),
                suggestion: candidates.into_iter().nth(finish.unwrap_or(0)),
            });
        });
        rows
    }

    /// Hints never need a win estimate or an unmasked review.
    pub fn hints(&self) -> Vec<crate::Candidate> {
        review::candidates(&self.bot_position(), 5)
    }
}

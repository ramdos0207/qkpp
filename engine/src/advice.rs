//! A limited repertoire, current hand and public facts are sufficient
//! for bot decisions and post-game review. The bot request additionally
//! masks private data at the boundary.
mod repertoire;
mod strategy;
mod tactics;
#[cfg(test)]
mod tests;

use crate::{cards::rank, Action, Candidate, Game, MoveRecord, Review};
use rand::Rng;
use strategy::ranked;
use tactics::{challenge, recover, replenish, speculative};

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
        let level = level.clamp(1, 5);
        let options = ranked(self, level);
        let can_draw = !self.drew && self.remaining() > 0 && !self.no_draw() && !self.finished();
        let n = self.hands[self.turn].len();
        let extra = self.additional();
        if extra != 0
            && options
                .first()
                .is_none_or(|(score, best)| *score < FINISH && best.action.used().len() < n)
        {
            // Preserve the best play. Shed an unmatched card first,
            // prioritizing even ranks that cannot be played alone.
            let mut reserved = options
                .first()
                .map(|(_, best)| best.action.used())
                .unwrap_or_default();
            let card = self.hands[self.turn]
                .iter()
                .filter(|card| {
                    if let Some(i) = reserved.iter().position(|c| c == card) {
                        reserved.swap_remove(i);
                        false
                    } else {
                        true
                    }
                })
                .min_by_key(|c| match rank(c) {
                    4 | 6 | 8 | 10 | 12 => 0,
                    1 | 9 => 1,
                    2 | 3 | 5 | 7 => 2,
                    _ => 3,
                });
            if let Some(c) = card {
                let cards = vec![c.clone()];
                let action = if extra & 32 != 0 {
                    Action::Give { cards }
                } else {
                    Action::Discard { cards }
                };
                return (action, 750 + rng.gen_range(0..430));
            }
        }
        // A draw before the first speculative play both fixes multiples of
        // three and offers twelve more cards on a failed declaration.
        let faces = self.hands[self.turn].iter().filter(|c| rank(c) > 9).count();
        let pressure = self
            .hands
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.turn)
            .map(|(_, h)| h.len())
            .max()
            .unwrap_or(0);
        let threshold = if level >= 5 && (11..=12).contains(&n) && pressure >= 10 {
            if pressure >= 20 {
                1750
            } else if faces < 4 {
                1350
            } else {
                970
            }
        } else if level == 4 && pressure >= 10 {
            705
        } else {
            450
        };
        let prepare = level >= 4
            && can_draw
            && n == 11
            && self.field.is_none()
            && options.first().is_none_or(|o| o.0 < threshold)
            && self.settings.official()
            && matches!(self.settings.preset.as_str(), "standard" | "extended")
            && !self
                .log
                .iter()
                .any(|m| m.seat == self.turn && matches!(m.action, Action::Play { .. }));
        let prepare = prepare
            || (level == 5
                && can_draw
                && self.field.is_some()
                && n == 11
                && self.settings.official()
                && matches!(self.settings.preset.as_str(), "standard" | "extended")
                && options.first().is_none_or(|o| o.0 < 1050));
        let all = if !prepare
            && options.first().is_none_or(|o| o.0 < threshold)
            && rng.gen_ratio(if level == 5 { 4 } else { 2 }, 4)
        {
            speculative(self, level, rng)
        } else {
            None
        };
        let response = if options.is_empty() && !can_draw {
            challenge(self, level, rng)
        } else {
            None
        };
        let speculative = all.is_some() || response.is_some();
        let replenish = replenish(self, level, options.first().map_or(0, |o| o.0));
        let a = if prepare
            || (level == 5 && can_draw && recover(self, options.first().map_or(0, |o| o.0)))
        {
            Action::Draw
        } else if let Some(a) = replenish {
            a
        } else if let Some(a) = response {
            a
        } else if let Some(a) = all {
            a
        } else if let Some(best) = options.first() {
            let similar = options
                .iter()
                .take(6)
                .take_while(|(score, _)| best.0 - score <= i32::from(5 - level) * 18)
                .count();
            options[rng.gen_range(0..similar)].1.action.clone()
        } else if can_draw {
            Action::Draw
        } else {
            Action::Pass
        };
        let digits = a
            .used()
            .iter()
            .map(|c| if rank(c) >= 10 { 2 } else { 1 })
            .sum::<u64>();
        let extra = if speculative && a != Action::Draw {
            720
        } else if matches!(&a,Action::Play{factors,..} if !factors.is_empty()) {
            440
        } else {
            0
        };
        let ms = 550 + digits.min(18) * 125 + extra + rng.gen_range(0..430);
        (a, ms)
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
                (seat == g.turn || h.first().is_some_and(|c| c != "?")).then_some(seat)
            })
            .collect();
        let candidates = public.review_candidates(level);
        let (mistake, comment) = self
            .log
            .get(index)
            .map_or((false, ""), |m| feedback(&g, m, &candidates));
        let estimate = if crate::estimate::supported(&g) {
            "標準ルールのbot対局から、手札枚数や場の数など公開情報をもとに推定した目安です。"
        } else if g.team() {
            "味方2人の手札枚数と手番から推定するチームの勝率です。"
        } else {
            "各席の手札枚数と手番から推定した目安です。"
        };
        let win_rates = g.win_rates();
        let deck = g
            .deck
            .iter()
            .chain(&g.discard)
            .take(g.remaining())
            .cloned()
            .collect();
        Review {
            visible_seats,
            view: g.redact(None, true),
            deck,
            win_rates,
            candidates,
            mistake,
            comment: comment.into(),
            estimate: estimate.into(),
        }
    }

    fn review_candidates(&self, level: u8) -> Vec<Candidate> {
        ranked(self, level.clamp(1, 5))
            .into_iter()
            .take(6)
            .map(|(_, c)| c)
            .collect()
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
            let candidates = position.bot_position().review_candidates(level);
            let (mistake, comment) = feedback(position, record, &candidates);
            let hand = position.hands[position.turn].len();
            let finish = candidates
                .iter()
                .position(|c| c.action.used().len() == hand);
            let options = candidates.len();
            rows.push(crate::DecisionReview {
                index,
                mistake,
                comment: comment.into(),
                options,
                finishing: finish.is_some(),
                suggestion: candidates.into_iter().nth(finish.unwrap_or(0)),
            });
        });
        rows
    }

    pub(crate) fn win_rates(&self) -> Vec<f32> {
        let g = self;
        if !g.finished() && crate::estimate::supported(g) {
            return crate::estimate::rates(g);
        }
        // Fallback for variants without held-out simulation data.
        let mut win_rates = g
            .hands
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if let Some(&winner) = g.rank.first() {
                    return if i == winner { 1.0 } else { 0.0 };
                }
                if g.left.contains(&i) {
                    return 0.0;
                }
                let lead = if i == g.turn && g.field.is_none() {
                    1.4
                } else {
                    1.0
                };
                lead / (h.len() as f32 + 2.0)
            })
            .collect::<Vec<_>>();
        let sum = win_rates.iter().sum::<f32>();
        for v in &mut win_rates {
            *v = 100.0 * *v / sum;
        }
        if self.team() {
            let a = win_rates[0] + win_rates[2];
            let b = win_rates[1] + win_rates[3];
            return vec![a, b, a, b];
        }
        win_rates
    }
}

fn feedback(g: &Game, m: &MoveRecord, candidates: &[Candidate]) -> (bool, &'static str) {
    if m.action == Action::Leave || m.out || m.seat != g.turn {
        return (false, "");
    }
    let hand = g.hands[g.turn].len();
    if candidates.iter().any(|c| c.action.used().len() == hand) {
        return (
            true,
            "今の手札だけで上がれる手がありました。候補の札の並びを確認してください。",
        );
    }
    if m.action == Action::Timeout {
        return (
            true,
            "持ち時間が切れました。次の手番に備えて札を選んでおけます。",
        );
    }
    if m.penalty {
        if let Action::Play { cards, factors, .. } = &m.action {
            if !factors.is_empty() && m.drawn.len() >= 10 && m.action.used().len() == hand {
                return (false,"式は成立せず、手札が増えました。ペナルティで札を補充する戦術を「カマトト」と呼びます。");
            }
            if !factors.is_empty() {
                return (
                    true,
                    "式が成立しませんでした。素因数と指数を確認してみましょう。",
                );
            }
            if cards.len() == hand && hand >= 7 {
                return (
                    false,
                    "全出しは誤宣言になりました。増えた手札から絵札や同じ枚数の切り札を探せます。",
                );
            }
        }
        return (
            true,
            "誤宣言になりました。判定ツールで数の性質を見直せます。",
        );
    }
    if m.action == Action::Pass && g.settings.preset != "classic" && g.settings.official() {
        for c in candidates {
            if matches!(c.value.as_str(), "57" | "X")
                && g.evaluate(g.turn, &c.action)
                    .is_ok_and(|v| v.flags & crate::rules::CLEAR != 0)
            {
                return (
                    true,
                    if c.value == "X" {
                        "ジョーカー1枚でただちに場を流せました。"
                    } else {
                        "57で場を流し、もう一度自分の手番にできました。"
                    },
                );
            }
        }
        if candidates
            .iter()
            .any(|c| strategy::unanswerable(g, &c.action))
        {
            return (
                true,
                "相手が引いても枚数が足りず、返されない候補があります。",
            );
        }
    }
    (false, "")
}

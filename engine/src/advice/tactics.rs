//! Risky plays and counting from public actions. A guess can be wrong.
use super::{ranked, FINISH};
use crate::{cards::rank, Action, Game};
use rand::{seq::SliceRandom, Rng};

// A human all-in may fail. Test only the final digit, the digit sum and
// (at the strongest level) the 1001 check, never primality.
pub(super) fn speculative(g: &Game, level: u8, rng: &mut impl Rng) -> Option<Action> {
    let hand = &g.hands[g.turn];
    if level < 4
        || g.field.is_some()
        || !(7..=14).contains(&hand.len())
        || !super::variants::follows_preset(&g.settings)
        || !matches!(g.settings.preset.as_str(), "standard" | "extended")
        || g.log.iter().any(|r| r.seat == g.turn && r.penalty)
    {
        return None;
    }
    let mut cards = hand.clone();
    for _ in 0..24 {
        cards.shuffle(rng);
        let mut jokers = vec![];
        let mut n = 0_u128;
        for c in &cards {
            let mut r = rank(c);
            if r == 14 {
                r = rng.gen_range(1..=13);
                jokers.push(r);
            }
            n = n * if r >= 10 { 100 } else { 10 } + r as u128;
        }
        if !plausible(n, level) {
            continue;
        }
        return Some(Action::Play {
            cards,
            jokers,
            factors: vec![],
        });
    }
    None
}

pub(super) fn plausible(n: u128, level: u8) -> bool {
    matches!(n % 10, 1 | 3 | 7 | 9)
        && !n.is_multiple_of(3)
        && (level < 5 || [7, 11, 13].iter().all(|k| !(n % 1001).is_multiple_of(*k)))
}

// When a long play is otherwise unanswered, try a human candidate using
// digit count, ordering, small divisors and (at level 5) the 1001 test.
// There is deliberately no call to Game::evaluate or is_prime here.
pub(super) fn challenge(g: &Game, level: u8, rng: &mut impl Rng) -> Option<Action> {
    let field = g.field.as_ref()?;
    let width = field.cards.len();
    let hand = &g.hands[g.turn];
    if level < 4
        || !(5..=17).contains(&width)
        || width > hand.len()
        || g.finished()
        || !super::variants::follows_preset(&g.settings)
        || !matches!(g.settings.preset.as_str(), "standard" | "extended")
        || g.log
            .iter()
            .filter(|r| r.seat == g.turn && r.penalty)
            .count()
            >= 2
        || (level == 4 && !rng.gen_ratio(1, 3))
    {
        return None;
    }
    let bound = field.value.parse::<u128>().ok()?;
    let mut cards = hand.clone();
    for i in 0..36 {
        cards.shuffle(rng);
        if i < 18 {
            // First maximize the number of face cards (minimize in revolution).
            cards.sort_by_key(|c| (rank(c) < 10) ^ g.revolution);
            if i < 8 {
                cards[..width - 1]
                    .sort_by_key(|c| if g.revolution { rank(c) } else { 14 - rank(c) });
            }
        }
        let mut jokers = vec![];
        let mut n = 0u128;
        for c in &cards[..width] {
            let mut r = rank(c);
            if r == 14 {
                r = if g.revolution {
                    rng.gen_range(1..=9)
                } else if i < 18 {
                    13
                } else {
                    rng.gen_range(10..=13)
                };
                jokers.push(r);
            }
            n = n * if r >= 10 { 100 } else { 10 } + r as u128;
        }
        if (if g.revolution { n >= bound } else { n <= bound }) || !plausible(n, level) {
            continue;
        }
        return Some(Action::Play {
            cards: cards[..width].to_vec(),
            jokers,
            factors: vec![],
        });
    }
    None
}

// Kamatoto is a deliberate penalty for replenishment. Consider it only
// against an early, low three/four-card lead with no strong direct answer.
// Consume the whole twelve-card hand in the submitted expression. The
// server judges it and applies the ordinary penalty without special cases.
pub(super) fn replenish(g: &Game, level: u8, best: i32) -> Option<Action> {
    let f = g.field.as_ref()?;
    let hand = &g.hands[g.turn];
    let width = f.cards.len();
    if level < 5
        || best >= 830
        || hand.len() != 12
        || !g.drew
        || g.remaining() < 12
        || g.revolution
        || !(3..=4).contains(&width)
        || f.value.len() >= width * 2
        || !matches!(g.settings.preset.as_str(), "standard" | "extended")
        || !super::variants::follows_preset(&g.settings)
        || g.hands.len() != 2
        || g.hands[f.seat].len() < 6
        || hand.iter().filter(|c| rank(c) > 9).count() > 3
        || g.log
            .iter()
            .any(|m| m.seat == g.turn && matches!(m.action, Action::Play { .. }))
    {
        return None;
    }
    let mut rest = hand.clone();
    rest.sort_by_key(|c| std::cmp::Reverse(rank(c)));
    let cards: Vec<_> = rest.drain(..width).collect();
    let numeric = cards.iter().fold(0u64, |n, c| {
        let r = rank(c).min(13);
        n * if r < 10 { 10 } else { 100 } + r as u64
    });
    let jokers = vec![13; hand.iter().filter(|c| *c == "X").count()];
    let action = Action::Play {
        cards,
        jokers,
        factors: vec![crate::Factor {
            cards: rest,
            exponent: vec![],
        }],
    };
    (numeric > f.value.parse().ok()?).then_some(action)
}

// The front of the FIFO can be reconstructed only once the public discards
// cover every card still available to draw. Until then the next card is
// unknown. The contents of g.deck and non-public draw records are never read.
pub(super) fn recycled(g: &Game) -> Option<String> {
    let remaining = g.remaining();
    if remaining == 0 || g.settings.refill != "fifo" {
        return None;
    }
    let mut pile = vec![];
    let mut discard = vec![];
    for row in &g.log {
        if let Action::Play { cards, factors, .. } = &row.action {
            if !row.penalty {
                pile.extend(cards);
                for f in factors {
                    discard.extend(&f.cards);
                    discard.extend(&f.exponent);
                }
            }
        }
        if row.clear {
            discard.append(&mut pile);
        }
    }
    let index = discard.len().checked_sub(remaining)?;
    Some(discard[index].clone())
}

pub(super) fn recover(g: &Game, current: i32) -> bool {
    if current >= FINISH
        || !matches!(g.settings.preset.as_str(), "standard" | "extended")
        || !super::variants::follows_preset(&g.settings)
    {
        return false;
    }
    let Some(next) = recycled(g) else {
        return false;
    };
    let mut after = g.bot_position();
    after.hands[after.turn].push(next);
    after.deck.pop_front();
    after.drew = true;
    ranked(&after, 5)
        .first()
        .is_some_and(|(score, _)| *score >= current + 660)
}

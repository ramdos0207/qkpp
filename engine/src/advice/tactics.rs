//! Extra declarations and public FIFO information for the prime policy.
use crate::{cards::rank, Action, Game};

// Kamatoto is a deliberate penalty for replenishment. Consider it only
// against an early, low three/four-card lead with no strong direct answer.
// Consume the whole twelve-card hand in the submitted expression. The
// server judges it and applies the ordinary penalty without special cases.
pub(crate) fn replenish(g: &Game, level: u8, best: i32) -> Option<Action> {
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
pub(crate) fn recycled(g: &Game) -> Option<String> {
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

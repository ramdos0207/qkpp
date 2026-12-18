use crate::{Action, Game};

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

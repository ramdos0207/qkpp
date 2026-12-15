//! Choosing a spare card for an optional gift or discard. The actual
//! recipient and available operations come from the acting seat's view.

use super::param;
use crate::{
    advice::{strategy::playable_alone, FINISH},
    cards::rank,
    Action, Candidate, Game, SystemRule,
};

pub(in crate::advice) fn choose(g: &Game, best: Option<&(i32, Candidate)>) -> Option<Action> {
    if best.is_some_and(|(score, c)| *score >= FINISH || !c.line.is_empty()) {
        return None;
    }
    let (recipient, discard) = g.extra_options();
    if recipient.is_none() && !discard {
        return None;
    }
    let hand = &g.hands[g.turn];
    let mut reserved = best.map(|(_, c)| c.action.used()).unwrap_or_default();
    let finishing = reserved.len() + 1 == hand.len();
    if hand.len() <= reserved.len() {
        return None;
    }
    let teammate = recipient.is_some_and(|seat| g.team() && seat % 2 == g.turn % 2);
    if teammate && !discard && !finishing {
        return None;
    }
    let mut copies = [0u16; 15];
    let mut spare = Vec::new();
    for c in hand {
        if let Some(i) = reserved.iter().position(|&held| held == c) {
            reserved.swap_remove(i);
        } else {
            copies[rank(c) as usize] += 1;
            spare.push(c);
        }
    }
    let s = &g.settings;
    let origin = match param(s, "pairRank") {
        Some(1) => 1,
        Some(2) => 2,
        _ => 3,
    };
    let cuts = if s.has_rule(SystemRule::Cut8) {
        param(s, "cutRanks").unwrap_or(128)
    } else {
        0
    };
    let priority = |card: &String| -> u8 {
        let r = rank(card);
        if r == 14 {
            return 50;
        }
        if s.is_classic() {
            let power = (r + 13 - origin) % 13;
            let strength = if g.revolution { 12 - power } else { power };
            let cut = cuts & (1 << (r - 1)) != 0;
            let spade = card == "3s" && s.has_rule(SystemRule::Spade3);
            return strength + u8::from(cut || spade) * 20 + u8::from(copies[r as usize] > 1) * 12;
        }
        if s.has_rule(SystemRule::NumberKind) {
            // Even ranks that are hard to shed in prime play can be
            // valuable singles in semiprime and composite games.
            return match (playable_alone(g, r), r) {
                (false, 4 | 6 | 8 | 10 | 12) => 0,
                (false, _) => 1,
                (true, 10..=13) => 13,
                (true, _) => 5,
            };
        }
        if g.revolution {
            14 - r
        } else {
            r
        }
    };
    let card = spare.into_iter().min_by_key(|c| priority(c))?;
    // Discarding is preferable to handing an opponent a trump or
    // increasing a teammate's hand. Keep a unique trump when possible.
    let valuable = priority(card) >= 11;
    if valuable && !discard && !finishing && !teammate {
        return None;
    }
    let cards = vec![card.clone()];
    if discard && (recipient.is_none() || teammate || valuable) {
        Some(Action::Discard { cards })
    } else {
        Some(Action::Give { cards })
    }
}

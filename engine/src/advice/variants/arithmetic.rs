//! Short arithmetic and comparisons for explicitly chosen bases and number
//! classes. No primality or factor oracle is used to generate wildcard values.

use super::{named_number, param};
use crate::{
    cards::{assemble, rank},
    Action, Game, SystemRule,
};

const PRIMES: [u32; 25] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
];

// For instance, a beginner can make 3X = 3×11 in a semiprime game
// and 4X = 57 (X = A) in base 14. Try the short tables with the
// selected base before resorting to single cards or playing X alone.
pub(in crate::advice) fn recipes(g: &Game, level: u8) -> Vec<Action> {
    let s = &g.settings;
    let hand = &g.hands[g.turn];
    let override_numbers = s
        .modules
        .iter()
        .any(|m| m.replaces == Some(SystemRule::NumberKind));
    if s.base == 10 && !override_numbers && s.allow == ["prime"] {
        return vec![];
    }
    let override_mask = if override_numbers {
        param(s, "partNumbers").unwrap_or(0)
    } else {
        0
    };
    let allowed =
        |kind: &str, mask: i32| s.allow.iter().any(|k| k == kind) || override_mask & mask != 0;
    let mut out = Vec::new();
    if s.base != 10 {
        if s.has_rule(SystemRule::Cut57) {
            named_number(g, 57, &mut out);
        }
        if s.has_rule(SystemRule::Revolution1729) {
            named_number(g, 1729, &mut out);
        }
        if s.has_rule(SystemRule::Factors) {
            // A single rank represents a value unchanged in every base.
            for expression in [
                "4=2^2", "6=2*3", "8=2^3", "T=2*5", "Q=2*2*3", "9=3^2", "Q=2^2*3",
            ] {
                if let Some(a) = assemble(hand, expression) {
                    out.push(a)
                }
            }
        }
    }
    if hand.len() < 2 || !hand.iter().any(|c| c == "X") && !override_numbers {
        return out;
    }
    let mut table = Vec::new();
    if allowed("prime", 1) && s.base != 10 {
        for p in PRIMES {
            named_number(g, p, &mut table);
        }
    }
    if allowed("semiprime", 2) {
        let count = match level {
            1 => 8,
            2 => 11,
            3 => 13,
            4 => 16,
            _ => 20,
        };
        for (i, &p) in PRIMES[..count].iter().enumerate() {
            for &q in &PRIMES[i..count] {
                named_number(g, p * q, &mut table);
            }
        }
    }
    if allowed("composite", 4) {
        for p in 2..=13 {
            for q in p..=13 {
                named_number(g, p * q, &mut table);
            }
        }
    }
    let limit = match level {
        1 => 2,
        2 | 3 => 3,
        _ => 4,
    };
    out.extend(
        table
            .into_iter()
            .filter(|a| (2..=limit).contains(&super::width(a))),
    );
    out
}

fn scale(value: u32, base: u32) -> u32 {
    let mut n = base;
    while n <= value {
        n *= base;
    }
    n
}

// When the only restriction on numbers is their order, the strongest
// response may begin with 9 ahead of K. First optimize the digit count,
// then compare a||b and b||a in the configured base. For a reversed table,
// a trailing joker may be zero whereas the leading card cannot be.
pub(in crate::advice) fn ordered(g: &Game) -> Vec<Action> {
    let Some(field) = &g.field else { return vec![] };
    let hand = &g.hands[g.turn];
    let n = field.cards.len();
    if !g.settings.has_rule(SystemRule::NumberOrder) || n < 2 || n > hand.len() || n > 128 {
        return vec![];
    }
    let mut out = Vec::new();
    let base = g.settings.base;
    for low in [g.revolution, !g.revolution] {
        let value = |c: &String| match rank(c) {
            14 if low => 0,
            14 => 13,
            n => u32::from(n),
        };
        let mut cards = hand.clone();
        cards.sort_by_cached_key(|c| {
            let r = value(c);
            (scale(r, base), r)
        });
        if !low {
            cards.reverse();
        }
        cards.truncate(n);
        cards.sort_by(|a, b| {
            let a = value(a);
            let b = value(b);
            let order = (a * scale(b, base) + b).cmp(&(b * scale(a, base) + a));
            if low {
                order
            } else {
                order.reverse()
            }
        });
        let count = cards.iter().filter(|c| *c == "X").count();
        let mut push = |cards: Vec<String>, jokers: Vec<u8>| {
            out.push(Action::Play {
                cards,
                jokers,
                factors: vec![],
            })
        };
        if low && count > 0 {
            let mut declarations = vec![0; count];
            declarations[0] = 1;
            push(cards.clone(), declarations);
            if count < n {
                cards[..=count].rotate_right(1);
                push(cards, vec![0; count]);
            }
        } else {
            push(cards, vec![13; count]);
        }
    }
    out
}

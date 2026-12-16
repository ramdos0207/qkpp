pub(super) mod arithmetic;

pub(super) mod score;

use crate::{
    cards::{assemble, letter, number, rank, suit},
    Action, Game, Settings,
};
use num_traits::Zero;
use std::collections::HashSet;

pub(super) fn follows_preset(s: &Settings) -> bool {
    s.official()
}
pub(super) fn prime_playbook(s: &Settings) -> bool {
    !s.is_classic()
        && s.base == 10
        && s.allow == ["prime"]
        && s.factors
        && s.cut57
        && s.revolution1729
}

fn width(action: &Action) -> usize {
    match action {
        Action::Play { cards, .. } => cards.len(),
        _ => 0,
    }
}

fn raw_play(cards: &[String]) -> Action {
    Action::Play {
        cards: cards.to_vec(),
        jokers: vec![],
        factors: vec![],
    }
}

fn declare(s: &Settings, revolution: bool, a: &mut Action) {
    let Action::Play {
        cards,
        factors,
        jokers,
    } = a
    else {
        return;
    };
    if !factors.is_empty() {
        return;
    }
    if s.is_classic() || cards.len() == 1 {
        jokers.clear();
    } else {
        // suggestIndices gives us physical positions, not X declarations.
        let count = cards.iter().filter(|c| *c == "X").count();
        jokers.resize(count, if revolution { 1 } else { 13 });
    }
}

// Express a named special in the selected base. Try both individual digits
// and grouping adjacent digits into a face, e.g. 1,2,1,3 and Q,K.
fn named_number(g: &Game, value: u32, actions: &mut Vec<Action>) {
    let base = g.settings.base;
    let digits = num_bigint::BigUint::from(value).to_radix_be(base);
    if digits.iter().any(|&d| d > 13) {
        return;
    }
    for join in [false, true] {
        let mut letters = String::new();
        let mut i = 0;
        while i < digits.len() {
            let mut n = u32::from(digits[i]);
            i += 1;
            if join && n > 0 {
                while i < digits.len() && n * base + u32::from(digits[i]) <= 13 {
                    n = n * base + u32::from(digits[i]);
                    i += 1;
                }
            }
            letters.push(letter(n as u8));
        }
        if join && letters.len() == digits.len() {
            continue;
        }
        if let Some(a) = assemble(&g.hands[g.turn], &letters) {
            actions.push(a);
        }
    }
}

// These templates are used only when no module overrides the actual
// effects. A displayed "57" must still mean fifty-seven in the chosen base.
pub(super) fn cuts(g: &Game) -> Vec<Action> {
    let mut out = Vec::new();
    if g.settings.cut57 {
        arithmetic::special(g, 57, &mut out);
        out.dedup();
    }
    if !g.settings.is_classic() {
        out.extend(assemble(&g.hands[g.turn], "X"));
    }
    out
}

pub(super) fn extend_endings(g: &Game, out: &mut Vec<Action>) {
    if g.settings.is_classic() {
        return;
    }
    if g.settings.base != 10 {
        out.extend(configured(g));
    }
    if crate::rules::classification(&g.settings).1 {
        out.retain(|a| cheap_semiprime(a, &g.settings));
    }
}

fn configured(g: &Game) -> Vec<Action> {
    let s = &g.settings;
    let mut out = Vec::new();
    if !s.is_classic() {
        if s.cut57 {
            arithmetic::special(g, 57, &mut out);
        }
        if s.revolution1729 {
            arithmetic::special(g, 1729, &mut out);
        }
    }
    out
}

// Do not turn the judge into an oracle for finding unknown large primes.
// An obvious multiple, on the other hand, is a plausible special or an
// all-card composite under house rules even for a beginner.
fn obvious(g: &Game, cards: &[String]) -> bool {
    let s = &g.settings;
    if s.is_classic() || cards.len() <= 2 {
        return true;
    }
    let values = [if g.revolution { 1 } else { 13 }; 128];
    number(cards, &mut values.as_slice(), s.base)
        .is_ok_and(|n| [2u8, 3, 5, 7, 11, 13].iter().any(|&p| (&n % p).is_zero()))
}

// A small divisor lets the judge classify a semiprime without searching
// for factors. Do not spend the bot's turn attempting hard factorizations
// of large, otherwise arbitrary numbers supplied by the deck or a module.
fn cheap_semiprime(a: &Action, s: &Settings) -> bool {
    let Action::Play {
        cards,
        jokers,
        factors,
    } = a
    else {
        return false;
    };
    if cards.len() <= 6 || !factors.is_empty() {
        return true;
    }
    number(cards, &mut jokers.as_slice(), s.base)
        .is_ok_and(|n| n.bits() <= 36 || [2u8, 3, 5, 7, 11, 13].iter().any(|&p| (&n % p).is_zero()))
}

fn proposals(g: &Game, _level: u8) -> Vec<Action> {
    let hand = &g.hands[g.turn];
    let size = hand.len().min(128);
    if size == 0 {
        return Vec::new();
    }
    let mut widths = Vec::new();
    if let Some(field) = &g.field {
        widths.extend([
            field.cards.len(),
            field.cards.len() + 1,
            field.cards.len().saturating_sub(1),
        ]);
    }
    widths.extend([size, size.saturating_sub(1)]);
    widths.extend((2..=size.min(12)).rev());
    let mut unique = HashSet::new();
    widths.retain(|&w| (1..=size).contains(&w) && unique.insert(w));
    let mut asc = hand.to_vec();
    asc.sort_by_key(|c| rank(c));
    let mut desc = asc.clone();
    desc.reverse();
    let mut out = Vec::new();
    // First cover each width, then try different orders. Try a few familiar
    // two-/three-card plays as well even on tables without NumberKind.
    for ordered in [hand, &asc, &desc] {
        for &n in &widths {
            if obvious(g, &ordered[..n]) {
                out.push(raw_play(&ordered[..n]));
            }
        }
    }
    out
}

fn singles(g: &Game) -> Vec<Action> {
    let mut hand = g.hands[g.turn].iter().collect::<Vec<_>>();
    let first = g.field.as_ref().and_then(|f| f.cards.first());
    hand.sort_by_cached_key(|c| {
        let r = rank(c);
        let priority = match first {
            Some(f) if rank(f) == 14 && r == 3 => 0,
            Some(f) if rank(f) == r || suit(f) != 0 && suit(f) == suit(c) => 1,
            _ if r == 14 => 2,
            _ if r == 8 && g.settings.is_classic() => 3,
            _ if matches!(r, 2 | 3 | 5 | 7 | 11 | 13) => 4,
            _ => 5,
        };
        (priority, std::cmp::Reverse(r))
    });
    hand.into_iter()
        .map(|c| raw_play(std::slice::from_ref(c)))
        .collect()
}

pub(super) fn shortlist(g: &Game, level: u8, known: Vec<Action>) -> Vec<Action> {
    let s = &g.settings;
    let hand = &g.hands[g.turn];
    let classic = s.is_classic();
    let target = g.field.as_ref().map_or(0, |f| f.cards.len());
    if !classic && s.base == 10 && s.allow == ["prime"] {
        return known;
    }
    let mut complete = known
        .iter()
        .filter(|a| a.used().len() == hand.len())
        .cloned()
        .collect::<Vec<_>>();
    let probe = if classic { vec![] } else { proposals(g, level) };
    complete.extend(probe.iter().filter(|a| width(a) == hand.len()).cloned());
    let mut hints = configured(g);
    let sort = |list: &mut Vec<Action>| {
        list.sort_by_cached_key(|a| {
            let w = width(a);
            (target != 0 && target != w, std::cmp::Reverse(w))
        })
    };
    sort(&mut hints);
    let mut buckets = [complete, hints, known, singles(g), probe].map(Vec::into_iter);
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let cap = 1200;
    let semi = !classic && crate::rules::classification(s).1;
    while results.len() < cap {
        let before = results.len();
        for bucket in &mut buckets {
            for mut a in bucket.by_ref() {
                let w = width(&a);
                if w == 0 || w > 128 || target > 0 && target != w {
                    continue;
                }
                declare(s, g.revolution, &mut a);
                if seen.insert(a.clone()) && (!semi || cheap_semiprime(&a, s)) {
                    results.push(a);
                    break;
                }
            }
            if results.len() == cap {
                break;
            }
        }
        if before == results.len() {
            break;
        }
    }
    results
}

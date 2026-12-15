//! Candidate generation for non-standard tables. A named rule can change
//! the required width, the meaning of X, the order, or all three at once.
//! These are hypotheses from the public settings and the player's cards.
//! Only Game::evaluate can admit or score one of them.
pub(super) mod arithmetic;
mod arrange;
pub(super) mod score;
pub(super) mod transfer;

use crate::{
    cards::{assemble, letter, number, rank, suit},
    Action, Game, Settings, SystemRule,
};
use num_traits::Zero;
use std::collections::HashSet;

// Keep the original cap on complete passes through a guest's rules. Use a
// deterministic limit rather than a timer so browser replays are repeatable.
const GUEST_LIMIT: usize = 28;

// Explicit rule lists always make a table unrated. An unchanged collection
// of official parts can still use the same repertoire, tactics and review.
// This check never determines eligibility for a ranked game.
pub(super) fn follows_preset(s: &Settings) -> bool {
    if !s.modules.is_empty() {
        return false;
    }
    if s.system_rules.is_none() {
        return s.official();
    }
    let preset = Settings::preset(&s.preset);
    if s.applicable_mask() != preset.applicable_mask() {
        return false;
    }
    let mut implicit = s.clone();
    implicit.system_rules = None;
    // In an explicit list the mask above takes precedence over the
    // old UI switches, even for archived settings with stale switches.
    implicit.factors = preset.factors;
    implicit.cut57 = preset.cut57;
    implicit.revolution1729 = preset.revolution1729;
    implicit.lock_pass = preset.lock_pass;
    implicit == preset
}

pub(super) fn prime_playbook(s: &Settings) -> bool {
    use SystemRule::*;
    s.modules.is_empty()
        && !s.is_classic()
        && s.base == 10
        && s.allow == ["prime"]
        && [
            SameCount,
            JokerCut,
            NumberOrder,
            NumberKind,
            Factors,
            Cut57,
            Revolution1729,
        ]
        .into_iter()
        .all(|id| s.has_rule(id))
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
    if s.is_classic() || s.is_raw() || cards.len() == 1 {
        jokers.clear();
    } else {
        // suggestIndices gives us physical positions, not X declarations.
        let count = cards.iter().filter(|c| *c == "X").count();
        jokers.resize(count, if revolution { 1 } else { 13 });
    }
}

fn param(s: &Settings, name: &str) -> Option<i32> {
    s.params.get(name).copied().or_else(|| {
        s.modules
            .iter()
            .flat_map(|m| m.params.iter())
            .find(|p| p.key == name)
            .map(|p| p.default)
    })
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
    if g.settings.has_rule(SystemRule::Cut57) {
        arithmetic::special(g, 57, &mut out);
        out.dedup();
    }
    if g.settings.has_rule(SystemRule::JokerCut) {
        out.extend(assemble(&g.hands[g.turn], "X"));
    }
    out
}

pub(super) fn extend_endings(g: &Game, out: &mut Vec<Action>) {
    if g.settings.is_classic() {
        return;
    }
    if g.settings.base != 10 || !g.settings.has_rule(SystemRule::NumberKind) {
        out.extend(configured(g));
    }
    if crate::rules::classification(&g.settings).1 {
        out.retain(|a| cheap_semiprime(a, &g.settings));
    }
}

fn configured(g: &Game) -> Vec<Action> {
    let s = &g.settings;
    let hand = &g.hands[g.turn];
    let mut out = Vec::new();
    for m in &s.modules {
        if !m.params.iter().any(|p| p.kind == "list" && p.key != "deck") {
            continue;
        }
        let (_, lists) = s.arguments(m);
        for (p, values) in m.params.iter().zip(lists) {
            // Settings lists are public hints, not authoritative instructions.
            if p.kind == "list" && p.key != "deck" && values.len() <= 128 {
                let pattern = values.into_iter().map(letter).collect::<String>();
                if let Some(a) = assemble(hand, &pattern) {
                    out.push(a);
                }
            }
        }
    }
    if !s.is_classic() {
        // Small multiples such as 37 × 12 = 444 can supply a useful X
        // declaration even when the usual prime repertoire cannot.
        if let Some(divisor) = param(s, "specialDivisor").filter(|&n| n >= 2) {
            for factor in 1..=27 {
                if let Some(value) = (divisor as u32).checked_mul(factor) {
                    named_number(g, value, &mut out);
                }
            }
        }
        for name in ["cutNumber", "revolutionNumber"] {
            if let Some(n) = param(s, name).filter(|&n| n > 0) {
                arithmetic::special(g, n as u32, &mut out);
            }
        }
        if s.has_rule(SystemRule::Cut57) {
            arithmetic::special(g, 57, &mut out);
        }
        if s.has_rule(SystemRule::Revolution1729) {
            arithmetic::special(g, 1729, &mut out);
        }
        if s.has_rule(SystemRule::Factors) && !s.has_rule(SystemRule::NumberKind) {
            for pattern in ["4=2^2", "6=2*3", "8=2^3", "T=2*5", "Q=2*2*3", "9=3^2"] {
                if let Some(a) = assemble(hand, pattern) {
                    out.push(a);
                }
            }
        }
    }
    out
}

// Do not turn the judge into an oracle for finding unknown large primes.
// An obvious multiple, on the other hand, is a plausible special or an
// all-card composite under house rules even for a beginner.
fn obvious(g: &Game, cards: &[String]) -> bool {
    let s = &g.settings;
    if s.is_classic() || !s.has_rule(SystemRule::NumberKind) || cards.len() <= 2 {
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
    if cards.len() <= 6 || !factors.is_empty() || s.is_raw() && cards.iter().any(|c| c == "X") {
        return true;
    }
    number(cards, &mut jokers.as_slice(), s.base)
        .is_ok_and(|n| n.bits() <= 36 || [2u8, 3, 5, 7, 11, 13].iter().any(|&p| (&n % p).is_zero()))
}

fn proposals(g: &Game, level: u8) -> Vec<Action> {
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
    if let Some(k) = param(&g.settings, "maxCards") {
        widths.push(k.max(0) as usize);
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
    if !g.settings.is_classic() && !g.settings.has_rule(SystemRule::NumberKind) {
        for pattern in ["QK", "57", "A729", "KKJ", "KJQJ"] {
            if level == 1 && matches!(pattern, "KKJ" | "KJQJ") {
                continue;
            }
            if let Some(action) = assemble(hand, pattern) {
                out.push(action);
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

pub(super) fn shortlist(g: &Game, level: u8, mut known: Vec<Action>) -> Vec<Action> {
    let s = &g.settings;
    let hand = &g.hands[g.turn];
    let custom = !s.modules.is_empty();
    let classic = s.is_classic();
    let target = g.field.as_ref().map_or(0, |f| f.cards.len());
    if !custom
        && !classic
        && s.base == 10
        && s.has_rule(SystemRule::NumberKind)
        && s.allow == ["prime"]
    {
        return known;
    }
    let mut extra = if classic {
        arrange::runs(g)
    } else {
        Vec::new()
    };
    if custom || !s.has_rule(SystemRule::NumberKind) && !classic {
        extra.extend(arrange::groups(g));
    }
    let mut complete = known
        .iter()
        .chain(&extra)
        .filter(|a| a.used().len() == hand.len())
        .cloned()
        .collect::<Vec<_>>();
    let mut directions = Vec::new();
    if custom {
        arrange::prioritize(g, &mut known);
        arrange::prioritize(g, &mut extra);
        directions = arrange::neighbors(g, &known);
    }
    let suits = if custom && target > 0 {
        arrange::replies(g, &known)
    } else {
        vec![]
    };
    let probe = if custom || !classic {
        proposals(g, level)
    } else {
        vec![]
    };
    complete.extend(probe.iter().filter(|a| width(a) == hand.len()).cloned());
    let mut hints = configured(g);
    let suggested = if custom {
        crate::rules::suggestions(g)
    } else {
        Vec::new()
    };
    let sort = |list: &mut Vec<Action>| {
        list.sort_by_cached_key(|a| {
            let w = width(a);
            (target != 0 && target != w, std::cmp::Reverse(w))
        })
    };
    sort(&mut hints);
    // Feed the bounded evaluator in rounds. A long list of suggestions,
    // or many permutations of a single high prime, cannot starve every
    // singleton or an exact-width reply under a narrow house rule.
    let mut buckets = [
        suggested,
        complete,
        hints,
        suits,
        known,
        directions,
        singles(g),
        extra,
        probe,
    ]
    .map(Vec::into_iter);
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let cap = if custom { GUEST_LIMIT } else { 1200 };
    let semi = !classic && crate::rules::classification(s).1;
    while results.len() < cap {
        let before = results.len();
        for (i, bucket) in buckets.iter_mut().enumerate() {
            // Preserve the full eight suggestions of a single module.
            // With several modules, additional suggestions share rounds
            // with ordinary plays rather than exhausting all 28 slots.
            let mut quota = if before == 0 && i == 0 { 8 } else { 1 };
            for mut a in bucket.by_ref() {
                let w = width(&a);
                if w == 0
                    || w > 128
                    || !custom && target > 0 && s.has_rule(SystemRule::SameCount) && target != w
                {
                    continue;
                }
                declare(s, g.revolution, &mut a);
                if seen.insert(a.clone()) && (!semi || cheap_semiprime(&a, s)) {
                    results.push(a);
                    quota -= 1;
                    if quota == 0 || results.len() == cap {
                        break;
                    }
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

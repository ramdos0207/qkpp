//! Finite recall for each skill level. The long sequences are generated
//! independently of any hand by the repertoire example.
use crate::{
    cards::{assemble, rank, suit},
    Action, Game, SystemRule,
};
use std::sync::OnceLock;

const TRUMPS: &str = "KKJ KQK KJQJ KJTK KTQJ KKQKJ KKQTJ KKJTJ KQKKJ KQKQJ KQKJK KQKTJ KQQKJ
KKKKTJ KKKQQJ KKKTJK KKKTTJ KKQQQJ KKQQTJ KKQJJJ KKQTJJ
KKKKQTJ KKKQQQJ KKKQQJJ KKKQQTK KKKQTJK KKKJQQJ KKKJJJJ KKKJTQJ
KKKKQQTJ KKKKJJQJ KKKKJTJJ KKKQKQTJ KKKQKTTJ KKKQQTJK KKKQJTQJ KKKQTQTJ
KKKKQJJQJ KKKKQTQTJ KKKKJQTJJ KKKKJTQTJ KKKKTJTQJ KKKKTTQQJ KKKQKJQJJ KKKQKTQTJ";

pub(super) struct Pattern {
    pub(super) text: String,
    pub(super) level: u8,
    pub(super) value: u128,
}

pub(super) fn book() -> &'static [Pattern] {
    static BOOK: OnceLock<Vec<Pattern>> = OnceLock::new();
    BOOK.get_or_init(|| {
        fn expand(prefix: &mut String, n: u64, book: &mut Vec<Pattern>) {
            let len = prefix.len();
            if qk_math::prime_u64(n) {
                // Approximate finite recall. A stable subset of long three-
                // and four-card patterns is retained at each level.
                let level = match (len, n) {
                    (_, 0..=99) | (1..=2, 100..=999) => 1,
                    (1..=2, _) | (_, 100..=299) => 2,
                    (_, 300..=999) => {
                        if n % 5 != 1 {
                            2
                        } else {
                            3
                        }
                    }
                    (3, _) if n % 4 == 1 => 3,
                    (3, _) => 4,
                    (4, _) if n % 11 == 1 => 3,
                    (4, _) if n % 7 < 3 => 4,
                    _ => 5,
                };
                book.push(Pattern {
                    text: prefix.clone(),
                    level,
                    value: n as u128,
                });
            }
            if len >= 4 {
                return;
            }
            for r in (1..=13).rev() {
                prefix.push(crate::cards::letter(r));
                expand(prefix, n * if r >= 10 { 100 } else { 10 } + r as u64, book);
                prefix.pop();
            }
        }
        let mut patterns = vec![];
        expand(&mut String::new(), 0, &mut patterns);
        // Generated without seeing any deal. Only the stored permutations
        // can be recalled: we never ask a primality oracle to permute a hand.
        for row in include_str!("repertoire.txt").lines() {
            let mut entries = row.split_whitespace();
            let level = entries.next().unwrap().parse().unwrap();
            for text in entries {
                let value = text.as_bytes().iter().fold(0u128, |n, c| {
                    let r = b"0A23456789TJQK".iter().position(|r| r == c).unwrap() as u128;
                    n * if r < 10 { 10 } else { 100 } + r
                });
                patterns.push(Pattern {
                    text: text.to_string(),
                    level,
                    value,
                });
            }
        }
        patterns.sort_by_key(|p| (p.level, p.text.len(), p.value));
        patterns
    })
}

fn classic_moves(hand: &[String], target: usize) -> Vec<Action> {
    let mut moves = vec![];
    let mut add = |cards: Vec<String>| {
        moves.push(Action::Play {
            cards,
            jokers: vec![],
            factors: vec![],
        })
    };
    let jokers = hand
        .iter()
        .filter(|c| *c == "X")
        .take(128)
        .cloned()
        .collect::<Vec<_>>();
    for k in 1..=14 {
        let mut group = hand
            .iter()
            .filter(|c| rank(c) == k)
            .take(128)
            .cloned()
            .collect::<Vec<_>>();
        if group.is_empty() {
            continue;
        }
        if k != 14 {
            group.extend(jokers.iter().take(128 - group.len()).cloned());
        }
        for i in 1..=group.len().min(32) {
            add(group[..i].to_vec());
        }
        // Repeated custom decks may contain far more than four copies.
        // Always try the entire group and the exact field width, without
        // enumerating every large subset.
        if group.len() > 32 {
            if (33..group.len()).contains(&target) {
                add(group[..target].to_vec());
            }
            add(group);
        }
        if k == 3 && hand.iter().any(|c| c == "3s") {
            add(vec!["3s".into()]);
        }
    }
    for s in 1..=4 {
        for start in 0..11 {
            let mut run = vec![];
            let mut left = jokers.iter();
            for i in start..13 {
                if let Some(card) = hand
                    .iter()
                    .find(|c| suit(c) == s && (rank(c) + 10) % 13 == i)
                    .or_else(|| left.next())
                {
                    run.push(card.clone());
                    if run.len() >= 3 {
                        add(run.clone());
                    }
                } else {
                    break;
                }
            }
        }
    }
    moves
}

fn alternatives(hand: &[String], limit: usize) -> Vec<Action> {
    fn visit(hand: &[String], prefix: &mut Vec<String>, out: &mut Vec<Action>, limit: usize) {
        if !prefix.is_empty() {
            out.push(Action::Play {
                cards: prefix.clone(),
                jokers: vec![],
                factors: vec![],
            });
        }
        if prefix.len() == limit {
            return;
        }
        for (i, c) in hand.iter().enumerate() {
            if c == "X" || (i > 0 && rank(&hand[i - 1]) == rank(c)) {
                continue;
            }
            let mut rest = hand.to_vec();
            rest.remove(i);
            prefix.push(c.clone());
            visit(&rest, prefix, out, limit);
            prefix.pop();
        }
    }
    let mut h = hand.to_vec();
    h.sort();
    let mut counts = [0; 15];
    h.retain(|c| {
        let index = rank(c) as usize;
        counts[index] += 1;
        counts[index] <= limit
    });
    let mut moves = vec![];
    if hand.iter().any(|c| c == "X") {
        moves.push(assemble(hand, "X").unwrap());
    }
    visit(&h, &mut vec![], &mut moves, limit);
    moves
}

/// Include the two named exceptions and elementary factor declarations,
/// but leave the extra three-card combinations for more advanced review.
pub(super) fn introductory(action: &Action) -> bool {
    let Action::Play { cards, factors, .. } = action else {
        return false;
    };
    cards.len() <= 2 || cards.len() == 4 && factors.is_empty()
}

pub(super) fn recall(g: &Game, level: u8, field: Option<&crate::Field>) -> Vec<Action> {
    recall_matching(g, level, field, false)
}

/// Search the same repertoire for the final move of a review variation.
/// The size check precedes assembly, especially for short leftover hands.
pub(super) fn endings(g: &Game, level: u8) -> Vec<Action> {
    let n = g.hands[g.turn].len();
    let mut moves = recall_matching(g, level, None, true);
    if !super::variants::follows_preset(&g.settings) {
        super::variants::extend_endings(g, &mut moves);
    }
    let simple = level == 1
        && !g.settings.is_classic()
        && g.settings.has_rule(SystemRule::NumberKind)
        && g.settings.base == 10;
    moves.retain(|a| a.used().len() == n && (!simple || introductory(a)));
    moves
}

fn recall_matching(g: &Game, level: u8, field: Option<&crate::Field>, whole: bool) -> Vec<Action> {
    let hand = &g.hands[g.turn];
    if g.settings.is_classic() {
        return classic_moves(hand, g.field.as_ref().map_or(0, |f| f.cards.len()));
    }
    if !g.settings.has_rule(SystemRule::NumberKind) {
        return unrestricted(g, hand);
    }
    let mut moves = super::variants::arithmetic::recipes(g, level);
    if g.settings.base != 10 {
        moves.extend(alternatives(hand, if level > 1 { 3 } else { 2 }));
        return moves;
    }
    let mut available = [0_u16; 15];
    for c in hand {
        available[rank(c) as usize] += 1;
    }
    let mut offer = |pattern: &str| {
        if pattern.contains('=')
            && !g.settings.has_rule(SystemRule::Factors)
            && g.settings.modules.is_empty()
        {
            return;
        }
        if whole && pattern.bytes().filter(u8::is_ascii_alphanumeric).count() != hand.len() {
            return;
        }
        let used = pattern.split('=').next().unwrap().len();
        if field.is_some_and(|f| f.cards.len() != used) {
            return;
        }
        if let Some(action) = assemble(hand, pattern) {
            moves.push(action);
        }
    };
    for pattern in [
        "X", "57", "A729", "4=2^2", "6=2*3", "8=2^3", "T=2*5", "Q=2*2*3", "QK", "QTA", "QT7",
        "QT9", "88A", "883", "887",
    ] {
        offer(pattern)
    }
    if level >= 2 {
        for pattern in [
            "9=3^2",
            "Q=2^2*3",
            "A6=2^4",
            "A4=2*7",
            "25=5^2",
            "57=3*A9",
            "A729=7*K*A9",
            "KKJ",
            "KJQJ",
        ] {
            offer(pattern)
        }
    }
    if level >= 3 {
        for pattern in "4=2^2 8=2*2*2 A4=2*7 A5=3*5 A6=2^4 A8=2*3^2 2A=3*7 25=5^2 27=3^3 32=2^5 35=5*7 49=7^2 64=2^6 8A=3^4 A28=2^7 256=2^8 5A2=2^9 32768=2^A5 2T=2*3*5*7".split_whitespace(){offer(pattern)}
    }
    if level >= 4 {
        for pattern in [
            "KK=A3*TA",
            "KKQ=2^4*29*283",
            "KKKQ=2^4*3*273569",
            "KKJQ=2^3*A64K89",
            "KKJQ=2^3*A64A389",
            "KKQT=2*3*5*A67*262A",
            "KKQK=3*379*J549",
            "KKJK=29*452797",
            "KQJK=683*A92J",
        ] {
            offer(pattern)
        }
        for pattern in TRUMPS.split_whitespace() {
            offer(pattern)
        }
    }
    // Special roles and ordinary factor declarations remain available
    // under the semiprime preset. Every proposal still goes through rule().
    let primes = g.settings.allow.iter().any(|a| a == "prime");
    for p in book().iter().take_while(|p| primes && p.level <= level) {
        if p.text.len() > hand.len()
            || (whole
                && p.text.len() != hand.len()
                && !(level == 5 && p.text.len() >= 5 && p.text.len() + 1 == hand.len()))
            || (p.text.len() == 1 && available[rank(&p.text) as usize] == 0)
        {
            continue;
        }
        if let Some(f) = field {
            if p.text.len() != f.cards.len() || f.value == "X" {
                continue;
            }
            let bound = f.value.parse::<u128>().unwrap_or(u128::MAX);
            if if g.revolution {
                p.value >= bound
            } else {
                p.value <= bound
            } {
                continue;
            }
        }
        let mut count = available;
        let possible = p.text.bytes().all(|b| {
            let r = match b {
                b'A' => 1,
                b'T' => 10,
                b'J' => 11,
                b'Q' => 12,
                b'K' => 13,
                _ => b - b'0',
            } as usize;
            let x = if count[r] != 0 { r } else { 14 };
            if count[x] == 0 {
                return false;
            }
            count[x] -= 1;
            true
        });
        if possible {
            offer(&p.text);
        } else if level == 5 && p.text.len() >= 5 && available[1] > 0 && field.is_none() {
            // A face card can also be written as two single digits. Change
            // at most one missing face so that the known value is unchanged.
            for (r, pair) in [(13, "A3"), (12, "A2"), (11, "AA")] {
                if available[r] > 0 || available[r - 10] == 0 {
                    continue;
                }
                let face = crate::cards::letter(r as u8);
                if p.text.contains(face) {
                    let alt = p.text.replacen(face, pair, 1);
                    offer(&alt);
                    break;
                }
            }
        }
    }
    let max_width = if level > 1 { 3 } else { 2 };
    if (!whole || hand.len() <= max_width) && g.settings.allow.iter().any(|a| a != "prime") {
        moves.extend(alternatives(hand, max_width));
    }
    moves
}

/// A blank game does not require a known prime or an X declaration.
/// Try all cards, an exact-width response and a few smaller combinations.
/// This also supplies hands for tables using only ordering or special parts.
fn unrestricted(g: &Game, hand: &[String]) -> Vec<Action> {
    let mut moves = super::variants::arithmetic::ordered(g);
    let raw = g.settings.is_raw();
    let mut add = |cards: &[String]| {
        if !cards.is_empty() && cards.len() <= 128 {
            let jokers = if raw || cards.len() == 1 {
                vec![]
            } else {
                vec![if g.revolution { 1 } else { 13 }; cards.iter().filter(|s| *s == "X").count()]
            };
            moves.push(Action::Play {
                cards: cards.to_vec(),
                jokers,
                factors: vec![],
            });
        }
    };
    let width = g.field.as_ref().map_or(0, |f| f.cards.len());
    let mut sorted = hand.to_vec();
    sorted.sort_by_key(|c| if g.revolution { rank(c) } else { 14 - rank(c) });
    for n in [hand.len().min(128), width, 4, 3, 2] {
        if n >= 2 && n <= hand.len() {
            add(&hand[..n]);
            if hand[..n] != sorted[..n] {
                add(&sorted[..n]);
            }
        }
    }
    for c in hand.iter().take(128) {
        add(std::slice::from_ref(c));
    }
    moves
}

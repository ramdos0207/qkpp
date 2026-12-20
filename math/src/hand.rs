//! Generate example legal declarations directly from a multiset, without
//! permuting duplicate cards or expanding all three joker substitutions first.
use crate::{is_prime, prime_u64};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const RANKS: &[u8; 15] = b"0A23456789TJQKX";
const JOKER: usize = 14;

#[derive(Clone, Default)]
struct Partial {
    hand: [u8; 15],
    text: String,
    values: Vec<usize>,
}

impl Partial {
    // A matching real card always leaves at least as many possible
    // continuations as using a joker for the same value.
    fn take(&self, rank: usize) -> Option<Self> {
        let use_rank = if self.hand[rank] > 0 { rank } else { JOKER };
        if self.hand[use_rank] == 0 {
            return None;
        }
        let mut copy = self.clone();
        copy.hand[use_rank] -= 1;
        copy.text.push(RANKS[use_rank] as char);
        if use_rank == JOKER {
            copy.values.push(rank)
        }
        Some(copy)
    }
}

fn prime(n: u128) -> bool {
    if let Ok(x) = u64::try_from(n) {
        prime_u64(x)
    } else {
        is_prime(&n.into())
    }
}

fn append(n: u128, r: usize) -> u128 {
    n * (if r < 10 { 10 } else { 100 }) + r as u128
}

struct Search {
    // For a plan, equal numbers can consume different cards (AA vs J,
    // or different right sides). Keep the remaining multiset in the key.
    examples: BTreeMap<(u128, [u8; 15], bool), Value>,
    variants: bool,
    number: u128,
    fuel: usize,
    partial: bool,
}

impl Search {
    fn visit(&mut self) -> bool {
        if self.examples.len() >= 1024 || self.fuel == 0 {
            self.partial = true;
            return false;
        }
        self.fuel -= 1;
        true
    }

    fn build(&mut self, hand: &Partial, n: u128, needed: usize) {
        if !self.visit() {
            return;
        }
        if needed > 0 {
            for r in (usize::from(n == 0)..=13).rev() {
                if self.partial {
                    break;
                }
                if let Some(rest) = hand.take(r) {
                    self.build(&rest, append(n, r), needed - 1);
                }
            }
            return;
        }
        let solo_x = hand.text == "X";
        if n < 2 || (!self.variants && (solo_x || self.examples.contains_key(&(n, [0; 15], false))))
        {
            return;
        }
        self.number = n;
        if prime(n) {
            if !solo_x {
                self.record(hand, true, false);
            }
            return;
        }
        if matches!(n, 57 | 1729) {
            self.record(hand, false, true);
            if !self.variants {
                return;
            }
        }
        if hand.hand.iter().sum::<u8>() >= 2 {
            let mut declaration = hand.clone();
            declaration.text.push('=');
            self.rhs(&declaration, n, 2, 0);
        }
    }

    fn record(&mut self, hand: &Partial, prime: bool, special: bool) {
        let rest = if self.variants { hand.hand } else { [0; 15] };
        self.examples
            .entry((self.number, rest, self.variants && special))
            .or_insert_with(|| {
                json!({
                    "number":self.number.to_string(),"text":hand.text,"prime":prime,
                    "special":special,"values":hand.values,
                })
            });
    }

    // Take factors in increasing order. The smallest remaining prime factor
    // is <= sqrt(rest), unless rest is itself prime. In the latter case we
    // only need to match its literal decimal spelling.
    fn rhs(&mut self, hand: &Partial, rest: u128, min: u128, prefix: u128) -> bool {
        if !self.visit() {
            return false;
        }
        if prefix == 0 && prime(rest) {
            return if rest >= min {
                self.literal(hand, &rest.to_string(), 1, 0)
            } else {
                false
            };
        }
        let limit = rest.isqrt();
        for r in usize::from(prefix == 0)..=13 {
            let p = append(prefix, r);
            if p > limit {
                break;
            }
            let Some(next) = hand.take(r) else { continue };
            if p >= min && rest.is_multiple_of(p) && prime(p) {
                let mut power = p;
                let mut exp = 1;
                while (rest / power).is_multiple_of(p) {
                    power *= p;
                    exp += 1;
                }
                for e in (1..=exp).rev() {
                    let remain = rest / power;
                    if e == 1 {
                        let mut more = next.clone();
                        more.text.push('*');
                        if self.rhs(&more, remain, p, 0) {
                            return true;
                        }
                    } else {
                        let mut more = next.clone();
                        more.text.push('^');
                        for spelling in crate::exponent_spellings(e) {
                            if self.literal(&more, spelling, remain, p) {
                                return true;
                            }
                        }
                    }
                    power /= p;
                    if self.partial {
                        return false;
                    }
                }
            }
            if p * 10 <= limit && self.rhs(&next, rest, min, p) {
                return true;
            }
            if self.partial {
                return false;
            }
        }
        false
    }

    fn literal(&mut self, hand: &Partial, digits: &str, remaining: u128, min: u128) -> bool {
        if !self.visit() {
            return false;
        }
        if digits.is_empty() {
            if remaining == 1 {
                self.record(hand, false, false);
                // Stop at the first spelling only for the single-width API.
                return !self.variants;
            }
            let mut copy = hand.clone();
            copy.text.push('*');
            return self.rhs(&copy, remaining, min, 0);
        }
        if let Some(rest) = digits.strip_prefix('^') {
            let mut copy = hand.clone();
            copy.text.push('^');
            return self.literal(&copy, rest, remaining, min);
        }
        for width in (1..=2.min(digits.len())).rev() {
            if width == 2 && (!digits.starts_with('1') || digits.as_bytes()[1] == b'^') {
                continue;
            }
            let rank = digits[..width].parse::<usize>().unwrap();
            if rank > 13 {
                continue;
            }
            if let Some(next) = hand.take(rank)
                && self.literal(&next, &digits[width..], remaining, min)
            {
                return true;
            }
        }
        false
    }
}

fn parse(input: &str) -> Result<Partial, String> {
    let mut hand = Partial::default();
    for b in input.bytes() {
        let rank = if b == b'1' {
            1
        } else {
            RANKS
                .iter()
                .position(|&r| r == b)
                .filter(|&r| r != 0)
                .ok_or(
                    "札を読めません。1枚を A・2〜9・T・J・Q・K・X のいずれかで入力してください。",
                )?
        };
        hand.hand[rank] += 1;
    }
    if hand.hand[JOKER] > 3 {
        return Err("ジョーカーが多すぎます。Xは3枚までにしてください。".into());
    }
    Ok(hand)
}

fn candidates(hand: &Partial, count: usize, variants: bool) -> Search {
    let mut search = Search {
        examples: BTreeMap::new(),
        variants,
        number: 0,
        fuel: if variants && count > 5 {
            90_000
        } else {
            300_000
        },
        partial: false,
    };
    search.build(hand, 0, count);
    search
}

pub(crate) fn search(input: &str, count: u64) -> Result<Value, String> {
    if input.is_empty()
        || input.len() > 32
        || count > 11
        || count == 0
        || count as usize > input.len()
    {
        return Err("手札または出す枚数が範囲外です。手札は1〜32枚、出す枚数は手札の範囲内で1〜11枚にしてください。".into());
    }
    let hand = parse(input)?;
    let search = candidates(&hand, count as usize, false);
    Ok(json!({
        "moves":search.examples.into_values().rev().collect::<Vec<_>>(),
        "partial":search.partial,"joker":count==1&&hand.hand[JOKER]>0,
    }))
}

// Above 11 cards the value can exceed u128. Bound each width separately
// so that a large search never crowds out the smaller closing plays.
#[cfg(any(target_arch = "wasm32", test))]
fn long_primes(
    hand: &Partial,
    prefix: &str,
    needed: usize,
    fuel: &mut usize,
    moves: &mut Vec<Value>,
) {
    if *fuel == 0 {
        return;
    }
    *fuel -= 1;
    if needed == 0 {
        let n = prefix.parse::<num_bigint::BigUint>().unwrap();
        if is_prime(&n) {
            moves.push(json!({
                "number":prefix,"text":hand.text,"prime":true,"special":false,"values":hand.values,
                "probable":n >= crate::primes::DETERMINISTIC_BOUND.into(),
            }));
            *fuel = fuel.saturating_sub(150);
        }
        return;
    }
    for rank in (usize::from(prefix.is_empty())..=13).rev() {
        if *fuel == 0 {
            break;
        }
        if let Some(next) = hand.take(rank) {
            long_primes(&next, &format!("{prefix}{rank}"), needed - 1, fuel, moves);
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn range(input: &str, limit: u64) -> Result<Value, String> {
    if input.is_empty() || input.len() > 32 || limit == 0 || limit > input.len() as u64 {
        return Err("手札は1〜32枚、上限枚数は手札の枚数以内にしてください。".into());
    }
    let hand = parse(input)?;
    let mut moves = Vec::new();
    let mut partial = false;
    for count in 1..=limit as usize {
        if count <= 11 {
            let result = candidates(&hand, count, true);
            partial |= result.partial;
            moves.extend(result.examples.into_values().rev());
        } else {
            partial = true;
            long_primes(&hand, "", count, &mut 2_000, &mut moves);
        }
    }
    Ok(json!({"moves":moves,"partial":partial,"joker":hand.hand[JOKER]>0}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn has(input: &str, count: u64, expected: &str) -> bool {
        let data = search(input, count).unwrap();
        data["moves"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["text"] == expected)
    }
    #[test]
    fn range_keeps_distinct_uses_of_the_same_number() {
        let result = range("57A93", 2).unwrap();
        let moves = result["moves"].as_array().unwrap();
        assert_eq!(result["partial"], false);
        assert!(moves.iter().any(|m| m["text"] == "3"));
        assert!(
            moves
                .iter()
                .any(|m| m["text"] == "57" && m["special"] == true)
        );
        assert!(
            moves
                .iter()
                .any(|m| m["text"] == "57=3*A9" && m["special"] == false)
        );
        assert!(
            moves
                .iter()
                .all(|m| m["text"].as_str().unwrap().split('=').next().unwrap().len() <= 2)
        );
        let result = range("82223", 1).unwrap();
        let moves = result["moves"].as_array().unwrap();
        for text in ["8=2^3", "8=2^2*2"] {
            assert!(moves.iter().any(|m| m["text"] == text));
        }
        assert_eq!(
            search("57A93", 2).unwrap()["moves"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|m| m["number"] == "57")
                .count(),
            1
        );
    }

    #[test]
    fn range_bounds_and_long_hands() {
        for (cards, limit) in [("", 1), ("22", 0), ("23", 3), ("XXXX", 1), ("T0", 1)] {
            assert!(range(cards, limit).is_err());
        }
        assert!(range(&"2".repeat(33), 32).is_err());
        let result = range("QX", 2).unwrap();
        assert_eq!(result["joker"], true);
        assert!(
            result["moves"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["text"] == "QX" && m["values"] == json!([13]))
        );
        let result = range("A23456789TJK", 12).unwrap();
        assert_eq!(result["partial"], true);
        let moves = result["moves"].as_array().unwrap();
        assert!(moves.iter().any(|m| m["text"] == "57"));
        assert!(
            moves
                .iter()
                .any(|m| m["text"].as_str().unwrap().len() == 12 && m["prime"] == true)
        );
        let cards = "Q".repeat(32);
        assert_eq!(range(&cards, 32).unwrap()["partial"], true);
    }

    #[test]
    fn decompositions() {
        assert!(has("632", 1, "6=2*3"));
        assert!(has("Q223", 1, "Q=2^2*3"));
        assert!(has("A624", 2, "A6=2^4"));
        assert!(has("256223", 3, "256=2^2^3"));
        assert!(has("655362222", 5, "65536=2^2^2^2"));
        assert!(has("2J22", 1, "J"));
        assert!(has("T25", 1, "T=2*5"));
        assert!(!has("Q34", 1, "Q=3*4"));
        assert!(!has("63", 1, "6=2*3"));
        assert!(has("XQ", 2, "QX"));
        assert!(has("57", 2, "57"));
        assert!(has("A729", 4, "A729"));
        assert!(
            search("X", 1).unwrap()["moves"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

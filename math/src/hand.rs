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
    examples: BTreeMap<u128, Value>,
    fuel: usize,
    partial: bool,
    count: usize,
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
                    // A joker played alone has no numeric declaration.
                    if self.count == 1 && rest.text == "X" {
                        continue;
                    }
                    self.build(&rest, append(n, r), needed - 1);
                }
            }
            return;
        }
        if n < 2 || self.examples.contains_key(&n) {
            return;
        }
        let is_prime = prime(n);
        let mut declaration = hand.clone();
        let mut special = false;
        if !is_prime {
            if matches!(n, 57 | 1729) {
                special = true
            } else {
                if hand.hand.iter().sum::<u8>() < 2 {
                    return;
                }
                declaration.text.push('=');
                let Some(found) = self.rhs(&declaration, n, 2, 0) else {
                    return;
                };
                declaration = found;
            }
        }
        self.examples.insert(
            n,
            json!({
                "number":n.to_string(),"text":declaration.text,"prime":is_prime,
                "special":special,"values":declaration.values,
            }),
        );
    }

    // Take factors in increasing order. The smallest remaining prime factor
    // is <= sqrt(rest), unless rest is itself prime. In the latter case we
    // only need to match its literal decimal spelling.
    fn rhs(&mut self, hand: &Partial, rest: u128, min: u128, prefix: u128) -> Option<Partial> {
        if !self.visit() {
            return None;
        }
        if prefix == 0 && prime(rest) {
            return if rest >= min {
                self.literal(hand, &rest.to_string(), 1, 0)
            } else {
                None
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
                        if let Some(answer) = self.rhs(&more, remain, p, 0) {
                            return Some(answer);
                        }
                    } else {
                        let mut more = next.clone();
                        more.text.push('^');
                        for spelling in crate::exponent_spellings(e) {
                            if let Some(answer) = self.literal(&more, spelling, remain, p) {
                                return Some(answer);
                            }
                        }
                    }
                    power /= p;
                    if self.partial {
                        return None;
                    }
                }
            }
            if p * 10 <= limit
                && let Some(answer) = self.rhs(&next, rest, min, p)
            {
                return Some(answer);
            }
            if self.partial {
                return None;
            }
        }
        None
    }

    fn literal(
        &mut self,
        hand: &Partial,
        digits: &str,
        remaining: u128,
        min: u128,
    ) -> Option<Partial> {
        if !self.visit() {
            return None;
        }
        if digits.is_empty() {
            let mut copy = hand.clone();
            if remaining == 1 {
                return Some(copy);
            }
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
                && let Some(answer) = self.literal(&next, &digits[width..], remaining, min)
            {
                return Some(answer);
            }
        }
        None
    }
}

pub(crate) fn search(input: &str, count: u64) -> Result<Value, String> {
    let mut hand = Partial::default();
    if input.is_empty()
        || input.len() > 32
        || count > 11
        || count == 0
        || count as usize > input.len()
    {
        return Err("手札または出す枚数が範囲外です。手札は1〜32枚、出す枚数は手札の範囲内で1〜11枚にしてください。".into());
    }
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
    let mut search = Search {
        examples: BTreeMap::new(),
        fuel: 300_000,
        partial: false,
        count: count as usize,
    };
    search.build(&hand, 0, search.count);
    Ok(json!({
        "moves":search.examples.into_values().rev().collect::<Vec<_>>(),
        "partial":search.partial,"joker":count==1&&hand.hand[JOKER]>0,
    }))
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

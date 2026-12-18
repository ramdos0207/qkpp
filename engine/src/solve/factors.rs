//! Enumerate only RHS prefixes that can still divide the LHS. A branch
//! commits either a prime factor or a prime raised to a power dividing
//! the target exactly. The physical order matters for FIFO replenishment.
use super::{prime, rank, Budget, Digit};
use std::collections::HashSet;

pub(super) fn enumerate(
    hand: &[String],
    target: u128,
    budget: &mut Budget,
    visit: &mut dyn FnMut(&[Digit]) -> bool,
) -> Result<bool, String> {
    Search {
        hand,
        budget,
        visit,
        row: Vec::with_capacity(hand.len()),
        seen: HashSet::new(),
    }
    .base(0, target, 0)
}

struct Search<'a> {
    hand: &'a [String],
    row: Vec<Digit>,
    seen: HashSet<u64>,
    budget: &'a mut Budget,
    visit: &'a mut dyn FnMut(&[Digit]) -> bool,
}

impl Search<'_> {
    fn factor(&mut self, mask: usize, remainder: u128) -> Result<bool, String> {
        if remainder != 1 {
            return self.base(mask, remainder, 0);
        }
        // Different joker assignments or exponent boundaries giving the
        // same ordered cards result in the exact same future position.
        let signature = self
            .row
            .iter()
            .fold(0u64, |v, (i, _)| v << 4 | (*i as u64 + 1));
        Ok(self.seen.insert(signature) && (self.visit)(&self.row))
    }

    fn base(&mut self, mask: usize, target: u128, prefix: u128) -> Result<bool, String> {
        let mut previous = 0;
        for i in 0..self.hand.len() {
            let r = rank(&self.hand[i]);
            if mask & (1 << i) != 0 || r == previous {
                continue;
            }
            previous = r;
            let next = mask | (1 << i);
            for digit in if r == 14 {
                u8::from(prefix == 0)..=13
            } else {
                r..=r
            } {
                let p = prefix * if digit > 9 { 100 } else { 10 } + digit as u128;
                if p > target {
                    break;
                }
                self.budget.tick()?;
                self.row.push((i, digit));
                if p > 1 && target.is_multiple_of(p) && prime(p) {
                    let mut left = target / p;
                    if self.factor(next, left)? {
                        return Ok(true);
                    }
                    let mut exponent = 1;
                    while left.is_multiple_of(p) {
                        exponent += 1;
                        left /= p;
                        for spelling in qk_math::exponent_spellings(exponent) {
                            if self.exponent(next, left, spelling.as_bytes())? {
                                return Ok(true);
                            }
                        }
                    }
                }
                if p * 10 <= target && self.base(next, target, p)? {
                    return Ok(true);
                }
                self.row.pop();
            }
        }
        Ok(false)
    }

    fn exponent(&mut self, mask: usize, remainder: u128, text: &[u8]) -> Result<bool, String> {
        let text = text.strip_prefix(b"^").unwrap_or(text);
        if text.is_empty() {
            return self.factor(mask, remainder);
        }
        let mut previous = 0;
        for i in 0..self.hand.len() {
            let rank = rank(&self.hand[i]);
            if mask & (1 << i) != 0 || rank == previous {
                continue;
            }
            previous = rank;
            let digit = text[0] - b'0';
            for width in 1..=2 {
                let r = if width == 1 {
                    digit
                } else if text.len() >= 2 && digit == 1 && text[1] <= b'3' {
                    10 + text[1] - b'0'
                } else {
                    continue;
                };
                if rank != r && rank != 14 {
                    continue;
                }
                self.budget.tick()?;
                self.row.push((i, r));
                if self.exponent(mask | (1 << i), remainder, &text[width..])? {
                    return Ok(true);
                }
                self.row.pop();
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{permutations, sort_cards, split};
    use super::*;
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use std::time::Instant;

    fn budget() -> Budget {
        Budget {
            checks: 0,
            start: Instant::now(),
        }
    }

    fn cross_check(cards: &str, n: u128) -> usize {
        let mut hand = cards.chars().map(|c| c.to_string()).collect::<Vec<_>>();
        sort_cards(&mut hand);
        let order = |row: &[Digit]| row.iter().map(|(i, _)| *i).collect::<Vec<_>>();
        let mut slow = HashSet::new();
        for len in 2..=hand.len() {
            permutations(
                &hand,
                0,
                &mut vec![],
                len,
                false,
                &mut budget(),
                &mut |row, _, _| {
                    if split(&hand, row, n).is_some() {
                        slow.insert(order(row));
                    }
                    Ok(false)
                },
            )
            .unwrap();
        }
        let mut fast = HashSet::new();
        enumerate(&hand, n, &mut budget(), &mut |row| {
            assert!(
                split(&hand, row, n).is_some(),
                "{cards}, target {n}, {row:?}"
            );
            assert!(fast.insert(order(row)));
            false
        })
        .unwrap();
        assert_eq!(slow, fast, "hand {cards}, target {n}");
        fast.len()
    }

    #[test]
    fn divisor_search_preserves_every_reachable_discard_order() {
        for (cards, n) in [
            ("223", 8),
            ("223", 256),
            ("2222", 65536),
            ("2X33", 768),
            ("2AX", 1024),
            ("2A5", 32768),
            ("JK7", 1001),
            ("XX34", 24),
            ("AA3J", 33),
            ("23A3X", 169),
        ] {
            assert_ne!(cross_check(cards, n), 0, "hand {cards}");
        }
        let mut rng = StdRng::seed_from_u64(1729);
        let targets = [
            4, 6, 8, 9, 12, 16, 24, 32, 36, 64, 72, 100, 121, 128, 144, 1729, 24576, 32768,
        ];
        for _ in 0..160 {
            let mut cards = (0..4)
                .map(|_| b"A23456789TJQK"[rng.gen_range(0..13)] as char)
                .collect::<String>();
            if rng.gen_bool(0.5) {
                cards.push('X');
            }
            cross_check(&cards, targets[rng.gen_range(0..targets.len())]);
        }
    }
}

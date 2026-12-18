//! Search by decimal prefix, keeping each 10–13 together. In particular,
//! choosing the next *card* in descending order would put K before 9.
use crate::primes::{DETERMINISTIC_BOUND, is_prime};
use crate::tools::RANKS;
use num_bigint::BigUint;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq)]
struct State {
    left: [u8; 14],
    // The first digit of a two-digit rank has already been emitted.
    second: Option<u8>,
}

// Different splits of the same prefix (A2 and Q, etc.) can lead to the
// same remaining multiset. Retain just one witness for each continuation.
type Paths = BTreeMap<State, String>;

fn search(
    paths: Paths,
    prefix: &mut String,
    length: usize,
    budget: &mut usize,
) -> Result<Option<(BigUint, String)>, ()> {
    *budget = budget.checked_sub(paths.len()).ok_or(())?;
    if prefix.len() == length {
        let number: BigUint = prefix.parse().unwrap();
        return Ok(is_prime(&number).then(|| (number, paths.into_values().next().unwrap())));
    }
    let mut children: [Paths; 10] = Default::default();
    for (state, cards) in paths {
        if let Some(d) = state.second {
            children[d as usize]
                .entry(State {
                    second: None,
                    ..state
                })
                .or_insert(cards);
            continue;
        }
        if length > 1 && ![1, 3, 7, 9, 11, 13].iter().any(|&i| state.left[i] > 0) {
            continue;
        }
        // When only two-digit ranks remain, appending any one of them
        // adds that rank modulo 11, regardless of the order (100 ≡ 1).
        if length > 2 && state.left[..10] == [0; 10] {
            let residue = prefix.bytes().fold(0, |n, d| (n * 10 + d - b'0') % 11);
            let tail = state.left[10..]
                .iter()
                .zip(10..)
                .map(|(&n, rank)| u16::from(n) * rank)
                .sum::<u16>();
            if (tail + u16::from(residue)).is_multiple_of(11) {
                continue;
            }
        }
        for (rank, &count) in state.left.iter().enumerate() {
            if count == 0 || (rank == 0 && prefix.is_empty()) {
                continue;
            }
            let mut next = state;
            next.left[rank] -= 1;
            let digit = if rank >= 10 {
                next.second = Some((rank - 10) as u8);
                1
            } else {
                rank
            };
            children[digit].entry(next).or_insert_with(|| {
                let mut order = cards.clone();
                order.push(RANKS[rank] as char);
                order
            });
        }
    }
    for (digit, child) in children.into_iter().enumerate().rev() {
        if !child.is_empty() {
            prefix.push((b'0' + digit as u8) as char);
            if let Some(found) = search(child, prefix, length, budget)? {
                return Ok(Some(found));
            }
            prefix.pop();
        }
    }
    Ok(None)
}

pub(super) fn maximum(input: &str, length: usize, mut budget: usize) -> Value {
    let mut start = State {
        left: [0; 14],
        second: None,
    };
    let mut sum = 0;
    // The caller has already validated the ranks and expanded length.
    for c in input.bytes() {
        let rank = if c == b'1' {
            1
        } else {
            RANKS.iter().position(|&r| r == c).unwrap()
        };
        start.left[rank] += 1;
        sum += rank;
    }
    let found = if length > 1 && sum % 3 == 0 {
        Ok(None)
    } else {
        search(
            Paths::from([(start, String::new())]),
            &mut String::new(),
            length,
            &mut budget,
        )
    };
    match found {
        Ok(Some((n, cards))) => json!({
            "number":n.to_string(), "cards":cards, "partial":false,
            "probable": n >= BigUint::from(DETERMINISTIC_BOUND)
        }),
        _ => json!({"number":null, "cards":"", "partial":found.is_err(), "probable":false}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluate;

    #[test]
    fn orders_whole_cards_by_decimal_value() {
        for (input, expected) in [
            ("A23456789TJQK", "98765432131121011"),
            ("1779K", "971713"),
            ("QK", "1213"),
            ("3", "3"),
            ("J", "11"),
            ("103", "103"),
        ] {
            let result = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert_eq!(result["number"], expected, "{input}");
            let sorted = |s: &str| {
                let mut ranks = s.replace('1', "A").into_bytes();
                ranks.sort_unstable();
                ranks
            };
            assert_eq!(sorted(result["cards"].as_str().unwrap()), sorted(input));
        }
    }

    #[test]
    fn two_digit_tail_can_be_ruled_out_without_enumeration() {
        // T + Q + J + J = 44. All orders give multiples of 11.
        let result = maximum("TQJJ", 8, 1);
        assert!(result["number"].is_null());
        assert_eq!(result["partial"], false);
    }

    #[test]
    fn exhaustion_is_distinct_from_no_permutation() {
        for input in ["49", "123", "TT", "1", "0", "57"] {
            let data = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert!(data["number"].is_null());
            assert_eq!(data["partial"], false);
        }
        assert_eq!(maximum("1779K", 6, 2)["partial"], true);
        for invalid in ["", "X", "01", &"K".repeat(33)] {
            assert!(evaluate(&json!({"op":"permutation","input":invalid})).is_err());
        }
    }
}

//! Search by decimal prefix, keeping each 10–13 together. In particular,
//! choosing the next *card* in descending order would put K before 9.
use crate::primes::{DETERMINISTIC_BOUND, is_prime};
use crate::tools::RANKS;
use num_bigint::BigUint;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const LIMIT: usize = 10;

#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq)]
struct State {
    left: [u8; 14],
    // The first digit of a two-digit rank has already been emitted.
    second: Option<u8>,
}

impl State {
    fn has_prime_ending(&self) -> bool {
        [1, 3, 7, 9, 11, 13].iter().any(|&i| self.left[i] > 0)
    }
}

// Different splits of the same prefix (A2 and Q, etc.) can lead to the
// same remaining multiset. Retain just one witness for each continuation.
type Paths = BTreeMap<State, String>;

#[derive(Default)]
struct Matches {
    primes: Vec<Value>,
    found: usize,
    count_all: bool,
}

fn search(
    paths: Paths,
    prefix: &mut String,
    length: usize,
    budget: &mut usize,
    matches: &mut Matches,
) -> Result<(), ()> {
    *budget = budget.checked_sub(paths.len()).ok_or(())?;
    if prefix.len() == length {
        let number: BigUint = prefix.parse().unwrap();
        if is_prime(&number) {
            // A leaf is one distinct decimal value, even with multiple splits.
            matches.found += 1;
            if matches.found <= LIMIT {
                matches.primes.push(json!({
                    "number":prefix,
                    "cards":paths.into_values().next().unwrap(),
                    "probable":number >= BigUint::from(DETERMINISTIC_BOUND),
                }));
            }
        }
        return Ok(());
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
        if length > 1 && !state.has_prime_ending() {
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
            search(child, prefix, length, budget, matches)?;
            prefix.pop();
            // Look one past the display limit before claiming there are more.
            if !matches.count_all && matches.found > LIMIT {
                break;
            }
        }
    }
    Ok(())
}

pub(super) fn largest(input: &str, length: usize, budget: usize) -> Value {
    find(input, length, budget, false)
}

pub(super) fn find(input: &str, length: usize, mut budget: usize, count_all: bool) -> Value {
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
    // A lone nonzero card must come first, so any zero cards must follow it.
    let forced_zero = input.len() > 1 && usize::from(start.left[0]) == input.len() - 1;
    let reason = if matches!(input, "0" | "2" | "3" | "5") {
        None
    } else if forced_zero || !start.has_prime_ending() {
        Some("multipleOf2Or5")
    } else if sum % 3 == 0 {
        Some("multipleOf3")
    } else {
        None
    };
    let mut matches = Matches {
        count_all,
        ..Default::default()
    };
    let partial = reason.is_none()
        && search(
            Paths::from([(start, String::new())]),
            &mut String::new(),
            length,
            &mut budget,
            &mut matches,
        )
        .is_err();
    // Keep the maximum available to existing clients.
    let mut result = matches
        .primes
        .first()
        .cloned()
        .unwrap_or_else(|| json!({"number":null, "cards":"", "probable":false}));
    result["primes"] = Value::Array(matches.primes);
    result["hasMore"] = json!(matches.found > LIMIT);
    let complete = !partial && (count_all || matches.found <= LIMIT);
    result["total"] = json!(complete.then_some(matches.found));
    result["partial"] = json!(partial);
    result["reason"] = json!(reason);
    result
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
            ("2", "2"),
            ("3", "3"),
            ("5", "5"),
            ("J", "11"),
            ("103", "103"),
        ] {
            let result = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert_eq!(result["number"], expected, "{input}");
            assert!(result["reason"].is_null());
            assert_eq!(result["primes"][0]["number"], expected);
            let sorted = |s: &str| {
                let mut ranks = s.replace('1', "A").into_bytes();
                ranks.sort_unstable();
                ranks
            };
            for prime in result["primes"].as_array().unwrap() {
                assert_eq!(sorted(prime["cards"].as_str().unwrap()), sorted(input));
            }
        }
    }

    #[test]
    fn returns_up_to_ten_distinct_values_in_descending_order() {
        let numbers = |input: &str| {
            let result = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert_eq!(result["partial"], false);
            result["primes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["number"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            numbers("1779K"),
            [
                "971713", "971371", "917713", "913771", "913177", "797131", "791317", "791137",
                "779131", "719713",
            ]
        );
        // Both AJ73 and JA73 produce 11173.
        assert_eq!(numbers("1J37"), ["13711", "11731", "11317", "11173"]);
    }

    #[test]
    fn counts_distinct_values_only_when_the_search_finishes() {
        let ten = largest("1579", 4, 50_000);
        assert_eq!(ten["hasMore"], false);
        assert_eq!(ten["total"], 10);
        let more = largest("1779K", 6, 50_000);
        assert_eq!(more["hasMore"], true);
        assert!(more["total"].is_null());
        for (input, total) in [("1779K", 23), ("1J37", 4), ("57", 0)] {
            let result = evaluate(&json!({"op":"permutationCount","input":input})).unwrap();
            assert_eq!(result["total"], total);
        }
        let partial = find("123457", 6, 500, true);
        assert_eq!(partial["hasMore"], true);
        assert_eq!(partial["partial"], true);
        assert!(partial["total"].is_null());
    }

    #[test]
    fn explains_divisibility_of_all_legal_orders() {
        for input in ["4", "10", "2T5Q", "8Q", "K00"] {
            let data = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert_eq!(data["reason"], "multipleOf2Or5", "{input}");
            assert_eq!(data["primes"], json!([]));
            assert_eq!(data["partial"], false);
        }
        for input in ["9", "57", "123", "JK"] {
            let data = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert_eq!(data["reason"], "multipleOf3", "{input}");
            assert_eq!(data["primes"], json!([]));
            assert_eq!(data["partial"], false);
        }
    }

    #[test]
    fn two_digit_tail_can_be_ruled_out_without_enumeration() {
        // T + Q + J + J = 44. All orders give multiples of 11.
        let result = largest("TQJJ", 8, 1);
        assert!(result["number"].is_null());
        assert_eq!(result["partial"], false);
    }

    #[test]
    fn exhaustion_is_distinct_from_no_permutation() {
        for input in ["49", "1", "0"] {
            let data = evaluate(&json!({"op":"permutation","input":input})).unwrap();
            assert!(data["number"].is_null());
            assert!(data["reason"].is_null());
            assert_eq!(data["primes"], json!([]));
            assert_eq!(data["partial"], false);
        }
        let empty = largest("1779K", 6, 2);
        assert_eq!(empty["partial"], true);
        assert!(empty["reason"].is_null());
        assert_eq!(empty["primes"], json!([]));
        let partial = largest("37", 2, 3);
        assert_eq!(partial["partial"], true);
        assert_eq!(partial["number"], "73");
        assert_eq!(partial["primes"].as_array().unwrap().len(), 1);
        assert_eq!(partial["primes"][0]["number"], "73");
        for invalid in ["", "X", "01", &"K".repeat(33)] {
            assert!(evaluate(&json!({"op":"permutation","input":invalid})).is_err());
        }
    }
}

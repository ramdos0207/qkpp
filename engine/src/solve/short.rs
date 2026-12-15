//! Bounded proof of a win in one or two operations. With at least seven
//! ordinary cards and a digit sum divisible by three (or no possible
//! final digit), no permutation gives a prime or either special. Only an equation can
//! finish. Enumerating its shorter side avoids permutations of the entire
//! hand. A draw and a prime then prove a shortest two-operation line.
use super::{join, permutations, prime, rank, split, Action, Budget, Digit, Game, Solution};

pub(super) fn prove(game: &Game, budget: &mut Budget) -> Result<Option<Solution>, String> {
    let hand = &game.hands[game.turn];
    if !(7..=11).contains(&hand.len())
        || hand.iter().any(|c| c == "X")
        || (!hand
            .iter()
            .all(|c| matches!(rank(c), 2 | 4 | 5 | 6 | 8 | 10 | 12))
            && !hand
                .iter()
                .map(|c| rank(c) as usize)
                .sum::<usize>()
                .is_multiple_of(3))
        || game.field.is_some()
        || !matches!(
            game.settings.preset.as_str(),
            "standard" | "extended" | "beginner"
        )
    {
        return Ok(None);
    }
    if let Some(action) = equation(game, budget)? {
        return Ok(Some(solution(game.turn, vec![action])));
    }
    if game.drew || game.remaining() == 0 {
        return Ok(None);
    }
    let mut next = game.clone();
    next.act(game.turn, Action::Draw)?;
    let mut hand = next.hands[next.turn].clone();
    super::sort_cards(&mut hand);
    // We only need a witness. Failure here falls back to the full graph.
    let mut hit = None;
    let mut trials = 0;
    permutations(
        &hand,
        0,
        &mut vec![],
        hand.len(),
        false,
        budget,
        &mut |row, _, _| {
            trials += 1;
            if prime(join(row)) {
                let action = Action::Play {
                    cards: row.iter().map(|(i, _)| hand[*i].clone()).collect(),
                    jokers: row
                        .iter()
                        .filter_map(|(i, v)| (hand[*i] == "X").then_some(*v))
                        .collect(),
                    factors: vec![],
                };
                if next.evaluate(next.turn, &action).is_ok_and(|v| !v.penalty) {
                    hit = Some(action);
                    return Ok(true);
                }
            }
            Ok(trials >= 1024)
        },
    )?;
    Ok(hit.map(|a| solution(game.turn, vec![Action::Draw, a])))
}

fn solution(seat: usize, line: Vec<Action>) -> Solution {
    Solution {
        best: line[0].clone(),
        winning: vec![line[0].clone()],
        line,
        winner: Some(seat),
    }
}

fn equation(g: &Game, budget: &mut Budget) -> Result<Option<Action>, String> {
    let mut hand = g.hands[g.turn].clone();
    super::sort_cards(&mut hand);
    let n = hand.len();
    let mut found = None;
    for width in 1..=n - 2 {
        let len = width.min(n - width);
        let direct = len == width;
        let mut targets = vec![];
        if permutations(
            &hand,
            0,
            &mut vec![],
            len,
            false,
            budget,
            &mut |row, mask, _| {
                let target = join(row);
                if direct && (target < 4 || prime(target)) {
                    return Ok(false);
                }
                let mut check = |left: &[Digit], right: &[Digit], v: u128| {
                    let Some(factors) = split(&hand, right, v) else {
                        return false;
                    };
                    let action = Action::Play {
                        cards: left.iter().map(|(i, _)| hand[*i].clone()).collect(),
                        jokers: vec![],
                        factors,
                    };
                    if g.evaluate(g.turn, &action).is_ok_and(|out| !out.penalty) {
                        found = Some(action);
                        true
                    } else {
                        false
                    }
                };
                if direct {
                    // All factors can be arranged in ascending order: when the
                    // hand is emptied, the resulting discard order is immaterial.
                    return Ok(factor_digits(
                        target as u64,
                        0,
                        0,
                        &mut String::new(),
                        &mut |digits| {
                            spell(&hand, mask, digits.as_bytes(), &mut vec![], &mut |right| {
                                check(row, right, target)
                            })
                        },
                    ));
                }
                targets.clear();
                products(row, 1, &mut targets);
                for &v in &targets {
                    if v < 4 || v.ilog10() as usize + 1 < width || v.ilog10() as usize >= width * 2
                    {
                        continue;
                    }
                    if spell(
                        &hand,
                        mask,
                        v.to_string().as_bytes(),
                        &mut vec![],
                        &mut |left| check(left, row, v),
                    ) {
                        return Ok(true);
                    }
                }
                Ok(false)
            },
        )? {
            break;
        }
    }
    Ok(found)
}

// If the left side is shorter, find the smallest prime divisor and try
// every partition of its multiplicity into powers. A space prevents cards
// spanning two numbers, e.g. using J to spell the end of 31 and start of 13.
fn factor_digits(
    n: u64,
    previous: u64,
    minimum: u32,
    digits: &mut String,
    visit: &mut impl FnMut(&str) -> bool,
) -> bool {
    if n == 1 {
        return visit(digits);
    }
    let mut p = 2;
    while p * p <= n && !n.is_multiple_of(p) {
        p += if p == 2 { 1 } else { 2 };
    }
    if p * p > n {
        p = n
    }
    let original = digits.len();
    digits.push_str(&p.to_string());
    digits.push(' ');
    let place = digits.len();
    let mut exp = 0;
    let mut rest = n;
    while rest.is_multiple_of(p) {
        rest /= p;
        exp += 1;
        // Permuting equal-base powers cannot change an immediate win.
        if previous == p && exp < minimum {
            continue;
        }
        digits.truncate(place);
        if exp > 1 {
            digits.push_str(&exp.to_string());
            digits.push(' ');
        }
        if factor_digits(rest, p, exp, digits, visit) {
            return true;
        }
    }
    digits.truncate(original);
    false
}

// If the right side is shorter, enumerate the products of the ordered
// cards. An overflowing product cannot fit in the left side.
fn products(row: &[Digit], product: u128, targets: &mut Vec<u128>) {
    if row.is_empty() {
        targets.push(product);
        return;
    }
    for i in 1..=row.len() {
        let p = join(&row[..i]);
        if !prime(p) {
            continue;
        }
        for j in i..=row.len() {
            let exp = if j == i {
                1
            } else {
                let e = join(&row[i..j]);
                if e >= 128 {
                    break;
                }
                if e < 2 {
                    continue;
                }
                e as u32
            };
            let Some(next) = p.checked_pow(exp).and_then(|x| x.checked_mul(product)) else {
                break;
            };
            products(&row[j..], next, targets);
        }
    }
}

// Match every remaining card to the exact spelling, allowing both one
// and two digits per physical card. There are no wildcards in this path.
fn spell(
    hand: &[String],
    mask: usize,
    text: &[u8],
    row: &mut Vec<Digit>,
    visit: &mut impl FnMut(&[Digit]) -> bool,
) -> bool {
    let text = text.strip_prefix(b" ").unwrap_or(text);
    if text.is_empty() {
        return mask.count_ones() as usize == hand.len() && visit(row);
    }
    let mut previous = 0;
    for (i, c) in hand.iter().enumerate() {
        let r = rank(c);
        if mask & (1 << i) != 0 || previous == r {
            continue;
        }
        previous = r;
        let width = if r < 10 { 1 } else { 2 };
        if text.len() < width || width == 2 && text[0] != b'1' || text[width - 1] != b'0' + r % 10 {
            continue;
        }
        row.push((i, r));
        let stop = spell(hand, mask | (1 << i), &text[width..], row, visit);
        row.pop();
        if stop {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::Choices;
    use super::*;
    use crate::Settings;
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use std::time::Instant;

    fn position(seq: &str) -> Game {
        Game::position(
            Settings::default(),
            vec![
                seq.chars().map(|c| c.to_string()).collect(),
                vec!["K".into()],
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap()
    }
    fn budget() -> Budget {
        Budget {
            start: Instant::now(),
            checks: 0,
        }
    }

    #[test]
    fn shorter_side_search_agrees_with_brute_force() {
        let mut rng = StdRng::seed_from_u64(913);
        let mut found = 0;
        for n in 3..=5 {
            for _ in 0..64 {
                let hand = (0..n)
                    .map(|_| b"A23456789TJQK"[rng.gen_range(0..13)] as char)
                    .collect::<String>();
                let g = position(&hand);
                let slow = Choices::generate(&g, true, &mut budget()).unwrap();
                let equation_exists = slow
                    .finish
                    .iter()
                    .any(|a| matches!(a, Action::Play{factors,..} if !factors.is_empty()));
                let fast = equation(&g, &mut budget()).unwrap();
                assert_eq!(equation_exists, fast.is_some(), "hand {hand}");
                if let Some(a) = fast {
                    found += 1;
                    assert_eq!(a.used().len(), n);
                }
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn shorter_side_handles_face_cards_exponents_and_long_products() {
        for hand in [
            "823",
            "8A34",
            "Q223",
            "KKATA3",
            "327682A5",
            "2T2357",
            "A23456789",
        ] {
            let mut g = position(hand);
            let Some(a) = equation(&g, &mut budget()).unwrap() else {
                panic!("no equation for {hand}")
            };
            g.act(0, a).unwrap();
            assert_eq!(g.rank.first(), Some(&0), "{hand}");
        }
    }
}

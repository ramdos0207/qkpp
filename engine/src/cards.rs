use crate::{Action, Factor, MoveRecord};
use num_bigint::BigUint;
use num_traits::{One, ToPrimitive, Zero};
use qk_math::is_prime;

pub(crate) fn letter(r: u8) -> char {
    b"0A23456789TJQKX"[r as usize] as char
}

pub(crate) fn numeric_face(c: &str) -> Option<i32> {
    if !c.as_bytes().first()?.is_ascii_digit() || (c.len() > 1 && c.starts_with('0')) {
        return None;
    }
    c.parse().ok()
}

pub(crate) fn face_value(c: &str) -> i32 {
    numeric_face(c).unwrap_or_else(|| rank(c).into())
}

// Declarations and deck masks address the standard ranks A through X.
pub(crate) fn standard_rank(c: &str) -> u8 {
    if numeric_face(c).is_some() {
        0
    } else {
        rank(c)
    }
}

pub(crate) fn rank(c: &str) -> u8 {
    c.as_bytes()
        .first()
        .and_then(|b| b"0A23456789TJQKX".iter().position(|v| v == b))
        .unwrap_or(0) as u8
}

pub(crate) fn suit(c: &str) -> u8 {
    c.as_bytes()
        .get(1)
        .and_then(|b| b"_shdc".iter().position(|v| v == b))
        .unwrap_or(0) as u8
}

pub(crate) fn valid(c: &str) -> bool {
    c == "X" || ((1..=13).contains(&rank(c)) && (c.len() == 1 || (c.len() == 2 && suit(c) > 0)))
}

pub(crate) fn chars(cards: &[String]) -> String {
    cards.iter().map(|c| letter(rank(c))).collect()
}

pub(crate) fn number(cards: &[String], jokers: &mut &[u8], base: u32) -> Result<BigUint, String> {
    if cards.is_empty() {
        return Err("札が足りません。数を作ってください。".into());
    }
    let mut n = BigUint::zero();
    for (i, c) in cards.iter().enumerate() {
        let mut r = face_value(c);
        if c == "X" {
            let (next, tail) = jokers
                .split_first()
                .ok_or("ジョーカーの値を0〜13で指定してください。")?;
            *jokers = tail;
            r = (*next).into();
        }
        if (c == "X" && r > 13) || (i == 0 && r == 0) {
            return Err("先頭に0は使えません。ジョーカーの値を確認してください。".into());
        }
        // A face card may occupy multiple digits. Its value stays 10..13.
        let mut multiplier = u64::from(base);
        while multiplier <= r as u64 {
            multiplier *= u64::from(base);
        }
        n *= multiplier;
        n += r as u32;
    }
    Ok(n)
}

impl Factor {
    pub(crate) fn exponents(&self) -> impl Iterator<Item = &Vec<String>> {
        std::iter::once(&self.exponent)
            .filter(|level| !level.is_empty())
            .chain(&self.tower)
    }

    pub(crate) fn used(&self) -> impl Iterator<Item = &String> {
        self.cards.iter().chain(self.exponents().flatten())
    }

    pub(crate) fn check_levels(&self) -> Result<(), String> {
        if self.tower.len() > 2
            || (!self.tower.is_empty() && self.exponent.is_empty())
            || self.tower.iter().any(Vec::is_empty)
        {
            return Err("指数は途中を空けずに3段まで指定してください。".into());
        }
        Ok(())
    }

    pub(crate) fn power(&self, jokers: &mut &[u8], base: u32) -> Result<Option<u32>, String> {
        self.check_levels()?;
        // Consume declarations in play order before evaluating right to left.
        let mut levels = vec![];
        for level in self.exponents() {
            levels.push(number(level, jokers, base)?.to_u32().unwrap_or(u32::MAX));
        }
        Ok(qk_math::exponent_value(&levels))
    }
}

pub(crate) fn expression(
    n: &BigUint,
    factors: &[Factor],
    jokers: &mut &[u8],
    base: u32,
) -> Result<bool, String> {
    evaluate_expression(n, factors, jokers, base, |_, _| {})
}

fn evaluate_expression(
    n: &BigUint,
    factors: &[Factor],
    jokers: &mut &[u8],
    base: u32,
    mut visit: impl FnMut(&BigUint, &Factor),
) -> Result<bool, String> {
    let mut product = BigUint::one();
    let mut correct = !factors.is_empty();
    for factor in factors {
        let p = number(&factor.cards, jokers, base)?;
        let exp = factor.power(jokers, base)?.unwrap_or(u32::MAX);
        // Limit exponentiation by the bit length, even for malicious inputs.
        if exp as u64 > n.bits() || !is_prime(&p) {
            correct = false;
        }
        if correct {
            visit(&p, factor);
            product *= p.pow(exp);
            if product > *n {
                correct = false;
            }
        }
    }
    Ok(correct && product == *n && !is_prime(n))
}

impl Action {
    /// All cards submitted in a play, including the bases and exponents.
    pub fn used(&self) -> Vec<&String> {
        match self {
            Self::Play { cards, factors, .. } => cards
                .iter()
                .chain(factors.iter().flat_map(Factor::used))
                .collect(),
            _ => vec![],
        }
    }

    pub fn notation(&self) -> String {
        match self {
            Self::Draw => String::new(),
            Self::Give { cards } => format!("G({})", chars(cards)),
            Self::Discard { cards } => format!("S({})", chars(cards)),
            Self::Pass => "%".into(),
            Self::Timeout => "% timeout".into(),
            Self::Leave => "% leave".into(),
            Self::Play {
                cards,
                jokers,
                factors,
            } => {
                let mut text = chars(cards);
                if !factors.is_empty() {
                    text.push('=');
                    text.push_str(
                        &factors
                            .iter()
                            .map(|f| {
                                let mut s = chars(&f.cards);
                                for level in f.exponents() {
                                    s.push('^');
                                    s.push_str(&chars(level));
                                }
                                s
                            })
                            .collect::<Vec<_>>()
                            .join("*"),
                    );
                }
                for r in jokers {
                    if *r < 14 {
                        text.push_str("|X=");
                        text.push(letter(*r));
                    }
                }
                text
            }
        }
    }
}

impl MoveRecord {
    /// Distinct prime bases in a valid declaration, with their card recipes.
    /// Reuse the exact expression parser so wildcards in exponents and on the
    /// left consume their assigned values in the same order as during play.
    pub fn declared_factors(&self, base: u32) -> Vec<(String, String)> {
        let Action::Play {
            cards,
            jokers,
            factors,
        } = &self.action
        else {
            return vec![];
        };
        if self.penalty || factors.is_empty() || !(2..=36).contains(&base) {
            return vec![];
        }
        let mut wild = jokers.as_slice();
        let Ok(n) = number(cards, &mut wild, base) else {
            return vec![];
        };
        let mut result = vec![];
        let valid = evaluate_expression(&n, factors, &mut wild, base, |p, factor| {
            let value = p.to_string();
            if !result.iter().any(|(other, _)| other == &value) {
                result.push((value, chars(&factor.cards)));
            }
        });
        if valid != Ok(true) || !wild.is_empty() {
            return vec![];
        }
        result
    }

    pub(crate) fn notation(&self) -> String {
        let drawn: String = self
            .drawn
            .iter()
            .map(|c| c.chars().next().unwrap_or('?'))
            .collect();
        let mut s = self.action.notation();
        if self.action == Action::Draw {
            s = format!("D({drawn})");
        }
        if self.penalty {
            let tail = s.split_off(s.find('|').unwrap_or(s.len()));
            s.push_str(&format!(",P({drawn}){tail}"));
        }
        if self.out {
            s.push('#');
        }
        s
    }
}

// Turn a memorized pattern into a concrete play without consulting any
// hidden information. Spend real ranks before assigning a wildcard.
pub(crate) fn assemble(hand: &[String], pattern: &str) -> Option<Action> {
    let (left, right) = pattern.split_once('=').unwrap_or((pattern, ""));
    let mut h: Vec<_> = hand.iter().collect();
    let mut jokers = vec![];
    let mut take = |part: &str| -> Option<Vec<String>> {
        part.chars()
            .map(|ch| {
                let i = h.iter().position(|c| c.starts_with(ch)).or_else(|| {
                    let pos = h.iter().position(|c| *c == "X")?;
                    jokers.push("0A23456789TJQK".find(ch)? as u8);
                    Some(pos)
                })?;
                Some(h.swap_remove(i).clone())
            })
            .collect()
    };
    let cards = take(left)?;
    let factors = right
        .split('*')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut levels = s.split('^');
            Some(Factor {
                cards: take(levels.next()?)?,
                exponent: take(levels.next().unwrap_or(""))?,
                tower: levels.map(&mut take).collect::<Option<_>>()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if cards.len() == 1 && cards[0] == "X" && factors.is_empty() {
        jokers.clear();
    }
    Some(Action::Play {
        cards,
        jokers,
        factors,
    })
}

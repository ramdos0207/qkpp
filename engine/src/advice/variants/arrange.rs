//! Physical card arrangements for groups, runs and suit constraints.
use super::{obvious, param, raw_play, width};
use crate::{
    cards::{rank, suit},
    Action, Game, SystemRule,
};

fn red(s: u8) -> bool {
    matches!(s, 2 | 3)
}

// Keep the number while choosing physical copies matching the previous
// suits. A wildcard may cover a missing suit even when another suit of
// that rank is still in hand. Reserve the equation's right side first.
fn align(g: &Game, action: &Action, color: bool) -> Option<Action> {
    let Action::Play {
        cards,
        jokers,
        factors,
    } = action
    else {
        return None;
    };
    let field = &g.field.as_ref()?.cards;
    if cards.len() != field.len() {
        return None;
    }
    let mut available = g.hands[g.turn].iter().collect::<Vec<_>>();
    for c in factors
        .iter()
        .flat_map(|f| f.cards.iter().chain(&f.exponent))
    {
        let i = available.iter().position(|&other| c == other)?;
        available.swap_remove(i);
    }
    let numeric = !g.settings.is_classic() && !g.settings.is_raw();
    let wild = param(&g.settings, "suitWild") != Some(0);
    let mut selected = Vec::new();
    let mut original = jokers.iter().copied();
    let mut assigned = Vec::new();
    for (card, previous) in cards.iter().zip(field) {
        let r = match rank(card) {
            14 if numeric => original.next().unwrap_or(14),
            r => r,
        };
        let target = suit(previous);
        let i = available
            .iter()
            .position(|c| {
                rank(c) == r
                    && if wild && rank(previous) == 14 {
                        true
                    } else if color {
                        red(suit(c)) == red(target)
                    } else {
                        suit(c) == target
                    }
            })
            .or_else(|| available.iter().position(|c| wild && rank(c) == 14))
            .or_else(|| available.iter().position(|c| rank(c) == r))?;
        let used = available.swap_remove(i);
        if numeric && used == "X" && r != 14 {
            assigned.push(r);
        }
        selected.push(used.clone());
    }
    // Any remaining X values belong to the right side of the equation.
    assigned.extend(original);
    (selected != *cards).then(|| Action::Play {
        cards: selected,
        jokers: assigned,
        factors: factors.clone(),
    })
}

pub(super) fn replies(g: &Game, known: &[Action]) -> Vec<Action> {
    let Some(field) = &g.field else { return vec![] };
    let mut out = Vec::new();
    let color_first =
        param(&g.settings, "suitMatch") == Some(2) || param(&g.settings, "lockMark") == Some(1);
    for color in [color_first, !color_first] {
        for a in known
            .iter()
            .filter(|a| width(a) == field.cards.len())
            .take(64)
        {
            if let Some(b) = align(g, a, color) {
                out.push(b);
            }
        }
        if !g.settings.is_classic() {
            for low in [g.revolution, !g.revolution] {
                let mut cards = Vec::new();
                let mut stock = g.hands[g.turn].iter().collect::<Vec<_>>();
                stock.sort_by_key(|c| if low { rank(c) } else { 14 - rank(c) });
                for previous in &field.cards {
                    let target = suit(previous);
                    let Some(i) = stock
                        .iter()
                        .position(|c| {
                            if color {
                                red(suit(c)) == red(target)
                            } else {
                                suit(c) == target
                            }
                        })
                        .or_else(|| stock.iter().position(|c| rank(c) == 14))
                    else {
                        break;
                    };
                    cards.push(stock.remove(i).clone());
                }
                if cards.len() == field.cards.len() && obvious(g, &cards) {
                    out.push(raw_play(&cards));
                }
            }
        }
    }
    out
}

pub(super) fn groups(g: &Game) -> Vec<Action> {
    let hand = &g.hands[g.turn];
    let target = g.field.as_ref().map_or(0, |f| f.cards.len());
    let mut groups: [Vec<String>; 15] = Default::default();
    let mut suits: [Vec<String>; 5] = Default::default();
    let mut colors: [Vec<String>; 2] = Default::default();
    for c in hand {
        let s = suit(c);
        groups[rank(c) as usize].push(c.clone());
        if s != 0 {
            suits[s as usize].push(c.clone());
            colors[red(s) as usize].push(c.clone());
        }
    }
    let mut out = Vec::new();
    let mut offer = |group: &[String]| {
        for n in [target, group.len().min(128), 4, 3, 2] {
            if n >= 2 && n <= group.len() && obvious(g, &group[..n]) {
                out.push(raw_play(&group[..n]));
            }
        }
    };
    for group in &groups[1..] {
        offer(group);
    }
    if !g.settings.is_classic() {
        for group in suits.iter().chain(&colors) {
            offer(group);
        }
    }
    out
}

// Official staircases are already present in the regular repertoire. Also
// cover the configurable start rank, two-card runs, mixed suits and colors.
// The public settings only guide the search; the actual module decides.
pub(super) fn runs(g: &Game) -> Vec<Action> {
    let s = &g.settings;
    if !s
        .modules
        .iter()
        .any(|m| m.replaces == Some(SystemRule::Stairs))
    {
        return vec![];
    }
    let hand = &g.hands[g.turn];
    let order = match param(s, "pairRank") {
        Some(1) => [1, 3, 2],
        Some(2) => [2, 3, 1],
        _ => [3, 1, 2],
    };
    let mode = param(s, "stairSuit");
    let min = param(s, "stairMin").unwrap_or(2).clamp(2, 13) as usize;
    let wild = (param(s, "stairX").unwrap_or(13).clamp(0, 13) as usize)
        .min(hand.iter().filter(|c| *c == "X").count());
    let mut out = Vec::new();
    for first in order {
        // 0 permits any suit, 1..=4 require that suit, 5/6 are red/black.
        let groups: &[u8] = match mode {
            Some(0) => &[1, 2, 3, 4],
            Some(1) => &[5, 6],
            Some(2) => &[0],
            _ => &[0, 5, 6, 1, 2, 3, 4],
        };
        for group in groups {
            let mut by_rank = [None; 13];
            for c in hand {
                let r = rank(c);
                let t = suit(c);
                if r == 14
                    || !match *group {
                        0 => true,
                        1..=4 => t == *group,
                        5 => red(t),
                        _ => !red(t),
                    }
                {
                    continue;
                }
                by_rank[((r + 13 - first) % 13) as usize].get_or_insert(c);
            }
            for start in 0..=13 - min {
                let mut left = wild;
                let mut cards = Vec::new();
                for c in &by_rank[start..] {
                    if let Some(c) = c {
                        cards.push((*c).clone());
                    } else if left > 0 {
                        cards.push("X".into());
                        left -= 1;
                    } else {
                        break;
                    }
                    if cards.len() >= min {
                        out.push(raw_play(&cards));
                    }
                }
            }
        }
    }
    out
}

// An additional rule can reverse the usual comparison, even when the
// built-in comparator remains selected. Keep the nearest known reply on
// either side and an equal one, if possible, in the guest's shortlist.
pub(super) fn neighbors(g: &Game, list: &[Action]) -> Vec<Action> {
    use num_bigint::BigUint;
    let Some(field) = &g.field else { return vec![] };
    let target = field.cards.len();
    if !(1..=12).contains(&target) {
        return vec![];
    }
    let classic = g.settings.is_classic();
    let bound = if classic && field.value == "X" {
        BigUint::from(13u8)
    } else if let Ok(n) = field.value.parse::<BigUint>() {
        n
    } else {
        return vec![];
    };
    let origin = match param(&g.settings, "pairRank") {
        Some(1) => 1,
        Some(2) => 2,
        _ => 3,
    };
    let mut lo: Option<(BigUint, &Action)> = None;
    let mut hi: Option<(BigUint, &Action)> = None;
    let mut equal = None;
    for a in list {
        let Action::Play { cards, jokers, .. } = a else {
            continue;
        };
        if cards.len() != target {
            continue;
        }
        let n = if classic {
            BigUint::from(
                cards
                    .iter()
                    .find(|c| *c != "X")
                    .map_or(13, |c| (rank(c) + 13 - origin) % 13),
            )
        } else if let Ok(n) = crate::cards::number(cards, &mut jokers.as_slice(), g.settings.base) {
            n
        } else {
            continue;
        };
        if n < bound && lo.as_ref().is_none_or(|(current, _)| *current < n) {
            lo = Some((n, a));
        } else if n > bound && hi.as_ref().is_none_or(|(current, _)| *current > n) {
            hi = Some((n, a));
        } else if n == bound && equal.is_none() {
            equal = Some(a);
        }
    }
    [lo.map(|(_, a)| a), hi.map(|(_, a)| a), equal]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

// Do not spend a guest's entire budget on long combinations or, in a
// response, on small known primes that cannot beat the previous play.
// An ordinary comparison is a preference only: modules may override it.
pub(super) fn prioritize(g: &Game, list: &mut Vec<Action>) {
    let s = &g.settings;
    let width_hint = param(s, "maxCards")
        .or_else(|| param(s, "pairLimit"))
        .unwrap_or(128)
        .clamp(1, 128) as usize;
    let target = g.field.as_ref().map_or(0, |f| f.cards.len());
    let ordinary = !s.is_classic()
        && s.has_rule(SystemRule::NumberOrder)
        && !s
            .modules
            .iter()
            .any(|m| m.replaces == Some(SystemRule::NumberOrder));
    if ordinary && (1..=8).contains(&target) {
        if let Some(bound) = g
            .field
            .as_ref()
            .and_then(|f| f.value.parse::<num_bigint::BigUint>().ok())
        {
            list.sort_by_cached_key(|a| {
                let Action::Play { cards, jokers, .. } = a else {
                    return true;
                };
                if cards.len() != target || cards.len() == 1 && cards[0] == "X" {
                    return false;
                }
                !crate::cards::number(cards, &mut jokers.as_slice(), s.base).is_ok_and(|n| {
                    if g.revolution {
                        n < bound
                    } else {
                        n > bound
                    }
                })
            });
        }
    }
    // Parameter names are suggestions only. They do not determine whether
    // a named rule really cuts the table, reverses or adds an extra draw.
    let ends = param(s, "ends").unwrap_or_default();
    let marked = param(s, "cutRanks").unwrap_or_default()
        | param(s, "effectCards").unwrap_or_default()
        | param(s, "drawTrigger").unwrap_or_default();
    if ends != 0 || marked != 0 {
        let bit = |c: &String| 1 << rank(c).saturating_sub(1);
        list.sort_by_cached_key(|a| {
            let Action::Play { cards, .. } = a else {
                return true;
            };
            !(cards.last().is_some_and(|c| ends & bit(c) != 0)
                || cards.iter().any(|c| marked & bit(c) != 0))
        });
    }
    let mut counts = [0; 129];
    let mut keyed = std::mem::take(list)
        .into_iter()
        .map(|a| {
            let n = width(&a).min(128);
            let same = target == n;
            let round = counts[n] / if same { 5 } else { 1 };
            counts[n] += 1;
            ((n > width_hint, round, !same, std::cmp::Reverse(n)), a)
        })
        .collect::<Vec<_>>();
    keyed.sort_by_key(|(k, _)| *k);
    *list = keyed.into_iter().map(|(_, a)| a).collect();
}

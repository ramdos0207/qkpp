//! Score known legal moves and look for a route through the remaining cards.
use super::{repertoire::recall, FINISH};
use crate::{cards::rank, Action, Candidate, Game, SystemRule};
use std::collections::HashMap;

// Keep the evaluated effects until scoring is complete. The same number
// can be a special, an ordinary factor declaration or a custom play.
struct Effects {
    clears: bool,
    after_revolution: bool,
}

pub(super) fn unanswerable(g: &Game, action: &Action) -> bool {
    let Action::Play { cards, factors, .. } = action else {
        return false;
    };
    // A module may replace the width comparison. In FIFO or shuffle mode
    // the right side of an accepted equation is immediately drawable.
    if cards.len() <= 1
        || !g.settings.modules.is_empty()
        || !g.settings.has_rule(SystemRule::SameCount)
    {
        return false;
    }
    let draw = usize::from(
        g.settings.has_rule(SystemRule::Draw)
            && (g.remaining() > 0 || !factors.is_empty() && g.refill() != 0),
    );
    g.hands.iter().enumerate().all(|(i, h)| {
        i == g.turn
            || g.left.contains(&i)
            || g.rank.contains(&i)
            || g.settings.has_rule(SystemRule::PassLock) && g.passed.contains(&i)
            || h.len() + draw < cards.len()
    })
}

pub(super) fn playable_alone(g: &Game, r: u8) -> bool {
    r == 14
        || g.settings.is_classic()
        || !g.settings.has_rule(SystemRule::NumberKind)
        || g.settings.allow.iter().any(|kind| match kind.as_str() {
            "prime" => matches!(r, 2 | 3 | 5 | 7 | 11 | 13),
            "semiprime" => matches!(r, 4 | 6 | 9 | 10),
            "composite" => matches!(r, 4 | 6 | 8 | 9 | 10 | 12),
            _ => false,
        })
}

fn evaluate_move(g: &Game, a: Action, official: bool) -> Option<(i32, Candidate, Effects)> {
    let hand = &g.hands[g.turn];
    let Action::Play { cards, factors, .. } = &a else {
        return None;
    };
    let verdict = g.evaluate(g.turn, &a).ok()?;
    if verdict.penalty {
        return None;
    }
    let classic = g.settings.is_classic();
    let used = a.used();
    let left = hand.len() - used.len();
    let width = cards.len();
    let faces = used.iter().filter(|c| rank(c) > 9).count() as i32;
    let jokers = used.iter().filter(|c| rank(c) == 14).count() as i32;
    let evens = used
        .iter()
        .filter(|c| rank(c).is_multiple_of(2) && rank(c) != 14)
        .count() as i32;
    let cut = verdict.flags & (crate::rules::CLEAR | 4096) != 0;
    let ends = verdict.flags & crate::rules::END != 0;
    let flips = verdict.flags & crate::rules::FLIP != 0;
    let after_revolution = g.revolution ^ flips;
    let trump = !classic
        && g.settings.has_rule(SystemRule::SameCount)
        && g.settings.has_rule(SystemRule::NumberOrder)
        && g.settings.has_rule(SystemRule::NumberKind)
        && !after_revolution
        && g.settings.base == 10
        && g.settings.modules.is_empty()
        && high(verdict.field.value.parse().unwrap_or_default(), width);
    let can_block = unanswerable(g, &a);
    let mut score = used.len() as i32 * 90 + evens * 13 - faces * 24 - jokers * 70;
    if classic {
        score = super::variants::score::classic(g, &verdict, jokers);
    } else if !g.settings.has_rule(SystemRule::NumberKind) {
        score = used.len() as i32 * 110;
    }
    if !official && verdict.flags & 2048 != 0 && !cut {
        score += 72;
    }
    if let Some(d) = verdict.draw_for {
        let partner = g.team() && d.seat % 2 == g.turn % 2;
        score += d.count as i32 * if partner { -70 } else { 45 };
    }
    // A custom lead may hand the turn to another seat. The bounded
    // follow-up search still awards verified wins through a cut.
    if cut && !g.has_custom_lead() {
        score += 240;
    }
    if trump {
        score += 45;
    }
    if can_block {
        score += 180;
    }
    if left == 0 || ends {
        score = FINISH + if official { score } else { score.max(0) };
    }
    if left == 1 && !ends && g.settings.modules.is_empty() {
        let mut spare = hand.iter().collect::<Vec<_>>();
        for c in used {
            if let Some(i) = spare.iter().position(|x| c == *x) {
                spare.remove(i);
            }
        }
        if spare.first().is_some_and(|c| !playable_alone(g, rank(c))) {
            score -= 190;
        } else {
            score += 60;
        }
    }
    let reason = if left == 0 {
        "手札をすべて出して上がれます。"
    } else if ends {
        "この手で終了条件を満たして勝てます。"
    } else if cut {
        "場が流れ、続けて自分の手番になります。"
    } else if flips {
        "革命で場の強さが逆になります。"
    } else if can_block {
        "相手が引いても同じ枚数を返せません。"
    } else if !factors.is_empty() {
        "合成数出しで因数の札もまとめて使えます。"
    } else if trump {
        "同じ枚数で返されにくい切り札です。"
    } else if faces == 0 && !classic {
        "絵札を残しながら手札を減らせます。"
    } else {
        "手札を減らして次の上がりを狙えます。"
    };
    let reason = if official {
        reason.into()
    } else {
        super::variants::score::explain(g, &verdict, hand.len() - left)
    };
    Some((
        score,
        Candidate {
            value: verdict.field.value,
            text: a.notation(),
            action: a,
            reason,
            line: Vec::new(),
        },
        Effects {
            clears: cut || can_block,
            after_revolution,
        },
    ))
}

// A rank-count signature is enough for a standard deck. The high bit of
// each byte detects an attempted subtraction of a missing rank.
const UNDERFLOW: u128 = 0x80808080808080808080808080808080;
pub(super) fn signature<'a>(cards: impl IntoIterator<Item = &'a String>) -> u128 {
    cards.into_iter().map(|c| 1u128 << (8 * rank(c))).sum()
}

// A strong lead is still vulnerable to an exceptional composite counter.
fn high(value: u128, width: usize) -> bool {
    match width {
        2 => value >= 1213,
        3 => value >= 131311,
        4 => value >= 13111211,
        5 => value >= 1313121011,
        6 => value >= 131313121211,
        _ => false,
    }
}

fn closing(patterns: &HashMap<u128, String>, mut rest: u128, level: u8) -> Option<(&str, usize)> {
    let cut = (1u128 << 40) + (1u128 << 56);
    for count in 0..=4 {
        if let Some(text) = patterns.get(&rest) {
            return Some((text, count));
        }
        if level < 4 || rest.wrapping_sub(cut) & UNDERFLOW != 0 {
            break;
        }
        rest -= cut;
    }
    None
}

fn strategic(
    g: &Game,
    level: u8,
    ordinary_deck: bool,
    candidates: &mut [(i32, Candidate, Effects)],
) {
    let hand = &g.hands[g.turn];
    if candidates.is_empty() || hand.len() < 3 || hand.len() > 54 {
        return;
    }
    let start = signature(hand);
    let mut patterns: HashMap<u128, String> = HashMap::new();
    let mut trumps = vec![vec![]; 11];
    let threat = g
        .hands
        .iter()
        .enumerate()
        .any(|(i, h)| i != g.turn && !h.is_empty() && h.len() <= 4);
    let faces = hand.iter().filter(|c| rank(c) > 9).count();
    // At most 18 face cards (including wildcards) exist per ordinary
    // deck, regardless of who drew them.
    let unknown_faces = if ordinary_deck {
        (18 * g.hands.len().div_ceil(4)).saturating_sub(faces)
    } else {
        // Custom decks may contain arbitrary numbers of face cards.
        // Keep the plan but never claim a rank-count guarantee.
        usize::MAX
    };
    if g.field.is_none() {
        for (_, item, _) in candidates.iter() {
            let Action::Play { cards, .. } = &item.action else {
                continue;
            };
            let bits = signature(item.action.used());
            patterns.entry(bits).or_insert_with(|| item.text.clone());
            if level >= 3
                && !g.revolution
                && (2..=10).contains(&cards.len())
                && item.value.len() == 2 * cards.len()
            {
                trumps[cards.len()].push((
                    bits,
                    item.value.parse::<u128>().unwrap_or_default(),
                    item.text.clone(),
                ));
            }
        }
        for group in &mut trumps {
            group.sort_unstable_by_key(|t| std::cmp::Reverse(t.1));
            group.truncate(24);
        }
    } else if hand.len() <= 10 && level >= 2 {
        for a in recall(g, level, None) {
            patterns
                .entry(signature(a.used()))
                .or_insert_with(|| a.notation());
        }
    }
    for (score, item, effect) in candidates.iter_mut() {
        let Action::Play { cards, .. } = &item.action else {
            continue;
        };
        let left = start - signature(item.action.used());
        if left == 0 {
            continue;
        }
        let spare = hand.len() - item.action.used().len();
        let width = cards.len();
        let max = width * 2;
        let n = item.value.parse::<u128>().unwrap_or_default();
        if spare >= 2
            && [1, 3, 7, 9, 11, 13, 14]
                .iter()
                .all(|&r| left & (255u128 << (r * 8)) == 0)
        {
            *score -= 165;
        }
        let clears = effect.clears;
        let strength = if effect.after_revolution {
            max.saturating_sub(item.value.len())
        } else {
            item.value.len().saturating_sub(width)
        };
        let count_win = !effect.after_revolution && level == 5 && strength > unknown_faces;
        let strong = !effect.after_revolution && high(n, width);
        if level >= 2 && threat {
            *score += strength as i32 * 45;
        }
        if level >= 4 && g.field.is_some() {
            *score += strength as i32 * if level == 5 { 33 } else { 21 };
            if strong && spare <= 7 {
                *score += 205;
            }
        }
        if count_win {
            *score += 450;
            item.reason = "自分の絵札とジョーカーの枚数から、相手は同じ桁数に届きません。".into();
        }
        if let Some((finish, cuts)) = closing(&patterns, left, level) {
            *score += if level == 1 { 90 } else { 235 };
            if clears || strong || count_win {
                *score += 1200
            } else if level >= 2 {
                *score += strength as i32 * 50;
            }
            if level >= 2 {
                let tail = "57 → ".repeat(cuts);
                item.reason = format!("親を取れば、残りを {tail}{finish} で上がれます。");
            }
        }
        // Prefer a complete plan: lead low, hold a stronger reply of
        // identical width, then use any 57 cuts and a known finishing hand.
        let mut bonus = 0;
        let mut explanation = None;
        if let Some(group) = trumps
            .get(width)
            .filter(|_| !clears && !effect.after_revolution)
        {
            for (trump, upper, text) in group {
                if *upper <= n {
                    break;
                }
                let residue = left.wrapping_sub(*trump);
                if residue & UNDERFLOW != 0 {
                    continue;
                }
                let tail = closing(&patterns, residue, level);
                let top = high(*upper, width) || width > unknown_faces;
                let complete = tail.is_some() || residue == 0;
                let dual = width >= 3 && item.value.len() == 2 * width;
                let value = if complete {
                    (if top { 1050 } else { 505 }) + if dual { 160 } else { 0 }
                } else if top {
                    190
                } else {
                    65
                };
                if value > bonus {
                    bonus = value;
                    if complete {
                        let plan = tail.map_or_else(String::new, |(finish, cuts)| {
                            format!(" → {}{finish}", "57 → ".repeat(cuts))
                        });
                        explanation = Some(format!(
                            "同じ枚数で返す切り札を残し、{text}{plan} の順で上がる狙いです。"
                        ));
                    }
                }
            }
        }
        *score += bonus;
        if let Some(s) = explanation {
            item.reason = s;
        }
    }
}

pub(super) fn ranked(g: &Game, level: u8) -> Vec<(i32, Candidate)> {
    rank_options(g, level, true)
}

pub(super) fn known(g: &Game, level: u8) -> Vec<(i32, Candidate)> {
    rank_options(g, level, false)
}

// In a custom game the legal plays already collected by the bot are a
// useful source of short plans. Pick one pair that spends exactly the
// actual cards in hand. Recheck the sequence, including changes in public
// state, just once. Never ask a guest to search an entire continuation tree.
fn guest_plan(g: &Game, live: bool, choices: &mut [(i32, Candidate, Effects)]) {
    let hand = &g.hands[g.turn];
    if !(2..=128).contains(&hand.len()) || choices.first().is_none_or(|a| a.0 >= FINISH) {
        return;
    }
    let mut whole = hand.iter().collect::<Vec<_>>();
    whole.sort_unstable();
    let mut order = (0..choices.len())
        .filter(|&i| choices[i].2.clears || !live && i < 6)
        .collect::<Vec<_>>();
    order.sort_by_key(|&i| !choices[i].2.clears);
    for i in order {
        let first = &choices[i].1.action;
        let left = first.used();
        for (_, other, _) in choices.iter() {
            let mut combined = other.action.used();
            if combined.len() + left.len() != whole.len() {
                continue;
            }
            combined.extend_from_slice(&left);
            combined.sort_unstable();
            if combined != whole {
                continue;
            }
            if let Some(line) = super::review::pair(g, first, &other.action) {
                let (score, c, _) = &mut choices[i];
                let direct = !line.contains(&Action::Pass);
                c.line = line;
                super::review::describe_line(c);
                if direct {
                    *score += FINISH / 2;
                    choices[..=i].rotate_right(1);
                }
            }
            return;
        }
    }
}

// Live beginners may use a few extra patterns or practise harder arithmetic
// after a long stalemate. Reviews keep the selected syllabus at every move.
fn rank_options(g: &Game, level: u8, live: bool) -> Vec<(i32, Candidate)> {
    if g.finished() {
        return vec![];
    }
    // If the table has been stuck for a while the beginner tries
    // three-card arithmetic on the lead rather than endlessly drawing.
    let recall_level = if live && level <= 2 && g.log.len() > 32 && g.field.is_none() {
        3
    } else {
        level
    };
    let custom = !g.settings.modules.is_empty();
    let official = super::variants::follows_preset(&g.settings);
    // Custom comparators can reverse or replace both number and size order.
    let mut list = recall(
        g,
        recall_level,
        if custom
            || !g.settings.has_rule(SystemRule::SameCount)
            || !g.settings.has_rule(SystemRule::NumberOrder)
        {
            None
        } else {
            g.field.as_ref()
        },
    );
    if live && list.is_empty() && level <= 2 && g.field.is_none() && g.log.len() > 12 && official {
        list = recall(g, 3, None);
    }
    if !live
        && level == 1
        && !g.settings.is_classic()
        && g.settings.has_rule(SystemRule::NumberKind)
    {
        list.retain(super::repertoire::introductory);
    }
    if !official || g.settings.is_classic() {
        list = super::variants::shortlist(g, level, list);
    }
    if list.len() > 1200 {
        let mut next = std::collections::BTreeMap::new();
        list.sort_by_cached_key(|a| {
            let width = if let Action::Play { cards, .. } = a {
                cards.len()
            } else {
                0
            };
            let group = next.entry(width).or_insert(0);
            *group += 1;
            (*group, std::cmp::Reverse(width))
        });
        list.truncate(1200);
    }
    let mut candidates = list
        .into_iter()
        .filter_map(|a| evaluate_move(g, a, official))
        .collect::<Vec<_>>();
    if super::variants::prime_playbook(&g.settings) {
        strategic(g, level, official, &mut candidates);
    }
    candidates.sort_by_cached_key(|(s, c, _)| (std::cmp::Reverse(*s), c.text.clone()));
    if custom {
        guest_plan(g, live, &mut candidates);
    }
    candidates.dedup_by(|a, b| a.1.text == b.1.text);
    candidates
        .into_iter()
        .map(|(score, candidate, _)| (score, candidate))
        .collect()
}

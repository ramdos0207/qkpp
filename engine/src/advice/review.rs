//! Advice from the acting player's perspective. The caller masks other hands
//! and the draw pile before either single-position or batch review.
mod commentary;
mod explain;

use super::{
    repertoire::{endings, recall},
    strategy::{known, playable_alone, signature, unanswerable},
};
use crate::{
    cards::{letter, rank},
    Action, Candidate, Game, MoveRecord,
};

const MAX_CHOICES: usize = 6;
const MAX_LINE: usize = 32;

pub(super) fn candidates(g: &Game, level: u8) -> Vec<Candidate> {
    let mut ranked = known(g, level);
    let i = crate::events::bot::preferred(g, level, &ranked).unwrap_or_default();
    if i != 0 {
        ranked[..=i].rotate_right(1)
    }
    let official = super::variants::follows_preset(&g.settings);
    let hand = g.hands[g.turn].len();
    if !official && ranked.len() > MAX_CHOICES {
        // Custom rules may inspect suits or finish the game even with
        // cards left. Keep winning moves and compare physical cards.
        let mut sets = std::collections::HashSet::new();
        ranked.sort_by_cached_key(|(score, c)| {
            let mut used = c.action.used();
            used.sort_unstable();
            if *score >= super::FINISH {
                0
            } else if sets.insert(used.into_iter().cloned().collect::<Vec<_>>()) {
                1
            } else {
                2
            }
        });
    } else if !g.settings.is_classic() && ranked.len() > MAX_CHOICES {
        // Reordering three identical cards changes the declared number but
        // offers no new way to spend those cards. Prefer different leaves
        // without hiding an immediate win or altering the very best move.
        let mut sets = std::collections::HashSet::new();
        ranked.sort_by_cached_key(|(_, c)| {
            let used = c.action.used();
            if used.len() == hand {
                0
            } else if sets.insert(signature(used)) {
                1
            } else {
                2
            }
        });
    }
    let mut choices = ranked
        .into_iter()
        .take(MAX_CHOICES)
        .map(|(_, c)| c)
        .collect::<Vec<_>>();
    for c in &mut choices {
        if c.action.used().len() < hand {
            c.line = line(g, level, &c.action).unwrap_or_default();
        }
        if official {
            explain::candidate(g, level, c);
        } else {
            describe_line(c);
        }
    }
    choices
}

// Only one round of hypothetical passes is allowed. Beyond that point every
// intermediate move must really cut the table. All card identities come from
// our own hand, including the suits of duplicate ranks and assigned jokers.
fn lead(g: &Game, first: &Action) -> Option<(Game, Vec<Action>)> {
    let actor = g.turn;
    let mut next = g.clone();
    next.act(actor, first.clone()).ok()?;
    if next.log.last()?.penalty || !next.active(actor) {
        return None;
    }
    let mut path = vec![first.clone()];
    while next.turn != actor && !next.finished() && path.len() < MAX_LINE {
        next.act(next.turn, Action::Pass).ok()?;
        path.push(Action::Pass);
    }
    if next.finished() || next.turn != actor || next.field.is_some() || path.len() >= MAX_LINE {
        return None;
    }
    Some((next, path))
}

pub(super) fn describe_line(c: &mut Candidate) {
    if immediate(c) {
        c.reason
            .push_str("相手に手番を渡さず、残りも出し切れます。");
    } else if c.line.contains(&Action::Pass) {
        c.reason.push_str("全員がパスすれば、残りも出し切れます。");
    }
}

// The two plays have already been accepted in the original position.
// The first may change public counts, order, or the rule's internal
// conditions, so replay both in sequence before suggesting the line.
pub(super) fn pair(g: &Game, first: &Action, second: &Action) -> Option<Vec<Action>> {
    let (mut next, mut path) = lead(g, first)?;
    next.act(g.turn, second.clone()).ok()?;
    if !next.log.last()?.out {
        return None;
    }
    path.push(second.clone());
    Some(path)
}

fn line(g: &Game, level: u8, first: &Action) -> Option<Vec<Action>> {
    let remaining = g.hands[g.turn].len() - first.used().len();
    let limit = match level {
        1 => 4,
        2 => 8,
        3 => 10,
        _ => 22,
    };
    if remaining > limit {
        return None;
    }
    let (next, mut path) = lead(g, first)?;
    let mut budget = match level {
        1 | 2 => 2,
        3 => 3,
        4 => 5,
        _ => 8,
    };
    finish(&next, level, &mut budget, &mut path).then_some(path)
}

fn finish(g: &Game, level: u8, budget: &mut usize, path: &mut Vec<Action>) -> bool {
    if *budget == 0 || path.len() >= MAX_LINE {
        return false;
    }
    *budget -= 1;
    let actor = g.turn;
    let hand = &g.hands[actor];
    let mut last = endings(g, level);
    last.sort_by_cached_key(|a| a.notation());
    last.dedup();
    for action in last {
        // Semiprime and classic presets recall some invalid hands too.
        if !g.evaluate(actor, &action).is_ok_and(|v| !v.penalty) {
            continue;
        }
        let mut end = g.clone();
        if end.act(actor, action.clone()).is_ok() && end.log.last().is_some_and(|m| m.out) {
            path.push(action);
            return true;
        }
    }
    if *budget == 0 || hand.len() < 2 {
        return false;
    }
    let cuts = if g.settings.is_classic() {
        recall(g, level, None)
            .into_iter()
            .filter(|a| a.used().iter().any(|c| matches!(rank(c), 8 | 14)))
            .take(32)
            .collect::<Vec<_>>()
    } else {
        super::variants::cuts(g)
    };
    for cut in cuts {
        if *budget == 0 || cut.used().len() >= hand.len() {
            continue;
        }
        let mut next = g.clone();
        if next.act(actor, cut.clone()).is_err()
            || next.turn != actor
            || next.field.is_some()
            || !next
                .log
                .last()
                .is_some_and(|m| m.clear && !m.penalty && !m.disqualified)
        {
            continue;
        }
        path.push(cut);
        if finish(&next, level, budget, path) {
            return true;
        }
        path.pop();
    }
    false
}

fn immediate(c: &Candidate) -> bool {
    !c.line.is_empty() && !c.line.contains(&Action::Pass)
}

pub(super) fn feedback(g: &Game, m: &MoveRecord, candidates: &[Candidate]) -> (bool, String) {
    if m.action == Action::Leave || m.seat != g.turn {
        return Default::default();
    }
    if m.disqualified {
        return (
            true,
            "Xの1枚出しを3回続けたため失格です。パスやほかの出し方で連続回数をリセットできます。"
                .into(),
        );
    }
    let (mistake, advice) = tactics(g, m, candidates);
    if !super::variants::follows_preset(&g.settings) {
        return (mistake, advice);
    }
    let comment = commentary::describe(g, m, candidates, advice);
    (mistake, comment)
}

fn tactics(g: &Game, m: &MoveRecord, candidates: &[Candidate]) -> (bool, String) {
    if m.out {
        return Default::default();
    }
    if m.action == Action::Timeout {
        return (
            true,
            "持ち時間が切れました。次の手番に備えて札を選んでおけます。".into(),
        );
    }
    let hand = g.hands[g.turn].len();
    let official = super::variants::follows_preset(&g.settings);
    if let Some(c) = candidates.iter().find(|c| c.action.used().len() == hand) {
        // A cut can itself start a winning line. Custom rules can also end
        // a game without emptying a hand. Do not call those choices errors.
        if !official || m.clear && !m.penalty && matches!(m.action, Action::Play { .. }) {
            return (
                false,
                format!("手札をまとめて出すなら、{} でも上がれます。", c.text),
            );
        }
        let hand = if m.action == Action::Draw {
            "ドロー前の手札で"
        } else {
            "今の手札だけで"
        };
        return (true, format!("{hand} {} と上がれる局面でした。", c.text));
    }
    if m.penalty {
        return explain::penalty(g, m, candidates.is_empty());
    }
    if !official {
        if m.action == Action::Pass {
            if let Some(c) = candidates.iter().find(|c| immediate(c)) {
                return (
                    false,
                    format!("{} から相手に手番を渡さずに上がる手順もあります。", c.text),
                );
            }
        }
        return Default::default();
    }
    if !m.clear || m.action == Action::Pass {
        if let Some(c) = candidates.iter().find(|c| immediate(c)) {
            return (
                true,
                format!("{} から場を流し、相手に手番を渡さず上がれます。", c.text),
            );
        }
    }
    if m.action == Action::Pass && !g.settings.is_classic() {
        for c in candidates {
            if matches!(c.value.as_str(), "57" | "X")
                && g.evaluate(g.turn, &c.action)
                    .is_ok_and(|v| v.flags & crate::rules::CLEAR != 0)
            {
                return (
                    true,
                    if c.value == "X" {
                        "Xの1枚出しですぐに場を流せました。".into()
                    } else {
                        "57で場を流し、もう一度自分の手番にできました。".into()
                    },
                );
            }
        }
        if let Some(c) = candidates.iter().find(|c| unanswerable(g, &c.action)) {
            return (
                true,
                format!(
                    "{} は相手が同じ枚数をそろえられず、返されない手です。",
                    c.text
                ),
            );
        }
    }
    if !g.settings.is_classic() && matches!(m.action, Action::Play { .. }) {
        if let Some(r) = single_left(g, &m.action).filter(|&r| !playable_alone(g, r)) {
            for c in candidates {
                if let Some(s) = single_left(g, &c.action).filter(|&s| playable_alone(g, s)) {
                    return (
                        false,
                        format!(
                            "残った {} は1枚では出せません。{} なら1枚で出せる {} を残せます。",
                            letter(r),
                            c.text,
                            letter(s)
                        ),
                    );
                }
            }
        }
    }
    Default::default()
}

fn single_left(g: &Game, a: &Action) -> Option<u8> {
    let hand = &g.hands[g.turn];
    let used = a.used();
    if hand.len() != used.len() + 1 {
        return None;
    }
    let remaining = signature(hand) - signature(used);
    Some((remaining.trailing_zeros() / 8) as u8)
}

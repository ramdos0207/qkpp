//! Prefer a lead that keeps a full group or run for the next turn. Classic
//! strength and special effects come from the evaluated hand, not its text.
use crate::{
    cards::{rank, suit},
    rules::{Verdict, CLEAR, END, FLIP},
    Game, SystemRule,
};

pub(in crate::advice) fn classic(g: &Game, verdict: &Verdict, jokers: i32) -> i32 {
    let cards = &verdict.field.cards;
    let power = verdict.field.value.parse::<i32>().unwrap_or(13);
    let power = if g.revolution && power < 13 {
        12 - power
    } else {
        power
    };
    let next_out = cards.len() == 1
        && g.hands.iter().enumerate().any(|(i, h)| {
            i != g.turn
                && h.len() == 1
                && !g.left.contains(&i)
                && !g.rank.contains(&i)
                && (!g.team() || i % 2 != g.turn % 2)
        });
    let mut score = cards.len() as i32 * 120 + power * if next_out { 9 } else { -5 } - jokers * 45;
    if cards.iter().any(|c| c == "3s")
        && g.settings.has_rule(SystemRule::Spade3)
        && g.field.as_ref().is_none_or(|f| f.value != "X")
    {
        score -= 27;
    }
    let hand = &g.hands[g.turn];
    if hand.len() > 54 || hand.len() == cards.len() {
        return score;
    }
    let mut used = cards.iter().collect::<Vec<_>>();
    let mut left = Vec::new();
    for c in hand {
        if let Some(i) = used.iter().position(|&v| v == c) {
            used.swap_remove(i);
        } else {
            left.push(c);
        }
    }
    // With house rules these are useful shapes to preserve, not a claim
    // that the next move will necessarily satisfy the custom conditions.
    if left.len() <= 13 && (group(&left) || g.settings.has_rule(SystemRule::Stairs) && run(&left)) {
        score += if verdict.flags & (CLEAR | 4096) != 0 && !g.has_custom_lead() {
            1450
        } else {
            170
        };
    } else if cards.len() == 1 && left.iter().any(|c| rank(c) == rank(&cards[0])) {
        score -= 55;
    }
    score
}

fn group(cards: &[&String]) -> bool {
    let mut ranks = cards.iter().map(|c| rank(c)).filter(|&r| r < 14);
    let first = ranks.next();
    ranks.all(|r| Some(r) == first)
}

fn run(cards: &[&String]) -> bool {
    if cards.len() < 3 {
        return false;
    }
    let mut seen = [false; 13];
    let mut low = 13;
    let mut high = 0;
    let mut same = 0;
    for card in cards.iter().filter(|c| rank(c) != 14) {
        let k = ((rank(card) + 10) % 13) as usize;
        let s = suit(card);
        if seen[k] || s == 0 || same != 0 && s != same {
            return false;
        }
        same = s;
        seen[k] = true;
        low = low.min(k);
        high = high.max(k);
    }
    same != 0 && high - low < cards.len()
}

pub(in crate::advice) fn explain(g: &Game, verdict: &Verdict, used: usize) -> String {
    let width = verdict.field.cards.len();
    let left = g.hands[g.turn].len() - used;
    let flags = verdict.flags;
    let mut reasons = Vec::new();
    if used > width {
        reasons.push(format!(
            "場の{width}枚と右辺の{}枚を使います。",
            used - width
        ));
    } else if verdict.field.stair {
        reasons.push(format!("{width}枚の階段として出せます。"));
    } else if let Some(f) = &g.field {
        if f.cards.len() != width {
            reasons.push(format!("場の{}枚に{width}枚で返せます。", f.cards.len()));
        } else if f
            .cards
            .iter()
            .zip(&verdict.field.cards)
            .all(|(a, b)| suit(a) != 0 && suit(a) == suit(b))
        {
            reasons.push("場と同じ順でスートがそろいます。".into());
        }
    }
    if flags & FLIP != 0 {
        reasons.push(
            if g.revolution {
                "革命が戻ります。"
            } else {
                "革命が起きます。"
            }
            .into(),
        );
    }
    if let Some(d) = verdict.draw_for {
        if d.count > 0 {
            reasons.push(format!("席{}が山から{}枚引きます。", d.seat + 1, d.count));
        } else {
            reasons.push("山に引ける札がないため、追加のドローはありません。".into());
        }
    }
    if left == 0 {
        reasons.push("手札をすべて出して上がれます。".into());
    } else if flags & END != 0 {
        reasons.push("この手で終了条件を満たします。".into());
    } else {
        if flags & 1024 != 0 {
            reasons.push("進行方向が逆になります。".into());
        }
        if flags & (CLEAR | 4096) != 0 {
            reasons.push(
                if g.has_custom_lead() {
                    "場を流します。次の先手は設定したルールで決まります。"
                } else {
                    "場を流して続けて出せます。"
                }
                .into(),
            );
        } else if flags & 2048 != 0 {
            reasons.push("次の人を1人飛ばします。".into());
        }
        reasons.push(format!("手元には{left}枚残ります。"));
    }
    reasons.concat()
}

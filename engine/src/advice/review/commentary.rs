//! Facts about the recorded move, kept separate from the assessment of
//! alternatives. Only the actual draw may add a card to the actor's view.
use super::{explain, playable_alone, single_left, unanswerable};
use crate::{
    cards::{letter, rank},
    Action, Candidate, Game, MoveRecord,
};

pub(super) fn describe(g: &Game, m: &MoveRecord, choices: &[Candidate], advice: String) -> String {
    match &m.action {
        Action::Draw => format!("{}{advice}", draw(g, m)),
        Action::Pass if advice.is_empty() => pass(g, m, choices),
        Action::Play {
            cards,
            factors,
            jokers,
        } => {
            let mut note = if m.penalty {
                explain::penalty_reason(g, m)
            } else if g.settings.is_classic() {
                let reason = explain::classic_reason(g, &m.action);
                if reason.is_empty() && g.revolution {
                    "革命中は3が最も強く、2が最も弱い数字です。".into()
                } else {
                    reason
                }
            } else if !factors.is_empty() {
                let width = cards.len();
                let used = m.action.used().len();
                let effect = match m.value.as_str() {
                    "57" => "式を付けた57では場は流れません。",
                    "1729" => "式を付けた1729では革命は起きません。",
                    _ if factors.iter().any(|f| !f.exponent.is_empty()) => {
                        "指数の札も一緒に使いました。"
                    }
                    _ => "",
                };
                format!("{effect}場は{width}枚出しですが、右辺を含めて{used}枚使いました。")
            } else {
                number(g, m, cards, jokers)
            };
            if !advice.is_empty() {
                note.push_str(&advice);
            } else if m.penalty {
                if factors.is_empty() {
                    if let Some(other) = rearranged(g, m, cards, jokers) {
                        note.push_str(&format!("並べ替えた{other}なら素数になります。"));
                    }
                }
            } else {
                note.push_str(&continuation(g, m, choices));
            }
            note
        }
        _ => advice,
    }
}

fn continuation(g: &Game, m: &MoveRecord, choices: &[Candidate]) -> String {
    if m.out {
        return match g.hands[g.turn].len() {
            1 => "最後の1枚を出して上がりました。".into(),
            n => format!("残り{n}枚を一度に出して上がりました。"),
        };
    }
    let line = choices
        .iter()
        .find(|c| c.action == m.action)
        .map(|c| c.line.as_slice())
        .unwrap_or_default();
    let next = line
        .iter()
        .skip(1)
        .find(|a| matches!(a, Action::Play { .. }));
    if m.clear {
        return match next {
            Some(a) if line.len() == 2 => format!("続けて {} で上がれます。", notation(a)),
            Some(a) => format!("続けて {} から相手に手番を渡さず上がれます。", notation(a)),
            None => "続けて自分の手番です。".into(),
        };
    }
    if unanswerable(g, &m.action) {
        return "相手は同じ枚数をそろえられないので、親を取れます。".into();
    }
    if let Some(r) = single_left(g, &m.action) {
        let c = letter(r);
        return if playable_alone(g, r) {
            format!("親を取れば、残した{c}を1枚で出して上がれます。")
        } else {
            format!("残した{c}は1枚では出せないので、ほかの札と組み合わせる必要があります。")
        };
    }
    if let Some(a) = next {
        return format!(
            "全員がパスすれば、次は {} から上がりを狙えます。",
            notation(a)
        );
    }
    String::new()
}

fn notation(a: &Action) -> String {
    a.notation().replace('*', "×")
}

fn number(g: &Game, m: &MoveRecord, cards: &[String], jokers: &[u8]) -> String {
    let v = m.value.as_str();
    match v {
        "X" => return "ジョーカー1枚で、場の数や革命に関係なく場を流しました。".into(),
        "57" => return "57は3×19ですが、式を付けずに出すと場が流れます。".into(),
        "1729" => {
            return if g.revolution {
                "1729は7×13×19です。革命が戻り、大きい数が強くなりました。".into()
            } else {
                "1729は7×13×19です。革命が起き、小さい数が強くなりました。".into()
            }
        }
        _ if g.settings.preset == "semiprime" => return explain::semiprime(v),
        _ => {}
    }
    if let [x] = jokers {
        return format!("ジョーカーを{x}として、素数の{v}を作りました。");
    }
    if let [x, y] = jokers {
        return format!("2枚のジョーカーを順に{x}と{y}にして、素数の{v}を作りました。");
    }
    let width = cards.len();
    match (width, v) {
        (1, "13") if !g.revolution => {
            return "Kは13です。通常の1枚出しでこれを返せるのはジョーカーだけです。".into()
        }
        (1, "2") if g.revolution => {
            return "革命中の1枚出しでは2が最小で、ジョーカーだけが返せます。".into()
        }
        (2, "11") => {
            return "AAで作る11は、Jなら1枚で出せます。場の枚数に合わせて使い分けられます。".into()
        }
        (2, "1213") => return "QKは12と13をつないだ1213で、2枚で作れる最大の素数です。".into(),
        (3, "131311") => {
            return "KKJは13・13・11をつないだ131311で、3枚で作れる最大の素数です。".into()
        }
        _ => {}
    }
    if let Some(f) = &g.field {
        let prev = &f.value;
        if let (Ok(a), Ok(b)) = (prev.parse::<u64>(), v.parse::<u64>()) {
            if a.abs_diff(b) == 2 && qk_math::prime_u64(a) {
                return format!("{prev}と{v}は差が2の双子素数です。");
            }
        }
        if g.revolution {
            return format!("革命中なので、場の{prev}より小さい{v}で返しました。");
        }
        if v.len() > prev.len() {
            return format!(
                "同じ{width}枚でも、絵札を使って{}桁から{}桁に増やしました。",
                prev.len(),
                v.len()
            );
        }
    }
    if let Some(other) = rearranged(g, m, cards, jokers) {
        return format!("並べ替えた{other}も素数になります。");
    }
    // Replacing the final one-digit card preserves both the prefix and width.
    if width > 1 && rank(cards.last().unwrap()) < 10 && v.len() <= 12 {
        let stem = &v[..v.len() - 1];
        if let Ok(prefix) = stem.parse::<u64>() {
            let endings = [1, 3, 7, 9]
                .into_iter()
                .filter(|d| qk_math::prime_u64(10 * prefix + d))
                .map(|d| d.to_string())
                .collect::<Vec<_>>();
            if endings.len() == 4 {
                return format!("{stem}1・{stem}3・{stem}7・{stem}9は四つ子素数です。");
            }
            if endings.len() == 3 {
                return format!(
                    "{stem}の後ろに{}のどれを付けても素数になります。",
                    endings.join("・")
                );
            }
        }
    }
    if v.len() > 2 && v.bytes().eq(v.bytes().rev()) {
        return format!("{v}は左右どちらから読んでも同じ回文素数です。");
    }
    if width == 1 {
        return if v.len() == 2 {
            format!(
                "{}は{v}を表すので、1枚で2桁の素数になります。",
                letter(rank(&cards[0]))
            )
        } else {
            format!("{v}は1枚で出せる素数です。")
        };
    }
    if let Some(f) = &g.field {
        return format!("場の{}より大きい素数{v}で返しました。", f.value);
    }
    format!("{width}枚をつないで{}桁の素数を作りました。", v.len())
}

// Permute whole cards, including assigned joker values, never the digits
// within a face card. Six cards bound the search to 720 arrangements.
fn rearranged(g: &Game, m: &MoveRecord, cards: &[String], jokers: &[u8]) -> Option<u64> {
    if !(2..=6).contains(&cards.len()) || g.settings.allow != ["prime"] {
        return None;
    }
    let mut wild = jokers.iter();
    let mut blocks = cards
        .iter()
        .map(|c| {
            if c == "X" {
                wild.next().copied()
            } else {
                Some(rank(c))
            }
        })
        .collect::<Option<Vec<_>>>()?;
    blocks.sort_unstable_by(|a, b| b.cmp(a));
    let original = m.value.parse::<u64>().ok()?;
    let prior = g
        .field
        .as_ref()
        .map(|f| f.value.parse::<u64>())
        .transpose()
        .ok()?;
    fn find(rest: &mut [u8], prefix: u64, accept: &impl Fn(u64) -> bool) -> Option<u64> {
        if rest.is_empty() {
            return accept(prefix).then_some(prefix);
        }
        for i in 0..rest.len() {
            let r = rest[i];
            if prefix == 0 && r == 0 || rest[..i].contains(&r) {
                continue;
            }
            rest.swap(i, 0);
            let next = prefix * if r > 9 { 100 } else { 10 } + u64::from(r);
            let answer = find(&mut rest[1..], next, accept);
            rest.swap(i, 0);
            if answer.is_some() {
                return answer;
            }
        }
        None
    }
    find(&mut blocks, 0, &|n| {
        n != original
            && prior.is_none_or(|p| if g.revolution { n < p } else { n > p })
            && qk_math::prime_u64(n)
    })
}

fn draw(g: &Game, m: &MoveRecord) -> String {
    let [card] = m.drawn.as_slice() else {
        return String::new();
    };
    let mut after = g.clone();
    after.hands[g.turn].push(card.clone());
    after.deck.pop_front();
    after.drew = true;
    let size = after.hands[g.turn].len();
    let drawn = letter(rank(card));
    if let Some(f) = g.field.as_ref().filter(|f| f.cards.len() > size) {
        return format!(
            "ドローしましたが、出せる札がありませんでした。場は{}枚出しで、手札は{size}枚です。",
            f.cards.len()
        );
    }
    match crate::solve::example_play(&after) {
        Ok(None) => "ドローしましたが、出せる札がありませんでした。".into(),
        Ok(Some(a)) if a.used().len() == size => format!(
            "{drawn}を引いて、{} で上がれるようになりました。",
            notation(&a)
        ),
        Ok(Some(a)) => format!("{drawn}を引いた後は、{} を出せます。", notation(&a)),
        Err(_) => {
            if let Some(f) = &g.field {
                let width = f.cards.len();
                if size == width {
                    return format!("{drawn}を引いて場と同じ{width}枚になりました。返すには手札をすべて使います。");
                }
                let order = if g.revolution {
                    "小さい"
                } else {
                    "大きい"
                };
                return format!("{drawn}を引いて手札は{size}枚です。場の{width}枚に合わせて{}より{order}数を探します。", f.value);
            }
            if card == "X" {
                return "ジョーカーを引きました。1枚で場を流すほか、数を作るときは0〜13に使えます。".into();
            }
            if playable_alone(g, rank(card)) {
                return format!("引いた{drawn}は1枚でも出せます。");
            }
            format!("{drawn}を引いて手札が{size}枚になりました。{drawn}はほかの札と組み合わせて使います。")
        }
    }
}

fn pass(g: &Game, m: &MoveRecord, choices: &[Candidate]) -> String {
    if let Some(c) = choices.first() {
        return format!("ここでは {} を出す手もありました。", c.text);
    }
    let mut text = if let Some(f) = g
        .field
        .as_ref()
        .filter(|f| f.cards.len() > g.hands[g.turn].len())
    {
        format!(
            "場は{}枚出しで、手札が{}枚足りません。",
            f.cards.len(),
            f.cards.len() - g.hands[g.turn].len()
        )
    } else {
        match crate::solve::example_play(g) {
            Ok(Some(a)) => format!("ここでは {} を出す手もありました。", notation(&a)),
            Ok(None) if g.drew => "ドロー後も出せる札がありませんでした。".into(),
            Ok(None) => "手札から出せる札がありませんでした。".into(),
            Err(_) => "この知識の範囲では、出せる手が見つかりませんでした。".into(),
        }
    };
    if !g.drew && !g.no_draw() && g.remaining() > 0 {
        if g.field
            .as_ref()
            .is_some_and(|f| f.cards.len() > g.hands[g.turn].len() + 1)
        {
            text.push_str("1枚引いても場の枚数に届きません。");
        } else {
            text.push_str("パスの前に1枚引けました。");
        }
    } else if m.clear {
        text.push_str("このパスで場が流れました。");
    }
    text
}

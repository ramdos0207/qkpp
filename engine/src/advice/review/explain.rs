//! Short, verifiable reasons for a human reviewing a hand. Arithmetic here
//! explains a verdict already reached by the game, never selects a move.
use crate::{
    cards::number,
    rules::{CLEAR, FLIP},
    Action, Candidate, Game, MoveRecord,
};
use num_traits::ToPrimitive;

pub(super) fn candidate(g: &Game, level: u8, c: &mut Candidate) {
    let Action::Play { cards, factors, .. } = &c.action else {
        return;
    };
    let width = cards.len();
    let used = c.action.used().len();
    let left = g.hands[g.turn].len() - used;
    let classic = g.settings.is_classic();
    let explanation = if classic {
        classic_reason(g, &c.action)
    } else if !factors.is_empty() {
        let extra = used - width;
        let prefix = match c.value.as_str() {
            "57" => "式で出す57は場を流しません。",
            "1729" => "式で出す1729では革命が起きません。",
            _ => "",
        };
        format!("{prefix}場は{width}枚出しで、右辺の{extra}枚も使えます。")
    } else {
        match c.value.as_str() {
            "X" => "ジョーカー1枚で、パスを待たずに場を流せます。".to_string(),
            "57" => "57は3×19ですが、式を付けずに出すと場を流せます。".to_string(),
            "1729" => {
                if g.revolution {
                    "1729は7×13×19です。式を付けずに出すと革命が戻ります。".to_string()
                } else {
                    "1729は7×13×19です。式を付けずに出すと革命になります。".to_string()
                }
            }
            _ if g.settings.preset == "semiprime" => semiprime(&c.value),
            _ => prime(g, level, width, &c.value),
        }
    };
    let plan = if left == 0 {
        "手札をすべて出して上がれます。".to_string()
    } else if super::immediate(c) {
        "相手に手番を渡さず、残りも出し切れます。".to_string()
    } else if c.reason.contains("切り札を残し") {
        c.reason.clone()
    } else if c.line.contains(&Action::Pass) {
        if super::unanswerable(g, &c.action) {
            format!("相手は同じ枚数をそろえられず、親を取って残り{left}枚を出し切れます。")
        } else {
            format!("全員がパスすれば、残り{left}枚を出し切れます。")
        }
    } else if super::unanswerable(g, &c.action) {
        "相手が同じ枚数をそろえられないので、親を取れます。".to_string()
    } else if !explanation.is_empty()
        && (left == 1
            || !factors.is_empty()
            || matches!(c.value.as_str(), "57" | "1729" | "X")
            || classic)
    {
        format!("手元には{left}枚残ります。")
    } else {
        c.reason.clone()
    };
    c.reason = format!("{explanation}{plan}");
}

pub(super) fn classic_reason(g: &Game, action: &Action) -> String {
    let Ok(v) = g.evaluate(g.turn, action) else {
        return String::new();
    };
    let mut text = if v.field.stair {
        "同じマークで数が続く階段です。".to_string()
    } else if v.field.value == "X" {
        "ジョーカーは革命中も最強ですが、スペードの3で返されます。".to_string()
    } else if v.field.cards.len() > 1 {
        format!("同じ強さの札を{}枚まとめて出せます。", v.field.cards.len())
    } else {
        String::new()
    };
    if v.flags & FLIP != 0 {
        text.push_str(if g.revolution {
            "革命が戻ります。"
        } else {
            "革命が起きます。"
        });
    }
    if v.flags & CLEAR != 0 {
        text.push_str(if v.field.cards[0] == "3s" && v.field.cards.len() == 1 {
            "スペードの3でジョーカーを返し、場を流せます。"
        } else {
            "8切りで場を流せます。"
        });
    }
    text
}

fn prime(g: &Game, level: u8, width: usize, value: &str) -> String {
    let tip = match (width, value) {
        (2, "1213") => "QKは12と13をつないだ1213で、2枚で作れる最大の素数です。",
        (3, "131311") => "KKJは絵札3枚で作る6桁の素数です。",
        (4, "13111211") => "KJQJは絵札4枚で作る8桁の素数です。",
        _ => "",
    };
    if !tip.is_empty() {
        return if g.revolution {
            format!("{tip}革命中は小さい数に返されます。")
        } else {
            tip.into()
        };
    }
    if let Some(f) = &g.field {
        if g.revolution {
            return format!("革命中なので、{}より小さい{value}で返せます。", f.value);
        }
        if level <= 2 && value.len() > f.value.len() {
            return format!(
                "同じ{width}枚でも、絵札を使うと{}より桁数を増やせます。",
                f.value
            );
        }
    }
    if level <= 2 {
        let Ok(n) = value.parse::<u64>() else {
            return String::new();
        };
        if width == 1 {
            return format!("{value}は1枚で出せる素数です。");
        }
        if n < 31 * 31 {
            let primes = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31];
            let count = primes.partition_point(|p| p * p <= n);
            let checks = primes[..count]
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join("・");
            let next = primes[count];
            return format!("{value}は{checks}で割り切れず、次の素数の2乗（{next}×{next}）より小さいので素数です。");
        }
    }
    String::new()
}

pub(super) fn semiprime(value: &str) -> String {
    // Only explain small semiprimes by trying a divisor. Avoid expensive
    // factorization during a batch review.
    if let Ok(n @ 4..=1_000_000) = value.parse::<u64>() {
        if let Some(p) = (2..)
            .take_while(|p| p * p <= n)
            .find(|p| n.is_multiple_of(*p))
        {
            return format!("{n}は素数2つの積 {p}×{} です。", n / p);
        }
    }
    "素数2つの積になる半素数です。".into()
}

pub(super) fn penalty(g: &Game, m: &MoveRecord, no_known_play: bool) -> (bool, String) {
    let Action::Play { factors, .. } = &m.action else {
        return Default::default();
    };
    let drawn = m.drawn.len();
    if !super::super::variants::follows_preset(&g.settings) || g.settings.is_classic() {
        return (
            false,
            format!("この卓では誤宣言になりました。追加で引いた札は{drawn}枚です。"),
        );
    }
    let hand = g.hands[g.turn].len();
    let used = m.action.used().len();
    let full = hand == used;
    // A partial formula or a draw pile smaller than the penalty can also
    // be intentional. We never inspect the newly drawn cards to decide.
    let possible_refill = g.settings.preset == "standard"
        && drawn > 0
        && ((!factors.is_empty() && used >= 6)
            || (used >= 5 && used * 2 >= hand)
            || (g.field.is_some() && g.drew && used >= 3)
            || (no_known_play && (g.drew || used >= 2)));
    if possible_refill {
        let cost = if g
            .hands
            .iter()
            .enumerate()
            .any(|(i, h)| i != g.turn && g.active(i) && h.len() <= 2)
        {
            "相手の残りが少なく、次の手番が来ない可能性もあります。"
        } else {
            "手番を譲る代わりに、次に同じ枚数で返す切り札を探せます。"
        };
        return (false, format!(
            "誤宣言で手札が{hand}枚から{}枚になりました。補充を狙う「カマトト」の可能性があります。{cost}",
            hand + drawn
        ));
    }
    if full && hand >= 7 && factors.is_empty() {
        return (
            false,
            if drawn == 0 {
                "全出しは誤宣言でした。引ける札がなく、手札は増えていません。".into()
            } else {
                format!("全出しは誤宣言でした。増えた{drawn}枚を含めて、次に使える絵札を数えてみましょう。")
            },
        );
    }
    (true, String::new())
}

// A missed win or a possible deliberate refill still deserves the arithmetic
// behind the penalty. Keep it independent of the tactical assessment.
pub(super) fn penalty_reason(g: &Game, m: &MoveRecord) -> String {
    let Action::Play { factors, .. } = &m.action else {
        return String::new();
    };
    if g.settings.is_classic() {
        return String::new();
    }
    if !factors.is_empty() {
        wrong_formula(&m.action)
            .unwrap_or_else(|| "式が成立しません。右辺の素因数と指数を確かめましょう。".into())
    } else if matches!(g.settings.preset.as_str(), "composite" | "semiprime") {
        product_hint(&m.value, g.settings.preset == "semiprime")
    } else {
        wrong_prime(&m.value)
    }
}

fn product_hint(value: &str, semi: bool) -> String {
    if value == "1" {
        return "1は素数の積に分けられません。ほかの札と組み合わせましょう。".into();
    }
    if let Ok(mut n @ 2..=1_000_000) = value.parse::<u64>() {
        let mut factors = Vec::new();
        for p in 2.. {
            if p * p > n {
                break;
            }
            while n.is_multiple_of(p) {
                factors.push(p.to_string());
                n /= p;
            }
        }
        if n > 1 {
            factors.push(n.to_string());
        }
        if factors.len() == 1 {
            return if semi {
                format!("{value}は素数です。半素数には素数がもう1つ必要です。")
            } else {
                format!("{value}は素数です。合成数出しには素数を2つ以上掛けた数を使います。")
            };
        }
        if factors.len() <= 6 {
            let product = factors.join("×");
            return if semi {
                format!(
                    "{value}は{product}です。素数が{}個あるので半素数になりません。",
                    factors.len()
                )
            } else {
                format!("{value}は{product}です。合成数出しには右辺の札も必要です。")
            };
        }
    }
    if semi {
        "素数2つの積になる数が必要です。同じ素数を2回使う平方数でも構いません。".into()
    } else {
        "特殊役を除き、合成数と素因数分解の式を一緒に出してください。".into()
    }
}

fn wrong_prime(value: &str) -> String {
    if value == "1" {
        return "1は素数ではありません。ほかの札と組み合わせましょう。".into();
    }
    // 1000 ≡ -1 modulo 7, 11 and 13. Use the same signed difference
    // as the learning tool, even for a declaration too long for u128.
    let digits = value.as_bytes();
    if digits.len() >= 4 {
        let difference: i32 = digits
            .rchunks(3)
            .enumerate()
            .map(|(i, block)| {
                let n = block.iter().fold(0, |n, b| n * 10 + i32::from(b - b'0'));
                if i % 2 == 0 {
                    n
                } else {
                    -n
                }
            })
            .sum();
        if let Some(p) = [7, 11, 13].into_iter().find(|p| difference % p == 0) {
            return format!("{p}の倍数です（1001チェック：{difference}）。");
        }
    }
    let sum: u32 = digits.iter().map(|b| u32::from(b - b'0')).sum();
    let n = value.parse::<u128>().ok();
    let (p, hint) = match digits.last() {
        Some(b'0' | b'2' | b'4' | b'6' | b'8') => (2, "末尾が偶数なので2の倍数です。".to_string()),
        _ if sum.is_multiple_of(3) => {
            return format!(
                "各桁の和が{sum}なので3の倍数です。並べ替えても各桁の和は変わりません。"
            )
        }
        Some(b'5') => (5, "末尾が5なので5の倍数です。".to_string()),
        _ => {
            if let Some(n) = n {
                let r = n.isqrt();
                if r * r == n {
                    return format!("{n}は{r}×{r}で、平方数です。");
                }
                if let Some(p) = (7..=997)
                    .step_by(2)
                    .find(|p| *p < n && n.is_multiple_of(*p))
                {
                    return format!("{p}の倍数です。{n}は{p}×{}に分けられます。", n / p);
                }
            }
            return "素数ではありません。判定ツールで素因数を確認してみましょう。".into();
        }
    };
    if let Some(n) = n.filter(|n| *n < 1_000_000) {
        format!("{hint}{n}は{p}×{}に分けられます。", n / p)
    } else {
        hint
    }
}

fn wrong_formula(action: &Action) -> Option<String> {
    let Action::Play {
        cards,
        jokers,
        factors,
    } = action
    else {
        return None;
    };
    let mut wild = jokers.as_slice();
    let left = number(cards, &mut wild, 10).ok()?.to_u128()?;
    let mut right = 1u128;
    for f in factors {
        let p = number(&f.cards, &mut wild, 10).ok()?.to_u64()?;
        if !qk_math::prime_u64(p) {
            return Some(format!(
                "右辺の{p}は素数ではありません。素因数まで分けましょう。"
            ));
        }
        let Some(exp) = f.power(&mut wild, 10).ok()? else {
            return Some("指数は各段を2以上にして、右から計算した値を確認してください。".into());
        };
        right = right.checked_mul(u128::from(p).checked_pow(exp)?)?;
    }
    if left == right {
        Some("式の左辺は合成数にします。素数なら右辺を付けずに出せます。".into())
    } else {
        Some(format!(
            "左辺は{left}、右辺の積は{right}で、等しくありません。"
        ))
    }
}

//! A limited repertoire, not an oracle. The bot scores only the current
//! player's cards, public counts and table. No search reads undealt cards.
use crate::{
    cards::{assemble, chars, rank, suit},
    Action, Candidate, Game, Review,
};
use rand::{seq::SliceRandom, Rng};
use std::{collections::HashMap, sync::OnceLock};

const FINISH: i32 = 100_000;
const TRUMPS: &str = "KKJ KQK KJQJ KJTK KTQJ KKQKJ KKQTJ KKJTJ KQKKJ KQKQJ KQKJK KQKTJ KQQKJ
KKKKTJ KKKQQJ KKKTJK KKKTTJ KKQQQJ KKQQTJ KKQJJJ KKQTJJ
KKKKQTJ KKKQQQJ KKKQQJJ KKKQQTK KKKQTJK KKKJQQJ KKKJJJJ KKKJTQJ
KKKKQQTJ KKKKJJQJ KKKKJTJJ KKKQKQTJ KKKQKTTJ KKKQQTJK KKKQJTQJ KKKQTQTJ
KKKKQJJQJ KKKKQTQTJ KKKKJQTJJ KKKKJTQTJ KKKKTJTQJ KKKKTTQQJ KKKQKJQJJ KKKQKTQTJ";

struct Pattern {
    text: String,
    level: u8,
    value: u64,
}

fn book() -> &'static [Pattern] {
    static BOOK: OnceLock<Vec<Pattern>> = OnceLock::new();
    BOOK.get_or_init(|| {
        fn expand(prefix: &mut String, n: u64, book: &mut Vec<Pattern>) {
            let len = prefix.len();
            if qk_math::prime_u64(n) {
                // Approximate finite recall. A stable subset of long three-
                // and four-card patterns is retained at each level.
                let level = match (len, n) {
                    (_, 0..=99) | (1..=2, 100..=999) => 1,
                    (1..=2, _) | (_, 100..=299) => 2,
                    (_, 300..=999) => {
                        if n % 5 != 1 {
                            2
                        } else {
                            3
                        }
                    }
                    (3, _) if n % 4 == 1 => 3,
                    (3, _) => 4,
                    (4, _) if n % 11 == 1 => 3,
                    (4, _) if n % 7 < 3 => 4,
                    _ => 5,
                };
                book.push(Pattern {
                    text: prefix.clone(),
                    level,
                    value: n,
                });
            }
            if len >= 4 {
                return;
            }
            for r in (1..=13).rev() {
                prefix.push(crate::cards::letter(r));
                expand(prefix, n * if r >= 10 { 100 } else { 10 } + r as u64, book);
                prefix.pop();
            }
        }
        let mut patterns = vec![];
        expand(&mut String::new(), 0, &mut patterns);
        patterns.sort_by_key(|p| (p.level, p.text.len(), p.value));
        patterns
    })
}

fn classic_moves(hand: &[String]) -> Vec<Action> {
    let mut moves = vec![];
    let mut add = |cards: Vec<String>| {
        moves.push(Action::Play {
            cards,
            jokers: vec![],
            factors: vec![],
        })
    };
    let jokers = hand
        .iter()
        .filter(|c| *c == "X")
        .take(13)
        .cloned()
        .collect::<Vec<_>>();
    for k in 1..=14 {
        let mut group = hand
            .iter()
            .filter(|c| rank(c) == k)
            .take(32)
            .cloned()
            .collect::<Vec<_>>();
        if group.is_empty() {
            continue;
        }
        if k != 14 {
            group.extend(jokers.iter().cloned());
        }
        for i in 1..=group.len() {
            add(group[..i].to_vec());
        }
        if k == 3 && hand.iter().any(|c| c == "3s") {
            add(vec!["3s".into()]);
        }
    }
    for s in 1..=4 {
        for start in 0..11 {
            let mut run = vec![];
            let mut left = jokers.iter();
            for i in start..13 {
                if let Some(card) = hand
                    .iter()
                    .find(|c| suit(c) == s && (rank(c) + 10) % 13 == i)
                    .or_else(|| left.next())
                {
                    run.push(card.clone());
                    if run.len() >= 3 {
                        add(run.clone());
                    }
                } else {
                    break;
                }
            }
        }
    }
    moves
}

fn alternatives(hand: &[String], limit: usize) -> Vec<Action> {
    fn visit(hand: &[String], prefix: &mut Vec<String>, out: &mut Vec<Action>, limit: usize) {
        if !prefix.is_empty() {
            out.push(Action::Play {
                cards: prefix.clone(),
                jokers: vec![],
                factors: vec![],
            });
        }
        if prefix.len() == limit {
            return;
        }
        for (i, c) in hand.iter().enumerate() {
            if c == "X" || (i > 0 && rank(&hand[i - 1]) == rank(c)) {
                continue;
            }
            let mut rest = hand.to_vec();
            rest.remove(i);
            prefix.push(c.clone());
            visit(&rest, prefix, out, limit);
            prefix.pop();
        }
    }
    let mut h = hand.to_vec();
    h.sort();
    let mut counts = [0; 15];
    h.retain(|c| {
        let index = rank(c) as usize;
        counts[index] += 1;
        counts[index] <= limit
    });
    let mut moves = vec![];
    if hand.iter().any(|c| c == "X") {
        moves.push(assemble(hand, "X").unwrap());
    }
    visit(&h, &mut vec![], &mut moves, limit);
    moves
}

fn recall(g: &Game, level: u8, field: Option<&crate::Field>) -> Vec<Action> {
    let hand = &g.hands[g.turn];
    if g.settings.preset == "classic" {
        return classic_moves(hand);
    }
    if g.settings.base != 10 || !g.settings.allow.iter().any(|a| a == "prime") {
        return alternatives(hand, if level > 1 { 3 } else { 2 });
    }
    let mut available = [0_u16; 15];
    for c in hand {
        available[rank(c) as usize] += 1;
    }
    let mut moves = vec![];
    let mut offer = |pattern: &str| {
        let used = pattern.split('=').next().unwrap().len();
        if field.is_some_and(|f| f.cards.len() != used) {
            return;
        }
        if let Some(action) = assemble(hand, pattern) {
            moves.push(action);
        }
    };
    for pattern in [
        "X", "57", "A729", "4=2^2", "6=2*3", "8=2^3", "T=2*5", "Q=2*2*3", "QK", "QTA", "QT7",
        "QT9", "88A", "883", "887",
    ] {
        offer(pattern)
    }
    if level >= 2 {
        for pattern in [
            "9=3^2", "Q=2^2*3", "A6=2^4", "A4=2*7", "25=5^2", "KKJ", "KJQJ",
        ] {
            offer(pattern)
        }
    }
    if level >= 3 {
        for pattern in "4=2^2 8=2*2*2 A4=2*7 A5=3*5 A6=2^4 A8=2*3^2 2A=3*7 25=5^2 27=3^3 32=2^5 35=5*7 49=7^2 64=2^6 8A=3^4 A28=2^7 256=2^8 5A2=2^9 32768=2^A5 2T=2*3*5*7".split_whitespace(){offer(pattern)}
    }
    if level >= 4 {
        for pattern in [
            "KKQ=2^4*29*283",
            "KKKQ=2^4*3*273569",
            "KKJQ=2^3*A64K89",
            "KKJK=29*452797",
            "KKQK=3*379*J549",
            "KQJK=683*A92J",
        ] {
            offer(pattern)
        }
        for pattern in TRUMPS.split_whitespace() {
            offer(pattern)
        }
    }
    for p in book().iter().take_while(|p| p.level <= level) {
        if p.text.len() > hand.len()
            || (p.text.len() == 1 && available[rank(&p.text) as usize] == 0)
        {
            continue;
        }
        if let Some(f) = field {
            if p.text.len() != f.cards.len() || f.value == "X" {
                continue;
            }
            let bound = f.value.parse::<u64>().unwrap_or(u64::MAX);
            if if g.revolution {
                p.value >= bound
            } else {
                p.value <= bound
            } {
                continue;
            }
        }
        let mut count = available;
        let possible = p.text.bytes().all(|b| {
            let r = match b {
                b'A' => 1,
                b'T' => 10,
                b'J' => 11,
                b'Q' => 12,
                b'K' => 13,
                _ => b - b'0',
            } as usize;
            let x = if count[r] != 0 { r } else { 14 };
            if count[x] == 0 {
                return false;
            }
            count[x] -= 1;
            true
        });
        if possible {
            offer(&p.text);
        }
    }
    moves
}

fn evaluate_move(g: &Game, a: Action) -> Option<(i32, Candidate)> {
    let hand = &g.hands[g.turn];
    let Action::Play { cards, factors, .. } = &a else {
        return None;
    };
    let verdict = g.evaluate(g.turn, &a).ok()?;
    if verdict.penalty {
        return None;
    }
    let classic = g.settings.preset == "classic";
    let used = a.used();
    let left = hand.len() - used.len();
    let width = cards.len();
    let faces = used.iter().filter(|c| rank(c) > 9).count() as i32;
    let jokers = used.iter().filter(|c| rank(c) == 14).count() as i32;
    let evens = used
        .iter()
        .filter(|c| rank(c).is_multiple_of(2) && rank(c) != 14)
        .count() as i32;
    let cut = verdict.flags & crate::rules::CLEAR != 0;
    let trump = matches!(
        chars(cards).as_str(),
        "KKJ" | "KJQJ" | "KKQKJ" | "KKKKTJ" | "KKKQQJ"
    );
    let can_block =
        g.hands.iter().enumerate().all(|(i, h)| {
            i == g.turn || h.len() + usize::from(!classic && g.remaining() > 0) < width
        });
    let mut score = used.len() as i32 * 90 + evens * 13 - faces * 24 - jokers * 70;
    if classic {
        score = used.len() as i32 * 120 - (verdict.field.value.parse::<i32>().unwrap_or(13)) * 3;
    }
    if cut {
        score += 240;
    }
    if trump {
        score += 45;
    }
    if can_block {
        score += 180;
    }
    if left == 0 {
        score += FINISH;
    }
    if left == 1 {
        let mut spare = hand.iter().collect::<Vec<_>>();
        for c in used {
            if let Some(i) = spare.iter().position(|x| c == *x) {
                spare.remove(i);
            }
        }
        if !classic
            && spare
                .first()
                .is_some_and(|c| !matches!(rank(c), 2 | 3 | 5 | 7 | 11 | 13 | 14))
        {
            score -= 190;
        } else {
            score += 60;
        }
    }
    let reason = if left == 0 {
        "手札をすべて出して上がれます。"
    } else if cut {
        "場が流れ、続けて好きな枚数で出せます。"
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
    Some((
        score,
        Candidate {
            value: verdict.field.value,
            text: a.notation(),
            action: a,
            reason: reason.into(),
        },
    ))
}

// A rank-count signature is enough for a standard deck. The high bit of
// each byte detects an attempted subtraction of a missing rank.
const UNDERFLOW: u128 = 0x80808080808080808080808080808080;
fn signature<'a>(cards: impl IntoIterator<Item = &'a String>) -> u128 {
    cards.into_iter().map(|c| 1u128 << (8 * rank(c))).sum()
}

fn strategic(g: &Game, level: u8, candidates: &mut [(i32, Candidate)]) {
    let hand = &g.hands[g.turn];
    if candidates.is_empty() || hand.len() < 3 || hand.len() > 54 {
        return;
    }
    let start = signature(hand);
    let mut patterns: HashMap<u128, String> = HashMap::new();
    let mut trumps = vec![];
    let threat = g
        .hands
        .iter()
        .enumerate()
        .any(|(i, h)| i != g.turn && !h.is_empty() && h.len() <= 4);
    if g.field.is_none() {
        for (_, item) in candidates.iter() {
            let Action::Play { cards, .. } = &item.action else {
                continue;
            };
            let bits = signature(item.action.used());
            patterns.entry(bits).or_insert_with(|| item.text.clone());
            if level >= 3
                && !g.revolution
                && cards.len() >= 3
                && item.value.len() == 2 * cards.len()
            {
                trumps.push((
                    bits,
                    cards.len(),
                    item.value.parse::<u64>().unwrap_or_default(),
                    item.text.clone(),
                ));
            }
        }
        trumps.sort_unstable_by_key(|t| std::cmp::Reverse(t.2));
        trumps.truncate(48);
    } else if hand.len() <= 10 && level >= 2 {
        for a in recall(g, level, None) {
            patterns
                .entry(signature(a.used()))
                .or_insert_with(|| a.notation());
        }
    }
    for (score, item) in candidates.iter_mut() {
        let Action::Play { cards, .. } = &item.action else {
            continue;
        };
        let left = start - signature(item.action.used());
        if left == 0 {
            continue;
        }
        let spare = hand.len() - item.action.used().len();
        let max = cards.len() * 2;
        let n = item.value.parse::<u64>().unwrap_or_default();
        // Avoid stranding an all-even remainder with no usable last digit.
        if spare >= 2
            && [1, 3, 7, 9, 11, 13, 14]
                .iter()
                .all(|&r| left & (255u128 << (r * 8)) == 0)
        {
            *score -= 165;
        }
        let clears = item.value == "57"
            || g.hands
                .iter()
                .enumerate()
                .all(|(i, h)| i == g.turn || h.len() + 1 < cards.len());
        let absolute =
            !g.revolution && matches!(item.value.as_str(), "131311" | "13111211" | "1313121311");
        let strength = if g.revolution {
            max.saturating_sub(item.value.len())
        } else {
            item.value.len().saturating_sub(cards.len())
        };
        if level >= 2 && threat {
            *score += strength as i32 * 45;
        }
        if let Some(finish) = patterns.get(&left) {
            *score += if level == 1 { 90 } else { 235 };
            if clears || absolute {
                *score += 1200
            } else if level >= 2 {
                *score += strength as i32 * 50;
            }
            if level >= 2 {
                item.reason = format!("親を取れば、残りを {finish} で上がれます。");
            }
        }
        // A same-width low lead leaves a high answer, ideally followed by
        // a known immediate finish. This is particularly useful with KJQJ.
        for (trump, width, high, text) in &trumps {
            if *width != cards.len() || *high <= n || clears {
                continue;
            }
            let residue = left.wrapping_sub(*trump);
            if residue & UNDERFLOW != 0 {
                continue;
            }
            let complete = residue == 0 || patterns.contains_key(&residue);
            let top = matches!(*high, 131311 | 13111211 | 1313121311);
            *score += if complete {
                if top {
                    825
                } else {
                    505
                }
            } else if top {
                190
            } else {
                65
            };
            if complete && !absolute {
                item.reason = format!("同じ枚数の切り札 {text} を手元に残して、返しに備えます。");
            }
            break;
        }
    }
}

fn ranked(g: &Game, level: u8) -> Vec<(i32, Candidate)> {
    if g.finished() {
        return vec![];
    }
    // If the table has been stuck for a while the beginner tries
    // three-card arithmetic on the lead rather than endlessly drawing.
    let recall_level = if level <= 2 && g.log.len() > 32 && g.field.is_none() {
        3
    } else {
        level
    };
    let custom = !g.settings.modules.is_empty();
    // Custom comparators can reverse or replace both number and size order.
    let mut list = recall(
        g,
        recall_level,
        if custom { None } else { g.field.as_ref() },
    );
    if list.is_empty()
        && level <= 2
        && g.field.is_none()
        && g.log.len() > 12
        && g.settings.official()
    {
        list = recall(g, 3, None);
    }
    if custom || list.len() > 1200 {
        // Interleave hand widths so a restrictive rule (e.g. one card
        // only) cannot leave the entire shortlist full of illegal moves.
        if custom {
            for c in &g.hands[g.turn] {
                list.push(Action::Play {
                    cards: vec![c.clone()],
                    jokers: vec![],
                    factors: vec![],
                });
            }
        }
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
        list.truncate(if custom { 20 } else { 1200 });
        if custom {
            list.splice(0..0, crate::rules::suggestions(g));
            list.truncate(28);
        }
    }
    let mut candidates = list
        .into_iter()
        .filter_map(|a| evaluate_move(g, a))
        .collect::<Vec<_>>();
    if g.settings.official()
        && matches!(
            g.settings.preset.as_str(),
            "standard" | "beginner" | "extended"
        )
    {
        strategic(g, level, &mut candidates);
    }
    candidates.sort_by_cached_key(|(s, c)| (std::cmp::Reverse(*s), c.text.clone()));
    candidates.dedup_by(|a, b| a.1.text == b.1.text);
    candidates
}

// A human all-in may fail. Test only the final digit, the digit sum and
// (at the strongest level) the 1001 check, never primality.
fn speculative(g: &Game, level: u8, rng: &mut impl Rng) -> Option<Action> {
    let hand = &g.hands[g.turn];
    if level < 4
        || g.field.is_some()
        || !(7..=14).contains(&hand.len())
        || !g.settings.official()
        || !matches!(g.settings.preset.as_str(), "standard" | "extended")
        || g.log.iter().any(|r| r.seat == g.turn && r.penalty)
    {
        return None;
    }
    let mut cards = hand.clone();
    for _ in 0..24 {
        cards.shuffle(rng);
        let mut jokers = vec![];
        let mut n = 0_u128;
        for c in &cards {
            let mut r = rank(c);
            if r == 14 {
                r = rng.gen_range(1..=13);
                jokers.push(r);
            }
            n = n * if r >= 10 { 100 } else { 10 } + r as u128;
        }
        if !matches!(n % 10, 1 | 3 | 7 | 9) || n.is_multiple_of(3) {
            continue;
        }
        if level >= 5 && [7, 11, 13].iter().any(|k| (n % 1001).is_multiple_of(*k)) {
            continue;
        }
        return Some(Action::Play {
            cards,
            jokers,
            factors: vec![],
        });
    }
    None
}

impl Game {
    pub fn candidates(&self) -> Vec<Action> {
        ranked(self, 5).into_iter().map(|(_, c)| c.action).collect()
    }
    pub fn bot(&self, level: u8) -> (Action, u64) {
        self.bot_with_rng(level, &mut rand::thread_rng())
    }

    /// Deterministic policy testing when supplied with a seeded RNG.
    pub fn bot_with_rng(&self, level: u8, rng: &mut impl Rng) -> (Action, u64) {
        let level = level.clamp(1, 5);
        let options = ranked(self, level);
        let can_draw = !self.drew && self.remaining() > 0 && !self.no_draw() && !self.finished();
        let n = self.hands[self.turn].len();
        let extra = self.additional();
        if extra != 0
            && options
                .first()
                .is_none_or(|(_, best)| best.action.used().len() < n)
        {
            // Preserve the best play. Shed an unmatched card first,
            // prioritizing even ranks that cannot be played alone.
            let mut reserved = options
                .first()
                .map(|(_, best)| best.action.used())
                .unwrap_or_default();
            let card = self.hands[self.turn]
                .iter()
                .filter(|card| {
                    if let Some(i) = reserved.iter().position(|c| c == card) {
                        reserved.swap_remove(i);
                        false
                    } else {
                        true
                    }
                })
                .min_by_key(|c| match rank(c) {
                    4 | 6 | 8 | 10 | 12 => 0,
                    1 | 9 => 1,
                    2 | 3 | 5 | 7 => 2,
                    _ => 3,
                });
            if let Some(c) = card {
                let cards = vec![c.clone()];
                let action = if extra & 32 != 0 {
                    Action::Give { cards }
                } else {
                    Action::Discard { cards }
                };
                return (action, 750 + rng.gen_range(0..430));
            }
        }
        // A draw before the first speculative play both fixes multiples of
        // three and offers twelve more cards on a failed declaration.
        let prepare = level >= 4
            && can_draw
            && n == 11
            && self.field.is_none()
            && options.first().is_none_or(|o| o.0 < 450)
            && self.settings.official()
            && matches!(self.settings.preset.as_str(), "standard" | "extended")
            && !self
                .log
                .iter()
                .any(|m| m.seat == self.turn && matches!(m.action, Action::Play { .. }));
        let all = if !prepare
            && options.first().is_none_or(|o| o.0 < 450)
            && rng.gen_ratio(if level == 5 { 3 } else { 1 }, 4)
        {
            speculative(self, level, rng)
        } else {
            None
        };
        let a = if prepare {
            Action::Draw
        } else if let Some(a) = all {
            a
        } else if let Some(best) = options.first() {
            let similar = options
                .iter()
                .take(6)
                .take_while(|(score, _)| best.0 - score <= i32::from(5 - level) * 18)
                .count();
            options[rng.gen_range(0..similar)].1.action.clone()
        } else if can_draw {
            Action::Draw
        } else {
            Action::Pass
        };
        let digits = a
            .used()
            .iter()
            .map(|c| if rank(c) >= 10 { 2 } else { 1 })
            .sum::<u64>();
        let ms = 550 + digits.min(16) * 145 + rng.gen_range(0..430);
        (a, ms)
    }

    pub fn review(&self, index: usize) -> Review {
        let g = self.at(index);
        let public = g.bot_position();
        let visible_seats = public
            .hands
            .iter()
            .enumerate()
            .filter_map(|(seat, h)| {
                (seat == g.turn || h.first().is_some_and(|c| c != "?")).then_some(seat)
            })
            .collect();
        let candidates = ranked(&public, 5)
            .into_iter()
            .take(6)
            .map(|(_, c)| c)
            .collect::<Vec<_>>();
        let (mistake,comment)=self.log.get(index).map_or((false,""), |m|{
            if m.action==Action::Leave || m.out || m.seat!=g.turn {return (false,"")}
            let hand=g.hands[g.turn].len();
            if candidates.iter().any(|c|c.action.used().len()==hand){
                return (true,"今の手札だけで上がれる手がありました。候補の札の並びを確認してください。")
            }
            if m.action==Action::Timeout {return (true,"持ち時間が切れました。次の手番に備えて札を選んでおけます。")}
            if m.penalty {
                if let Action::Play{cards,factors,..}=&m.action{
                    if !factors.is_empty(){
                        return (true,"式が成立しませんでした。素因数と指数を確認してみましょう。")
                    }
                    if cards.len()==hand && hand>=7{
                        return (false,"全出しは誤宣言になりました。増えた手札から絵札や同じ枚数の切り札を探せます。")
                    }
                }
                return (true,"誤宣言になりました。判定ツールで数の性質を見直せます。")
            }
            if m.action==Action::Pass && g.settings.preset=="standard" && g.settings.official(){
                if candidates.iter().any(|c|c.value=="57"){
                    return (true,"57で場を流し、もう一度自分の手番にできました。")
                }
                if candidates.iter().any(|c|matches!(&c.action,Action::Play{cards,..}
                    if g.hands.iter().enumerate().all(|(i,h)|i==g.turn || h.len()+1<cards.len()))){
                    return (true,"相手が引いても枚数が足りず、返されない候補があります。")
                }
            }
            (false,"")
        });
        let estimate = if crate::estimate::supported(&g) {
            "標準ルールのbot対局から、手札枚数や場の数など公開情報をもとに推定した目安です。"
        } else if g.team() {
            "味方2人の手札枚数と手番から推定するチームの勝率です。"
        } else {
            "各席の手札枚数と手番から推定した目安です。"
        };
        let win_rates = g.win_rates();
        let deck = g
            .deck
            .iter()
            .chain(&g.discard)
            .take(g.remaining())
            .cloned()
            .collect();
        Review {
            visible_seats,
            view: g.redact(None, true),
            deck,
            win_rates,
            candidates,
            mistake,
            comment: comment.into(),
            estimate: estimate.into(),
        }
    }

    pub(crate) fn win_rates(&self) -> Vec<f32> {
        let g = self;
        if !g.finished() && crate::estimate::supported(g) {
            return crate::estimate::rates(g);
        }
        // Fallback for variants without held-out simulation data.
        let mut win_rates = g
            .hands
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if let Some(&winner) = g.rank.first() {
                    return if i == winner { 1.0 } else { 0.0 };
                }
                if g.left.contains(&i) {
                    return 0.0;
                }
                let lead = if i == g.turn && g.field.is_none() {
                    1.4
                } else {
                    1.0
                };
                lead / (h.len() as f32 + 2.0)
            })
            .collect::<Vec<_>>();
        let sum = win_rates.iter().sum::<f32>();
        for v in &mut win_rates {
            *v = 100.0 * *v / sum;
        }
        if self.team() {
            let a = win_rates[0] + win_rates[2];
            let b = win_rates[1] + win_rates[3];
            return vec![a, b, a, b];
        }
        win_rates
    }
}

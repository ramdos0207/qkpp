use super::{Db, Game, Hand, Match, User, day, games, now, play, short_play, short_prime_groups};
use num_bigint::BigUint;
use qk_engine::Action;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub(super) const PRESETS: [&str; 4] = ["standard", "beginner", "composite", "semiprime"];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Badge {
    Encounter,
    Discovery,
    Pairs,
    Long,
    Hundred,
    Win,
    Revolution,
    Equation,
    Grothendieck,
    Favorite,
    Instant,
    Double,
    Restore,
    Jokers,
    Tower,
    NoDraw,
    Mersenne,
    Fermat,
    Silence,
    LastDraw,
    Factors,
    Repeat,
    Asleep,
}

use Badge::*;

const BADGES: &[(Badge, &str, &str)] = &[
    (Encounter, "初めての出会い", "対局で素数を出す"),
    (Discovery, "新種発見", "対象の対局でサイト初の素数を出す"),
    (
        Pairs,
        "2枚の達人",
        "ジョーカーを使わずに2枚以下で全42種類の素数を出す",
    ),
    (Long, "大きな一手", "10枚以上で素数を出す"),
    (Hundred, "百の出会い", "100種類の素数を出す"),
    (Win, "初勝利", "対局で1位になる"),
    (Revolution, "革命家", "1729で革命を起こした対局で勝つ"),
    (Equation, "等式の美", "合成数出しで上がる"),
    (Grothendieck, "グロタンディーク", "57を出す"),
    (Favorite, "推しとの対面", "対局で自分の推し素数を出す"),
    (Instant, "瞬殺", "初期手札を一度に出して上がる"),
    (
        Double,
        "倍増",
        "手札をすべて使って誤宣言し、手札を2倍にする",
    ),
    (Restore, "革命返し", "1729で革命を元に戻す"),
    (Jokers, "道化の宣言", "ジョーカー2枚を数として宣言して出す"),
    (Tower, "三段", "3段の指数タワーを使って合成数を出す"),
    (NoDraw, "ノードロー", "一度も山札を引かずに勝つ"),
    (Mersenne, "メルセンヌ", "メルセンヌ素数を出す"),
    (Fermat, "フェルマー", "フェルマー素数を出す"),
    (Silence, "沈黙", "1枚も出さずに負ける"),
    (LastDraw, "海底", "山札の最後の1枚を引き、その手番で上がる"),
    (
        Factors,
        "素因数の行列",
        "素因数を5個以上並べて合成数出しをする",
    ),
    (Repeat, "懲りない人", "1局で同じ数を2回誤宣言する"),
    (Asleep, "寝落ち", "1局で3回時間切れになってから勝つ"),
];

pub(super) fn list(total: i64, get: impl Fn(&str) -> (i64, Option<i64>)) -> Value {
    Value::Array(
        BADGES
            .iter()
            .map(|&(badge, name, description)| {
                let (count, at) = get(name);
                let hidden = at.is_none() && matches!(badge, Repeat | Asleep);
                json!({
                    "name": if hidden { "？？？" } else { name },
                    "description": if hidden { "隠し実績" } else { description },
                    "at": at, "total": total, "count": count
                })
            })
            .collect(),
    )
}

pub(super) fn collection_complete(db: &Db, uid: &str) -> bool {
    db.stats.awards.get(uid).is_some_and(|held| {
        BADGES
            .iter()
            .filter(|(badge, _, _)| matches!(badge, Pairs | Hundred))
            .all(|(_, name, _)| held.contains_key(*name))
    })
}

pub(super) static SHORT_PRIMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let primes: HashSet<_> = short_prime_groups().flatten().collect();
    primes.into_iter().collect()
});

// Only the first 100 distinct values and the short recipes matter for progress.
// The book uses stricter rules for personal and site-wide first plays of a prime.
#[derive(Clone, Default)]
pub(super) struct Collection {
    primes: HashSet<String>,
    short: HashSet<String>,
}

impl Collection {
    pub(super) fn add(&mut self, number: &str, short: bool) {
        if self.primes.len() < 100 {
            self.primes.insert(number.into());
        }
        if short {
            self.short.insert(number.into());
        }
    }

    fn check(&self, earned: &mut HashSet<Badge>) {
        if self.primes.len() >= 100 {
            earned.insert(Hundred);
        }
        if SHORT_PRIMES.iter().all(|n| self.short.contains(n)) {
            earned.insert(Pairs);
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct History {
    pub(super) seen: HashSet<String>,
    pub(super) collections: HashMap<String, Collection>,
}

impl History {
    // The file store has the full match history. PostgreSQL preloads the
    // relevant evidence and keeps earlier finishes in this transaction here.
    fn before(
        db: &Db,
        players: &[String],
        numbers: &HashSet<&str>,
        registering: Option<&str>,
    ) -> Self {
        if numbers.is_empty() {
            return Self::default();
        }
        let mut history = db.stats.prior_awards.clone();
        for &number in numbers {
            if db.stats.first.contains_key(number) {
                history.seen.insert(number.into());
            }
        }
        for g in db
            .stats
            .games
            .iter()
            .filter(|g| PRESETS.contains(&g.preset.as_str()))
        {
            for h in &g.hands {
                if h.penalty
                    || !h.prime
                    || registering == Some(&h.uid)
                    || !db
                        .users
                        .get(&h.uid)
                        .is_some_and(|u| (u.registered() || u.deleted) && !u.predates_account(g.at))
                {
                    continue;
                }
                if numbers.contains(h.number.as_str()) {
                    history.seen.insert(h.number.clone());
                }
                if players.contains(&h.uid) {
                    history
                        .collections
                        .entry(h.uid.clone())
                        .or_default()
                        .add(&h.number, short_play(&h.cards));
                }
            }
        }
        history
    }

    fn plays(
        &mut self,
        hands: &[Hand],
        eligible: impl Fn(&str) -> bool,
        earned: &mut HashMap<String, HashSet<Badge>>,
    ) {
        // Walk the table in play order, even when several players made the same discovery.
        for h in hands.iter().filter(|h| !h.penalty && eligible(&h.uid)) {
            let badges = earned.entry(h.uid.clone()).or_default();
            if h.number == "57" {
                badges.insert(Grothendieck);
            }
            if h.out && h.factors {
                badges.insert(Equation);
            }
            if !h.prime {
                continue;
            }
            self.collections
                .entry(h.uid.clone())
                .or_default()
                .add(&h.number, short_play(&h.cards));
            badges.insert(Encounter);
            if self.seen.insert(h.number.clone()) {
                badges.insert(Discovery);
            }
            if h.cards.len() >= 10 {
                badges.insert(Long);
            }
            if let Ok(n) = h.number.parse::<BigUint>() {
                // For a prime n, test n + 1 = 2^p and n - 1 = 2^(2^k).
                if (&n + 1u8).count_ones() == 1 {
                    badges.insert(Mersenne);
                }
                let predecessor = n - 1u8;
                if predecessor.count_ones() == 1 && (predecessor.bits() - 1).is_power_of_two() {
                    badges.insert(Fermat);
                }
            }
        }
    }
}

fn round(game: &Game, seat: usize, favorite: &str, earned: &mut HashSet<Badge>) {
    let won = game.rank.first() == Some(&seat);
    let mut played = false;
    let mut drew = false;
    let mut last_draw = false;
    let mut timeouts = 0;
    let mut misses = HashSet::new();
    for m in game.log.iter().filter(|m| m.seat == seat) {
        drew |= !m.drawn.is_empty();
        let after_last = last_draw;
        last_draw = false;
        match &m.action {
            Action::Draw => {
                last_draw = m.emptied_deck;
            }
            Action::Timeout => timeouts += 1,
            Action::Play { .. } if m.penalty => {
                if !misses.insert(&m.value) {
                    earned.insert(Repeat);
                }
                if m.hand_before > 0
                    && m.drawn.len() == m.hand_before
                    && m.action.used().len() == m.hand_before
                {
                    earned.insert(Double);
                }
            }
            Action::Play {
                jokers, factors, ..
            } => {
                if m.out {
                    if !played && !drew {
                        earned.insert(Instant);
                    }
                    if after_last {
                        earned.insert(LastDraw);
                    }
                }
                played = true;
                if !favorite.is_empty() && m.value == favorite {
                    earned.insert(Favorite);
                }
                if m.value == "1729" && m.revolution_changed {
                    if !m.revolution {
                        earned.insert(Restore);
                    } else if won {
                        earned.insert(Revolution);
                    }
                }
                if jokers.len() >= 2 {
                    earned.insert(Jokers);
                }
                // 2 ^ 2 ^ 3 is a base, its exponent and one further level.
                if factors
                    .iter()
                    .any(|f| !f.exponent.is_empty() && f.tower.len() == 1)
                {
                    earned.insert(Tower);
                }
                if factors.len() >= 5 {
                    earned.insert(Factors);
                }
            }
            _ => {}
        }
    }
    if won {
        earned.insert(Win);
        if !drew {
            earned.insert(NoDraw);
        }
        if timeouts >= 3 {
            earned.insert(Asleep);
        }
    } else if !played {
        earned.insert(Silence);
    }
}

fn grant(db: &mut Db, uid: &str, earned: &HashSet<Badge>) -> Vec<String> {
    let held = db.stats.awards.entry(uid.into()).or_default();
    let mut fresh = vec![];
    for &(badge, name, _) in BADGES {
        if earned.contains(&badge) && !held.contains_key(name) {
            held.insert(name.into(), now());
            fresh.push(name.into());
        }
    }
    fresh
}

pub(super) fn finish(
    db: &mut Db,
    game: &Game,
    players: &[String],
    hands: &[Hand],
) -> HashMap<String, Vec<String>> {
    let mut fresh = HashMap::new();
    if !PRESETS.contains(&game.settings.preset.as_str()) {
        return fresh;
    }
    let numbers = hands
        .iter()
        .filter(|h| h.prime && !h.penalty)
        .map(|h| h.number.as_str())
        .collect();
    let mut history = History::before(db, players, &numbers, None);
    let mut earned = HashMap::new();
    history.plays(
        hands,
        |uid| db.users.get(uid).is_some_and(User::registered),
        &mut earned,
    );
    for (seat, uid) in players.iter().enumerate() {
        let Some(user) = db.users.get(uid).filter(|u| u.registered()) else {
            continue;
        };
        let badges = earned.entry(uid.clone()).or_default();
        round(game, seat, &user.favorite, badges);
        if let Some(collection) = history.collections.get(uid) {
            collection.check(badges);
        }
        fresh.insert(uid.clone(), grant(db, uid, badges));
    }
    fresh
}

pub(super) fn transfer(db: &mut Db, uid: &str) {
    if !db.users.get(uid).is_some_and(User::registered) {
        return;
    }
    let today = day(now());
    let matches: Vec<&Match> = games(db, uid)
        .filter(|g| day(g.at) == today && PRESETS.contains(&g.preset.as_str()))
        .collect();
    let numbers = matches
        .iter()
        .flat_map(|g| &g.hands)
        .filter(|h| h.uid == uid && h.prime && !h.penalty)
        .map(|h| h.number.as_str())
        .collect();
    let mut history = History::before(db, &[], &numbers, Some(uid));
    let mut earned = HashMap::new();
    for g in matches {
        history.plays(&g.hands, |id| id == uid, &mut earned);
        let badges = earned.entry(uid.to_owned()).or_default();
        if let Some(game) = play::finished_record(db, uid, &g.id)
            && let Some(i) = g.players.iter().position(|id| id == uid)
            && let Some(&seat) = game.rank.get(i)
        {
            round(&game, seat, "", badges);
        } else if g.won(uid) {
            badges.insert(Win);
        }
    }
    let badges = earned.entry(uid.to_owned()).or_default();
    if let Some(collection) = history.collections.get(uid) {
        collection.check(badges);
    }
    grant(db, uid, badges);
}

#[cfg(test)]
mod tests;

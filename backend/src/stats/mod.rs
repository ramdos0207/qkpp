mod history;
pub(crate) mod postgres;
mod rating;
mod views;
use crate::{Db, Reply, Shared, User, day, events, field, now, play, social};
use qk_engine::{Action, Game};
use rating::{INITIAL_RATING, Rating};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub use views::{read, write};

#[derive(Clone, Serialize, Deserialize)]
struct Encounter {
    at: i64,
    kind: String,
    number: String,
    prime: bool,
    cards: String,
    link: String,
    hnp: bool,
    discovery: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Match {
    id: String,
    at: i64,
    players: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    places: Vec<usize>,
    preset: String,
    label: String,
    ranked: bool,
    official: bool,
    #[serde(default)]
    team: bool,
    deltas: HashMap<String, i64>,
    points: HashMap<String, i64>,
    hands: Vec<Hand>,
    // Includes nonnumeric plays (single jokers and classic Daifugo).
    #[serde(default)]
    plays: Option<usize>,
    left: Vec<String>,
}
impl Match {
    fn early_exit(&self, uid: &str) -> bool {
        // A legacy classic summary has no numeric hands, so the duration
        // of those games cannot be inferred from the summary alone.
        let short = self.plays.map_or_else(
            || self.preset != "classic" && self.hands.len() < 2,
            |plays| plays < 2,
        );
        self.ranked && self.players.len() == 2 && short && self.left.iter().any(|u| u == uid)
    }
    fn won(&self, uid: &str) -> bool {
        if !self.places.is_empty() {
            return self
                .players
                .iter()
                .zip(&self.places)
                .any(|(u, &p)| u == uid && p == 1);
        }
        self.players
            .iter()
            .take(if self.team { 2 } else { 1 })
            .any(|p| p == uid)
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Hand {
    uid: String,
    number: String,
    prime: bool,
    cards: String,
    penalty: bool,
    out: bool,
    factors: bool,
    #[serde(default)]
    used_joker: bool,
    revolution: bool,
    #[serde(default)]
    cut: bool,
    #[serde(default)]
    after_draw: bool,
    step: usize,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    // Preserve retired fields when rewriting a local snapshot or importing a legacy store.
    #[serde(rename = "notes")]
    legacy_notes: Shared<HashMap<String, Vec<Value>>>,
    #[serde(rename = "stars")]
    legacy_stars: Shared<HashMap<String, HashSet<String>>>,
    logs: Shared<HashMap<String, Shared<Vec<Encounter>>>>,
    first: Shared<HashMap<String, String>>,
    games: Shared<Vec<Shared<Match>>>,
    awards: Shared<HashMap<String, HashMap<String, i64>>>,
    ratings: Shared<HashMap<String, HashMap<String, Rating>>>,
    hall: Shared<HashSet<String>>,
    #[serde(skip)]
    public: HashSet<String>,
    #[serde(skip)]
    summaries: HashMap<String, qk_engine::events::TurnSummary>,
    #[serde(skip)]
    totals: HashMap<String, [i64; 4]>,
    #[serde(skip)]
    completed: HashMap<String, i64>,
}
impl Stats {
    pub(crate) fn is_public(&self, room: &str) -> bool {
        self.public.contains(room)
    }
    pub(crate) fn completed(&mut self, room: String, at: i64) {
        self.completed.insert(room, at);
    }
}

pub fn encounter(db: &mut Db, uid: &str, kind: &str, value: &str, cards: &str, link: &str) {
    if !db.users.get(uid).is_some_and(|u| !u.deleted)
        || value.len() > 512
        || value.is_empty()
        || !value.bytes().all(|b| b.is_ascii_digit())
        || cards.len() > 512
        || link.len() > 256
    {
        return;
    }
    let prime = value.parse().is_ok_and(|n| qk_math::is_prime(&n));
    let registered = db.users[uid].registered();
    let stats = &mut *db.stats;
    let logs = stats.logs.entry(uid.into()).or_default();
    let hnp =
        prime && kind == "play" && registered && !logs.iter().any(|n| n.hnp && n.number == value);
    let discovery = hnp && !stats.first.contains_key(value);
    if discovery {
        stats.first.insert(value.into(), uid.into());
    }
    logs.push(Encounter {
        at: now(),
        kind: kind.into(),
        number: value.into(),
        prime,
        cards: cards.into(),
        link: link.into(),
        hnp,
        discovery,
    });
}
pub fn transfer(db: &mut Db, uid: &str) {
    let today = day(now());
    let stats = &mut *db.stats;
    if let Some(logs) = stats.logs.get_mut(uid) {
        logs.retain(|e| day(e.at) == today);
        let mut seen = HashSet::new();
        for e in logs.iter_mut() {
            if e.kind == "play" && e.prime && seen.insert(e.number.clone()) {
                e.hnp = true;
                if !stats.first.contains_key(&e.number) {
                    stats.first.insert(e.number.clone(), uid.into());
                    e.discovery = true;
                }
            }
        }
    }
    award(db, uid);
}
fn games<'a>(db: &'a Db, uid: &'a str) -> impl DoubleEndedIterator<Item = &'a Match> {
    let first_day = db
        .users
        .get(uid)
        .map(|u| {
            if u.registered() {
                day(u.created)
            } else {
                day(now())
            }
        })
        .unwrap_or(i64::MAX);
    db.stats
        .games
        .iter()
        .map(|g| &**g)
        .filter(move |g| day(g.at) >= first_day && g.players.iter().any(|x| x == uid))
}
fn logs<'a>(db: &'a Db, uid: &str) -> &'a [Encounter] {
    let entries = db
        .stats
        .logs
        .get(uid)
        .map(|rows| rows.as_slice())
        .unwrap_or_default();
    if db
        .users
        .get(uid)
        .is_some_and(|user| user.handle.is_empty() && !user.deleted)
    {
        let today = day(now());
        &entries[entries.partition_point(|e| day(e.at) < today)..]
    } else {
        entries
    }
}
// A guest may register days later, then an opponent can still load an old
// public replay. Use completion, not last activity (e.g. a rematch), as cutoff.
pub(crate) fn finished_at(db: &Db, room: &str) -> Option<i64> {
    if let Some(at) = db.stats.completed.get(room) {
        return Some(*at);
    }
    db.stats
        .games
        .iter()
        .rev()
        .find(|g| g.id == room)
        .map(|g| g.at)
}

pub fn club_rating(db: &Db, uid: &str) -> i64 {
    db.stats
        .ratings
        .get(uid)
        .and_then(|m| m.get("standard:2"))
        .map(|r| r.rating.round() as i64)
        .unwrap_or(i64::from(INITIAL_RATING))
}

const BADGES: [(&str, &str); 12] = [
    ("初めての出会い", "対局で素数を出す"),
    ("新種発見", "サイトで初めての素数を出す"),
    ("2枚の達人", "ジョーカーなしの2枚素数をすべて出す"),
    ("大きな一手", "10枚以上で素数を出す"),
    ("百の出会い", "100種類の素数を出す"),
    ("初勝利", "対局で1位になる"),
    ("革命家", "1729で革命を起こした対局で勝つ"),
    ("等式の美", "合成数出しで上がる"),
    ("双子の星", "双子素数を両方出す"),
    ("鏡の中", "2桁以上の回文素数で上がる"),
    ("グロタンディーク", "57を出す"),
    ("QK++", "QとKだけで1213を出して上がる"),
];
fn two_cards() -> HashSet<String> {
    (1..=13)
        .flat_map(|a| (1..=13).map(move |b| format!("{a}{b}")))
        .filter(|n| social::valid_prime(n))
        .collect()
}
fn award(db: &mut Db, uid: &str) -> Vec<String> {
    if !db.users.get(uid).is_some_and(User::registered) {
        return vec![];
    }
    let mut eligible = [false; BADGES.len()];
    let mut primes = HashSet::new();
    let mut pairs = two_cards();
    for entry in logs(db, uid) {
        if entry.hnp {
            primes.insert(entry.number.clone());
        }
        eligible[1] |= entry.discovery;
        if entry.kind == "play" && entry.prime {
            if entry.cards.len() == 2 && !entry.cards.contains('X') {
                pairs.remove(&entry.number);
            }
            eligible[3] |= entry.cards.len() >= 10;
        }
    }
    eligible[0] = !primes.is_empty();
    eligible[2] = pairs.is_empty();
    eligible[4] = primes.len() >= 100;
    eligible[8] = primes.iter().any(|n| {
        n.parse::<num_bigint::BigUint>()
            .is_ok_and(|v| primes.contains(&(v + 2u8).to_string()))
    });
    for game in games(db, uid) {
        let win = game.won(uid);
        eligible[5] |= win;
        for h in &game.hands {
            if h.uid != uid || h.penalty {
                continue;
            }
            eligible[6] |= win && h.revolution;
            eligible[7] |= h.out && h.factors;
            eligible[9] |= h.prime
                && h.out
                && h.number.len() > 1
                && h.number.chars().eq(h.number.chars().rev());
            eligible[10] |= h.number == "57";
            eligible[11] |= h.out && h.cards == "QK" && h.number == "1213";
        }
    }
    let mut fresh = vec![];
    let badges = db.stats.awards.entry(uid.into()).or_default();
    for (i, eligible) in eligible.into_iter().enumerate() {
        let name = BADGES[i].0;
        if eligible && !badges.contains_key(name) {
            badges.insert(name.into(), now());
            fresh.push(name.to_owned());
        }
    }
    fresh
}

pub fn profile(db: &Db, uid: &str) -> Value {
    let games: Vec<_> = games(db, uid).collect();
    let wins = games.iter().filter(|g| g.won(uid)).count();
    let logs = logs(db, uid);
    let ratings = db.stats.ratings.get(uid);
    let total = ratings
        .map(|m| m.values().map(|r| r.games).sum::<usize>())
        .unwrap_or(0);
    let best = ratings
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|r| r.games >= 5)
        .map(|r| r.rating.round() as i64)
        .max();
    // Each 100-point band starts at its lower bound, including below 初段.
    let rank = match best.map(|n| (n - i64::from(INITIAL_RATING)).div_euclid(100)) {
        None => "未認定".to_string(),
        Some(step) if step < 0 => format!("{}級", (-step).min(10)),
        Some(0) => "初段".to_string(),
        Some(step) => format!("{}段", (step + 1).min(10)),
    };
    let [games, wins, count, discoveries] =
        db.stats.totals.get(uid).copied().unwrap_or_else(|| {
            [
                games.len() as i64,
                wins as i64,
                logs.iter().filter(|e| e.hnp).count() as i64,
                logs.iter().filter(|e| e.discovery).count() as i64,
            ]
        });
    json!({"games":games,"wins":wins,"count":count,
        "discoveries":discoveries,"rank":rank,"ratedGames":total,
        "awards":db.stats.awards.get(uid),"ratings":ratings,"standard":club_rating(db,uid)})
}

pub(crate) fn finish_events(
    db: &mut Db,
    room: &str,
    table: &qk_engine::events::Table,
    players: &[String],
) -> Value {
    if table.ranks().len() != players.len() || db.stats.games.iter().any(|g| g.id == room) {
        return json!({});
    }
    let mut order: Vec<_> = (0..players.len()).collect();
    order.sort_by_key(|&i| table.ranks()[i]);
    for (seat, step, n, cards) in table.declarations() {
        encounter(
            db,
            &players[seat],
            "import",
            &n,
            &cards,
            &format!("/replay/{room}/{step}"),
        );
    }
    db.stats.games.push(Shared::from(Match {
        id: room.into(),
        at: now(),
        players: order.iter().map(|&i| players[i].clone()).collect(),
        places: order.iter().map(|&i| table.ranks()[i]).collect(),
        preset: "custom".into(),
        label: table.preset()["name"].as_str().unwrap_or_default().into(),
        ranked: false,
        official: false,
        team: false,
        deltas: HashMap::new(),
        points: HashMap::new(),
        hands: vec![],
        plays: Some(table.play_count()),
        left: table.left().iter().map(|&i| players[i].clone()).collect(),
    }));
    json!({})
}

// Cumulative two-seat differences from level 2, rounded to 25 (docs/bot.md).
pub(crate) fn bot_rating(preset: &str, level: u8) -> i32 {
    if !(1..=5).contains(&level) {
        return INITIAL_RATING;
    }
    let offsets = match preset {
        "standard" | "semiprime" => [-75, 0, 75, 150, 225],
        "beginner" => [-75, 0, 75, 125, 200],
        "composite" => [-75, 0, 50, 125, 175],
        "classic" => [-100, 0, 100, 175, 250],
        _ => return INITIAL_RATING,
    };
    INITIAL_RATING + offsets[usize::from(level - 1)]
}

// The suffix identifies the lower bound of the group (2 or 3+).
fn rating_key(preset: &str, players: usize) -> String {
    format!("{preset}:{}", players.min(3))
}

pub fn finish(db: &mut Db, room: &str, game: &Game, players: &[String], ranked: bool) -> Value {
    if game.rank.len() != players.len() || db.stats.games.iter().any(|g| g.id == room) {
        return json!({});
    }
    let ordered: Vec<_> = game.rank.iter().map(|&i| players[i].clone()).collect();
    let ranked = ranked
        && game.settings.official()
        && players
            .iter()
            // Ranked admission is enforced at the start of play. Withdrawal
            // later anonymizes a registered seat and must not void other seats.
            .all(|u| {
                u.starts_with("bot:")
                    || db.users.get(u).is_some_and(|p| p.registered() || p.deleted)
            });
    let mut deltas = HashMap::new();
    let mut points = HashMap::new();
    if ranked {
        let key = rating_key(&game.settings.preset, players.len());
        let before: Vec<_> = players
            .iter()
            .map(|u| {
                if let Some(level) = play::bot_level(db, room, u) {
                    return Rating::anchor(bot_rating(&game.settings.preset, level));
                }
                db.stats
                    .ratings
                    .get(u)
                    .and_then(|r| r.get(&key))
                    .copied()
                    .unwrap_or_default()
            })
            .collect();
        let after = rating::update(&before, &game.rank, &game.left);
        for (i, uid) in players.iter().enumerate() {
            if uid.starts_with("bot:") {
                points.insert(uid.clone(), before[i].rating as i64);
                deltas.insert(uid.clone(), 0);
                continue;
            }
            let value = after[i].rating.round() as i64;
            let delta = value - before[i].rating.round() as i64;
            db.stats
                .ratings
                .entry(uid.clone())
                .or_default()
                .insert(key.clone(), after[i]);
            deltas.insert(uid.clone(), delta);
            points.insert(uid.clone(), value);
        }
    }
    let mut hands = vec![];
    let mut plays = 0;
    let mut outcomes = json!({});
    let mut revolution = false;
    for (i, m) in game.log.iter().enumerate() {
        let Action::Play {
            cards,
            factors,
            jokers,
        } = &m.action
        else {
            continue;
        };
        plays += 1;
        if game.settings.is_classic() || m.value.is_empty() {
            continue;
        }
        let uid = &players[m.seat];
        let recipe: String = cards.iter().filter_map(|s| s.chars().next()).collect();
        let step = i + 1;
        let link = format!("/replay/{room}/{step}");
        let prime = m.value.parse().is_ok_and(|n| qk_math::is_prime(&n));
        hands.push(Hand {
            uid: uid.clone(),
            number: m.value.clone(),
            prime,
            cards: recipe.clone(),
            penalty: m.penalty,
            out: m.out,
            factors: !factors.is_empty(),
            used_joker: !jokers.is_empty() || m.value == "X",
            revolution: m.revolution != revolution && m.value == "1729",
            cut: m.clear && m.value == "57" && factors.is_empty() && game.settings.cut57,
            after_draw: i > 0
                && game.log[i - 1].seat == m.seat
                && matches!(game.log[i - 1].action, Action::Draw),
            step,
        });
        revolution = m.revolution;
        if m.value == "X" {
            continue;
        }
        if !game.settings.official() {
            if !m.penalty {
                encounter(db, uid, "import", &m.value, &recipe, &link);
            }
            continue;
        }
        for (value, cards) in m.declared_factors(game.settings.base) {
            encounter(db, uid, "factor", &value, &cards, &link);
        }
        for user in players {
            let kind = if user == uid {
                if m.penalty { "miss" } else { "play" }
            } else if !m.penalty {
                "seen"
            } else {
                continue;
            };
            encounter(db, user, kind, &m.value, &recipe, &link)
        }
    }
    if ranked && players.len() == 2 && plays < 2 && !game.left.is_empty() {
        for &seat in &game.left {
            let uid = &players[seat];
            let recent = games(db, uid)
                .rev()
                .take(5)
                .filter(|g| g.early_exit(uid))
                .count();
            if recent >= 2 {
                social::report(
                    db,
                    "system",
                    uid,
                    room,
                    "直近の対局で開始直後の退出が繰り返されています。",
                )
            }
        }
    }
    db.stats.games.push(Shared::from(Match {
        id: room.into(),
        at: now(),
        players: ordered.clone(),
        places: vec![],
        preset: game.settings.preset.clone(),
        label: game.settings.preset_label(),
        ranked,
        official: game.settings.official(),
        team: game.team(),
        deltas: deltas.clone(),
        points,
        hands,
        plays: Some(plays),
        left: game.left.iter().map(|&i| players[i].clone()).collect(),
    }));
    let prefix = format!("/replay/{room}/");
    for uid in players {
        let achievements = award(db, uid);
        let current = logs(db, uid)
            .iter()
            .rev()
            .take_while(|e| e.link.starts_with(&prefix));
        let hnp: Vec<_> = current
            .clone()
            .filter(|e| e.hnp)
            .map(|e| &e.number)
            .collect();
        let discoveries: Vec<_> = current.filter(|e| e.discovery).map(|e| &e.number).collect();
        outcomes[uid] = json!({"delta":deltas.get(uid).copied().unwrap_or_default(),"achievements":achievements,"hnp":hnp,"discoveries":discoveries});
    }
    events::completed(db, room, &ordered[0]);
    outcomes
}

pub fn withdraw(db: &mut Db, uid: &str) {
    db.stats.legacy_notes.remove(uid);
    db.stats.legacy_stars.remove(uid);
}

#[cfg(test)]
mod tests {
    use super::*;
    use qk_engine::Settings;
    fn add(db: &mut Db, uid: &str) {
        db.users.insert(
            uid.into(),
            User {
                id: uid.into(),
                handle: uid.into(),
                name: uid.into(),
                created: now(),
                ..Default::default()
            },
        );
    }
    #[test]
    fn public_history_pages_only_finished_public_matches_in_commit_order() {
        let mut db = Db::default();
        for uid in ["a", "b", "observer"] {
            add(&mut db, uid);
        }
        let players = ["a".to_owned(), "b".to_owned()];
        let mut game = Game::position(
            Settings::default(),
            vec![vec!["2".into()], vec!["3".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        game.act(0, single("2")).unwrap();
        for i in 0..=history::PUBLIC_PAGE + 1 {
            let id = i.to_string();
            finish(&mut db, &id, &game, &players, false);
            db.stats.summaries.insert(
                id.clone(),
                qk_engine::events::TurnSummary {
                    turns: 1,
                    fields: vec![qk_engine::events::FieldRun {
                        cards: if i <= 1 { 4 } else { 1 },
                        turns: 1,
                    }],
                    more_fields: false,
                },
            );
            if i != 1 {
                db.stats.public.insert(id);
            }
        }
        let fetch = |db: &Db, before: &str| {
            read(
                db,
                "observer",
                "stats.history",
                &json!({"scope":"all", "before":before}),
            )
            .unwrap()
        };
        let page = fetch(&db, "");
        assert_eq!(page.as_array().unwrap().len(), history::PUBLIC_PAGE);
        assert_eq!(page[0]["moves"], 1);
        let fours = read(
            &db,
            "observer",
            "stats.history",
            &json!({"scope":"all","firstCards":4}),
        )
        .unwrap();
        assert_eq!(fours.as_array().unwrap().len(), 1);
        assert_eq!(fours[0]["id"], "0");
        assert_eq!(fours[0]["fields"], json!([{"cards":4,"turns":1}]));
        assert!(read(&db, "observer", "stats.history", &json!({"firstCards":0})).is_err());
        let last = page.as_array().unwrap().last().unwrap()["id"]
            .as_str()
            .unwrap();
        assert_eq!(last, "2");
        finish(&mut db, "new", &game, &players, false);
        db.stats.public.insert("new".into());
        let older = fetch(&db, last);
        assert_eq!(older.as_array().unwrap().len(), 1);
        assert_eq!(older[0]["id"], "0");
        assert_eq!(fetch(&db, "1"), json!([]));
        assert_eq!(
            read(&db, "observer", "stats.history", &json!({})).unwrap(),
            json!([])
        );
    }

    #[test]
    fn registration_does_not_publish_a_previous_days_guest_identity() {
        use crate::play;
        let mut db = Db::default();
        add(&mut db, "alice");
        add(&mut db, "bob");
        db.users.get_mut("alice").unwrap().handle.clear();
        let created = play::write(&mut db, "alice", "play.create", &json!({})).unwrap();
        let room = json!({"id":created["id"]});
        play::write(&mut db, "bob", "play.join", &room).unwrap();
        play::write(
            &mut db,
            "bob",
            "play.ready",
            &json!({"id":created["id"],"ready":true}),
        )
        .unwrap();
        play::write(&mut db, "alice", "play.start", &room).unwrap();
        play::write(&mut db, "alice", "play.leave", &room).unwrap();
        let user = db.users.get_mut("alice").unwrap();
        user.handle = "future".into();
        user.name = "Private".into();
        user.created = now() + 86_400_000;
        let replay = play::read(&db, "bob", "play.room", &room).unwrap();
        assert_eq!(replay["players"][0]["name"], "ゲスト");
        assert_eq!(replay["players"][0]["uid"], replay["host"]);
        let history = read(&db, "bob", "stats.history", &json!({})).unwrap();
        assert_eq!(history[0]["players"][1]["name"], "ゲスト");
        for result in [replay, history] {
            for secret in ["alice", "Private", "future"] {
                assert!(!result.to_string().contains(secret), "leaked {secret}");
            }
        }
    }
    #[test]
    fn only_matching_personal_online_plays_discover() {
        let mut db = Db::default();
        add(&mut db, "alice");
        add(&mut db, "bob");
        for kind in [
            "lookup", "learn", "seen", "factor", "miss", "import", "offline",
        ] {
            encounter(&mut db, "alice", kind, "1213", "QK", "/math");
        }
        assert_eq!(profile(&db, "alice")["count"], 0);
        let mut g = Game::position(
            Settings::default(),
            vec![vec!["Q".into(), "K".into()], vec!["5".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        g.act(
            0,
            Action::Play {
                cards: vec!["Q".into(), "K".into()],
                jokers: vec![],
                factors: vec![],
            },
        )
        .unwrap();
        let outcome = finish(&mut db, "match", &g, &["alice".into(), "bob".into()], true);
        assert_eq!(outcome["alice"]["discoveries"], json!(["1213"]));
        assert_eq!(outcome["bob"]["hnp"], json!([]));
        assert_eq!(profile(&db, "alice")["games"], 1);
        assert!(club_rating(&db, "alice") > 1500);
        assert!(club_rating(&db, "bob") < 1500);
        encounter(&mut db, "bob", "play", "1213", "A2K", "/replay/2/5");
        assert_eq!(profile(&db, "bob")["count"], 1);
        assert_eq!(profile(&db, "bob")["discoveries"], 0);
        encounter(&mut db, "alice", "play", "1213", "QA3", "/replay/3/1");
        assert_eq!(profile(&db, "alice")["count"], 1);
        let reloaded: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        let result = read(&reloaded, "alice", "stats.book", &json!({})).unwrap();
        assert_eq!(result["entries"][0]["recipes"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn declared_factors_and_jokers_have_distinct_statistical_roles() {
        use qk_engine::Factor;
        let mut db = Db::default();
        let players = ["alice".to_string(), "bob".to_string()];
        for p in &players {
            add(&mut db, p);
        }
        let mut game = Game::position(
            Settings::default(),
            vec![vec!["6".into(), "X".into(), "3".into()], vec!["7".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        game.act(
            0,
            Action::Play {
                cards: vec!["6".into()],
                jokers: vec![2],
                factors: ["X", "3"]
                    .map(|card| Factor {
                        cards: vec![card.into()],
                        ..Default::default()
                    })
                    .to_vec(),
            },
        )
        .unwrap();
        assert!(game.finished());
        finish(&mut db, "factors", &game, &players, false);
        assert_eq!(profile(&db, "alice")["count"], 0);
        assert!(db.stats.first.is_empty());
        let log = logs(&db, "alice");
        assert_eq!(
            log.iter()
                .map(|e| (e.number.as_str(), e.kind.as_str(), e.cards.as_str()))
                .collect::<Vec<_>>(),
            [
                ("2", "factor", "X"),
                ("3", "factor", "3"),
                ("6", "play", "6")
            ]
        );
        assert_eq!(logs(&db, "bob").len(), 1);
        let mut game = Game::position(
            Settings::default(),
            vec![vec!["X".into()], vec!["7".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        game.act(0, single("X")).unwrap();
        finish(&mut db, "solo", &game, &players, false);
        let stats = read(&db, "alice", "stats.numbers", &json!({})).unwrap();
        assert_eq!(stats["strategy"]["joker"], json!([2, 2, 2]));
        assert_eq!(stats["strategy"]["out"], json!([2, 2, 2]));
        assert_eq!(stats["lists"], json!([[], [["6", 1]], []]));
        assert_eq!(logs(&db, "alice").len(), 3);
    }

    #[test]
    fn declared_factor_recipes_respect_radix_and_wildcard_exponents() {
        // In base 16, AX (X=0) represents 16, and 2^X (X=4) equals 16.
        let mut game = Game::position(
            Settings {
                base: 16,
                ..Default::default()
            },
            vec![
                vec!["A".into(), "X".into(), "2".into(), "X".into()],
                vec!["3".into()],
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        game.act(
            0,
            Action::Play {
                cards: vec!["A".into(), "X".into()],
                jokers: vec![0, 4],
                factors: vec![qk_engine::Factor {
                    cards: vec!["2".into()],
                    exponent: vec!["X".into()],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
        let mut record = game.log.pop().unwrap();
        assert_eq!(
            record.declared_factors(16),
            [("2".to_string(), "2".to_string())]
        );
        assert!(record.declared_factors(10).is_empty());
        record.penalty = true;
        assert!(record.declared_factors(16).is_empty());
    }

    #[test]
    fn custom_decks_are_self_reported_without_discovery_or_rating() {
        let mut db = Db::default();
        add(&mut db, "member");
        let settings = Settings {
            hand_size: 2,
            deck: "4*Q,4*K,4*7".into(),
            ..Default::default()
        };
        let mut g = Game::position(
            settings,
            vec![vec!["Q".into(), "K".into()], vec!["7".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        g.act(
            0,
            Action::Play {
                cards: vec!["Q".into(), "K".into()],
                jokers: vec![],
                factors: vec![],
            },
        )
        .unwrap();
        let result = finish(
            &mut db,
            "custom",
            &g,
            &["member".into(), "bot:入門bot".into()],
            true,
        );
        let numbers = read(
            &db,
            "member",
            "stats.numbers",
            &json!({"matchType":"bot","days":7}),
        )
        .unwrap();
        assert_eq!(numbers["strategy"]["faces"], json!([1, 1, 1]));
        assert_eq!(numbers["strategy"]["out"], json!([1, 1, 1]));
        for kind in ["rated", "human"] {
            let filtered =
                read(&db, "member", "stats.numbers", &json!({"matchType":kind})).unwrap();
            assert_eq!(filtered["games"], 0);
        }
        assert_eq!(result["member"]["hnp"], json!([]));
        assert_eq!(result["member"]["discoveries"], json!([]));
        assert_eq!(db.stats.logs["member"][0].kind, "import");
        assert!(!db.stats.first.contains_key("1213"));
        assert_eq!(profile(&db, "member")["ratedGames"], 0);
        assert!(!db.stats.logs.contains_key("bot:入門bot"));
    }

    #[test]
    fn guest_temporary_records_reset_at_midnight_and_do_not_grant_progress() {
        let mut db = Db::default();
        add(&mut db, "guest");
        db.users.get_mut("guest").unwrap().handle.clear();
        encounter(&mut db, "guest", "play", "23", "23", "/replay/g/1");
        db.stats.logs.get_mut("guest").unwrap()[0].at -= 86_400_000;
        encounter(&mut db, "guest", "play", "47", "47", "/replay/g/2");
        let book = read(&db, "guest", "stats.book", &json!({})).unwrap();
        assert_eq!(book["entries"].as_array().unwrap().len(), 1);
        assert_eq!(book["total"], book["missing"].as_array().unwrap().len());
        assert_eq!(logs(&db, "guest").len(), 1);
        db.users.get_mut("guest").unwrap().handle = "member".into();
        transfer(&mut db, "guest");
        assert!(logs(&db, "guest")[0].hnp);
        assert!(!db.stats.first.contains_key("23"));
        assert_eq!(db.stats.first.get("47").unwrap(), "guest");
    }

    fn single(card: &str) -> Action {
        Action::Play {
            cards: vec![card.into()],
            jokers: vec![],
            factors: vec![],
        }
    }

    #[test]
    fn fixed_bot_ratings_round_the_cumulative_adjacent_gaps() {
        let initial = Rating::default().rating;
        assert_eq!(initial, 1500.0);
        // Higher-level wins in 4,000 games per pair (engine/examples/bot_ratings.rs).
        for (preset, wins) in [
            ("standard", [2492, 2426, 2363, 2454]),
            ("beginner", [2481, 2368, 2382, 2324]),
            ("composite", [2374, 2332, 2319, 2381]),
            ("semiprime", [2394, 2400, 2391, 2445]),
            ("classic", [2495, 2505, 2452, 2466]),
        ] {
            let gaps =
                wins.map(|w| 400.0 * ((f64::from(w) + 0.5) / (f64::from(4000 - w) + 0.5)).log10());
            let mut rating = initial - gaps[0];
            for level in 1..=5 {
                let rounded = (rating / 25.0).round() as i32 * 25;
                assert_eq!(bot_rating(preset, level), rounded, "{preset} level {level}");
                if level < 5 {
                    rating += gaps[usize::from(level - 1)];
                }
            }
        }
    }

    #[test]
    fn rank_uses_the_starting_rating_as_the_first_dan_threshold() {
        let mut db = Db::default();
        add(&mut db, "alice");
        assert_eq!(profile(&db, "alice")["standard"], 1500);
        for (games, points, rank) in [
            (4, 1500, "未認定"),
            (5, 499, "10級"),
            (5, 1399, "2級"),
            (5, 1400, "1級"),
            (5, 1499, "1級"),
            (5, 1500, "初段"),
            (5, 1599, "初段"),
            (5, 1600, "2段"),
            (5, 2500, "10段"),
        ] {
            let rating = db
                .stats
                .ratings
                .entry("alice".into())
                .or_default()
                .entry("standard:2".into())
                .or_default();
            rating.rating = f64::from(points);
            rating.games = games;
            assert_eq!(profile(&db, "alice")["rank"], rank);
        }
    }

    #[test]
    fn exits_lose_in_each_official_preset_and_rating_group() {
        let mut db = Db::default();
        let players = ["alice".to_owned(), "bob".into(), "carol".into()];
        for uid in &players {
            add(&mut db, uid);
        }
        for preset in ["standard", "classic", "composite", "beginner", "semiprime"] {
            for size in 2..=3 {
                let seats = &players[..size];
                let key = format!("{preset}:{size}");
                let mut game = Game::new_round(Settings::preset(preset), size, None, &[]).unwrap();
                for seat in 1..size {
                    game.act(seat, Action::Leave).unwrap();
                }
                let outcome = finish(&mut db, &key, &game, seats, true);
                let summary = db.stats.games.last().unwrap();
                assert_eq!(summary.left, seats[1..]);
                assert_eq!(summary.players[0], "alice");
                assert!(summary.players[1..].iter().eq(seats[1..].iter().rev()));
                assert!(summary.won("alice"));
                for uid in seats {
                    let rating = db.stats.ratings[uid][&key];
                    assert_eq!(rating.games, 1);
                    let delta = outcome[uid]["delta"].as_i64().unwrap();
                    assert_eq!(delta, rating.rating.round() as i64 - 1500);
                    if uid == "alice" {
                        assert!(delta > 0);
                    } else {
                        assert!(!summary.won(uid));
                        assert!(delta < 0, "{key} exit by {uid} gained {delta}");
                    }
                }
            }
        }
        assert_eq!(profile(&db, "alice")["wins"], 10);
        assert_eq!(profile(&db, "carol")["wins"], 0);
        assert_eq!(profile(&db, "carol")["ratedGames"], 5);
        assert_eq!(profile(&db, "alice")["rank"], "未認定");
    }

    #[test]
    fn multiplayer_ratings_continue_across_table_sizes() {
        let mut db = Db::default();
        let players: Vec<_> = (0..16).map(|i| format!("player{i}")).collect();
        for uid in &players {
            add(&mut db, uid);
        }
        let mut previous = 1500;
        for (index, size) in [3, 4, 16, 4, 3].into_iter().enumerate() {
            let mut game = Game::new_round(Settings::default(), size, None, &[]).unwrap();
            for seat in 1..size {
                game.act(seat, Action::Leave).unwrap();
            }
            let room = format!("game{index}");
            let outcome = finish(&mut db, &room, &game, &players[..size], true);
            let summary = db.stats.games.last().unwrap();
            assert_eq!(summary.players.len(), size);
            let delta = outcome["player0"]["delta"].as_i64().unwrap();
            assert!(delta > 0);
            assert_eq!(summary.points["player0"], previous + delta);
            previous += delta;
            let ratings = &db.stats.ratings["player0"];
            assert_eq!(ratings.len(), 1);
            assert_eq!(ratings["standard:3"].games, index + 1);
            assert_eq!(ratings["standard:3"].rating.round() as i64, previous);
        }
        assert_ne!(profile(&db, "player0")["rank"], "未認定");
        assert_eq!(club_rating(&db, "player0"), 1500);
        assert_eq!(db.stats.ratings["player3"]["standard:3"].games, 3);
    }

    #[test]
    fn withdrawal_during_a_multiplayer_game_preserves_the_other_ratings() {
        let mut db = Db::default();
        let players = ["alice".to_owned(), "bob".into(), "carol".into()];
        for p in &players {
            add(&mut db, p)
        }
        let mut game = Game::position(
            Settings::default(),
            vec![vec!["2".into()], vec!["3".into()], vec!["5".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        game.act(2, Action::Leave).unwrap();
        assert!(!game.finished());
        db.users.insert(
            "carol".into(),
            User {
                id: "carol".into(),
                name: "退会したユーザー".into(),
                deleted: true,
                ..Default::default()
            },
        );
        game.act(0, single("2")).unwrap();
        finish(&mut db, "rated", &game, &players, true);
        assert_eq!(profile(&db, "alice")["ratedGames"], 1);
        assert_eq!(profile(&db, "bob")["ratedGames"], 1);
        assert_eq!(db.stats.ratings["alice"]["standard:3"].games, 1);
        assert_eq!(db.stats.ratings["bob"]["standard:3"].games, 1);
        let history = read(&db, "alice", "stats.history", &json!({})).unwrap();
        assert_eq!(history[0]["players"][2]["name"], "退会したユーザー");
        assert_eq!(history[0]["ranked"], true);
    }
    #[test]
    fn review_signals_count_recent_matches_and_include_classic_plays() {
        let mut db = Db::default();
        add(&mut db, "a");
        add(&mut db, "b");
        let players = ["a".to_owned(), "b".to_owned()];
        let reports = |db: &Db| {
            serde_json::to_value(&db.social).unwrap()["reports"]
                .as_array()
                .unwrap()
                .len()
        };
        for i in 0..9 {
            let mut game = Game::position(
                Settings::preset("classic"),
                vec![
                    vec!["3d".into(), "4d".into()],
                    vec!["5s".into(), "6s".into()],
                ],
                vec![],
                None,
                0,
                false,
            )
            .unwrap();
            if i < 6 {
                game.act(0, single("3d")).unwrap();
                game.act(1, single("5s")).unwrap();
            }
            game.act(0, Action::Leave).unwrap();
            finish(&mut db, &i.to_string(), &game, &players, true);
            assert_eq!(reports(&db), usize::from(i == 8));
        }
        let history = read(&db, "a", "stats.history", &json!({})).unwrap();
        assert_eq!(history[0]["moves"], 0);
        assert_eq!(history[3]["moves"], 2);
        assert!(logs(&db, "a").is_empty());
    }
}

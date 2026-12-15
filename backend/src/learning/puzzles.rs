use crate::{Db, Reply, day, encounter, field, id, now, registered, text};
use qk_engine::{Action, Field, Game, Settings, Solution};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{LazyLock, Mutex},
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Puzzles {
    items: BTreeMap<String, Puzzle>,
    attempts: HashMap<String, Attempt>,
    students: HashMap<String, Student>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Puzzle {
    id: String,
    title: String,
    author: String,
    collection: String,
    position: Position,
    intended: String,
    proof: Solution,
    rating: i32,
    attempts: u32,
    solves: u32,
    votes: HashMap<String, u8>,
    at: i64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Student {
    rating: i32,
    attempted: HashSet<String>,
    solved: HashSet<String>,
}

impl Default for Student {
    fn default() -> Self {
        Self {
            rating: 1200,
            attempted: Default::default(),
            solved: Default::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Attempt {
    nonce: String,
    puzzle: String,
    game: Game,
    gave_up: bool,
    delta: i32,
}

#[derive(Clone, Serialize, Deserialize)]
struct Position {
    settings: Settings,
    hands: Vec<Vec<String>>,
    deck: Vec<String>,
    field: Option<Field>,
    turn: usize,
    revolution: bool,
}

impl Position {
    fn game(&self) -> Result<Game, String> {
        let count = self.hands.iter().map(Vec::len).sum::<usize>()
            + self.deck.len()
            + self.field.as_ref().map_or(0, |f| f.cards.len());
        if !self.settings.official() || self.hands.len() != 2 || self.turn != 0 || count > 16 {
            return Err(
                "詰めは2人用、合計16枚以内です。公式プリセットで自分の手番にしてください。".into(),
            );
        }
        Game::position(
            self.settings.clone(),
            self.hands.clone(),
            self.deck.clone(),
            self.field.clone(),
            0,
            self.revolution,
        )
    }
}

fn cards(letters: &str) -> Vec<String> {
    letters.chars().map(|c| c.to_string()).collect()
}

fn builtins() -> Vec<Puzzle> {
    let examples = [
        (
            "alternate",
            "8枚を一気に",
            "327682A5",
            "K",
            "",
            "",
            "32768 = 2¹⁵。8枚の素数 87625231 も作れます。",
            1550,
        ),
        (
            "pair",
            "絵札の2枚出し",
            "QK",
            "5",
            "",
            "9J",
            "QK で 1213。場の 911 を超える2枚出しです。",
            800,
        ),
        (
            "draw",
            "あと1枚",
            "4",
            "K",
            "7",
            "",
            "1枚引いて47を作ります。74は偶数です。",
            900,
        ),
        (
            "times",
            "2つの上がり方",
            "632",
            "K",
            "",
            "",
            "6 = 2 × 3 ならすべての札を使えます。263でも上がれます。",
            950,
        ),
        (
            "cut",
            "もう一度、自分の手番",
            "573",
            "K",
            "",
            "",
            "57で場を流し、3を出して上がります。3枚を並べると必ず3の倍数です。",
            1000,
        ),
        (
            "power",
            "指数の使い道",
            "A624",
            "K",
            "",
            "",
            "16 = 2⁴。指数には合成数も使えます。",
            1100,
        ),
        (
            "queen",
            "Qを使い切る",
            "Q223",
            "K",
            "",
            "",
            "Q = 2² × 3。左辺に1枚、右辺に3枚使います。",
            1150,
        ),
        (
            "detour",
            "わざと間違える",
            "4",
            "A",
            "23",
            "",
            "2を引き、24を誤宣言して3も引きます。相手の手札はAだけ。パスの後に43、次に2で上がれます。",
            1500,
        ),
    ];
    examples
        .into_iter()
        .filter_map(|(id, title, mine, cpu, deck, field, intended, rating)| {
            let position = Position {
                settings: Settings::default(),
                hands: vec![cards(mine), cards(cpu)],
                deck: cards(deck),
                field: (!field.is_empty()).then(|| Field {
                    cards: cards(field),
                    seat: 1,
                    value: "911".into(),
                    stair: false,
                    jokers: vec![],
                }),
                turn: 0,
                revolution: false,
            };
            let proof = position
                .game()
                .and_then(|g| g.solve())
                .ok()
                .filter(|s| s.winner == Some(0))?;
            Some(Puzzle {
                id: id.into(),
                title: title.into(),
                position,
                proof,
                intended: intended.into(),
                rating,
                author: String::new(),
                collection: "基本手筋".into(),
                attempts: 0,
                solves: 0,
                votes: Default::default(),
                at: 0,
            })
        })
        .collect()
}

impl Default for Puzzles {
    fn default() -> Self {
        Self {
            items: builtins().into_iter().map(|p| (p.id.clone(), p)).collect(),
            students: Default::default(),
            attempts: Default::default(),
        }
    }
}

impl Attempt {
    fn done(&self) -> bool {
        self.gave_up || self.game.finished()
    }
    fn won(&self) -> bool {
        !self.gave_up && self.game.rank.first() == Some(&0)
    }
    fn play(mut self, action: Action) -> Result<Self, String> {
        if self.done() || !matches!(action, Action::Play { .. } | Action::Pass | Action::Draw) {
            return Err("この手は指せません。局面を確認してください。".into());
        }
        self.game.act(0, action)?;
        let mut turns = 0;
        while !self.game.finished() && self.game.turn == 1 {
            let best = self.game.solve()?.best;
            self.game.act(1, best)?;
            turns += 1;
            if turns > 64 {
                return Err("手順が長すぎます。別の手を試してください。".into());
            }
        }
        Ok(self)
    }
}

// Run exact search off the WebSocket server's state lock. Short-lived,
// user-bound results are consumed only against the matching game revision.
#[derive(Clone)]
enum Outcome {
    Proof(Box<Position>, Solution),
    Move(Box<Attempt>),
}
struct Job {
    owner: String,
    started: i64,
    result: Option<Result<Outcome, String>>,
}
static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Default::default);
const BUSY: &str = "検証が混み合っています。少し待ってから再度お試しください。";
fn queue(uid: &str, compute: impl FnOnce() -> Result<Outcome, String> + Send + 'static) -> Reply {
    let mut jobs = JOBS.lock().map_err(|_| BUSY)?;
    jobs.retain(|_, job| job.started + 600_000 > now());
    if jobs.values().filter(|j| j.result.is_none()).count() >= 3
        || jobs.values().any(|j| j.owner == uid && j.result.is_none())
    {
        return Err(BUSY.into());
    }
    if jobs.len() >= 256 {
        return Err(BUSY.into());
    }
    jobs.retain(|_, job| job.owner != uid);
    let token = id();
    jobs.insert(
        token.clone(),
        Job {
            owner: uid.into(),
            started: now(),
            result: None,
        },
    );
    let key = token.clone();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(compute))
            .unwrap_or_else(|_| Err("計算を完了できません。局面を変更してください。".into()));
        if let Ok(mut jobs) = JOBS.lock()
            && let Some(job) = jobs.get_mut(&key)
        {
            job.result = Some(result)
        }
    });
    Ok(json!({"ticket":token}))
}
fn result(uid: &str, data: &Value) -> Result<Option<Outcome>, String> {
    let jobs = JOBS.lock().map_err(|_| BUSY)?;
    let job = jobs
        .get(field(data, "ticket"))
        .filter(|j| j.owner == uid && j.started + 600_000 > now())
        .ok_or("検証の期限が切れました。再度検証してください。")?;
    job.result.clone().transpose()
}

fn info(db: &Db, uid: &str, p: &Puzzle) -> Value {
    let author = db.users.get(&p.author);
    let name = if p.author.is_empty() {
        "QK++"
    } else {
        author.map_or("退会したユーザー", |u| u.name.as_str())
    };
    let average = (!p.votes.is_empty())
        .then(|| p.votes.values().map(|&x| x as u32).sum::<u32>() as f64 / p.votes.len() as f64);
    let student = db.learning.puzzles.students.get(uid);
    json!({"id":p.id,"title":p.title,"author":name,"handle":author.map(|u|&u.handle),"official":p.author.is_empty(),
        "mine":p.author==uid,"collection":p.collection,"preset":p.position.settings.preset,"rating":p.rating,
        "attempts":p.attempts,"solves":p.solves,"average":average,"votes":p.votes.len(),"vote":p.votes.get(uid),
        "attempted":student.is_some_and(|u|u.attempted.contains(&p.id)),"solved":student.is_some_and(|u|u.solved.contains(&p.id))})
}

fn state(db: &Db, uid: &str, run: &Attempt) -> Reply {
    let p = &db.learning.puzzles.items[&run.puzzle];
    let g = &run.game;
    let mut body = json!({"puzzle":info(db,uid,p),"hands":g.hands,"deck":g.deck,"discard":g.discard,
        "field":g.field,"drew":g.drew,"revolution":g.revolution,"log":g.log,"nonce":run.nonce,
        "finished":run.done(),"won":run.won(),"gaveUp":run.gave_up,"delta":run.delta});
    if run.done() {
        body["intended"] = json!(p.intended);
        body["solution"] = json!(p.proof);
        body["position"] = json!(p.position);
    }
    Ok(body)
}

pub(super) fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    let store = &db.learning.puzzles;
    match op {
        "learn.catalog" => {
            let official: Vec<_> = store
                .items
                .values()
                .filter(|p| p.author.is_empty())
                .collect();
            let today = official
                .get(day(now()) as usize % official.len().max(1))
                .map(|p| &p.id);
            let student = store.students.get(uid);
            let rows = store
                .items
                .values()
                .map(|p| info(db, uid, p))
                .collect::<Vec<_>>();
            Ok(
                json!({"today":today,"rating":student.map_or(1200,|s|s.rating),"items":rows,
                "solved":student.map_or(0,|s|s.solved.len())}),
            )
        }
        "learn.puzzle" => {
            let run = store
                .attempts
                .get(uid)
                .filter(|r| r.puzzle == field(data, "id"))
                .ok_or("現在の挑戦がありません。問題を開き直してください。")?;
            state(db, uid, run)
        }
        "learn.verify" => {
            let position: Position = serde_json::from_value(data["position"].clone())
                .map_err(|_| "局面が不正です。札と場を確認してください。")?;
            let game = position.game()?;
            queue(uid, move || {
                Ok(Outcome::Proof(Box::new(position), game.solve()?))
            })
        }
        "learn.move" => {
            let run = store
                .attempts
                .get(uid)
                .filter(|r| r.nonce == field(data, "nonce"))
                .ok_or("他の画面で局面が変わりました。問題を開き直してください。")?
                .clone();
            let action: Action = serde_json::from_value(data["action"].clone())
                .map_err(|_| "手が不正です。札を選び直してください。")?;
            queue(uid, move || Ok(Outcome::Move(Box::new(run.play(action)?))))
        }
        "learn.poll" => match result(uid, data)? {
            Some(Outcome::Proof(_, proof)) => Ok(json!({"ready":true,"proof":proof})),
            Some(Outcome::Move(_)) => Ok(json!({"ready":true})),
            None => Ok(json!({"ready":false})),
        },
        _ => Err("unknown".into()),
    }
}

fn finish(db: &mut Db, uid: &str, run: &mut Attempt) {
    let store = &mut db.learning.puzzles;
    let p = store.items.get_mut(&run.puzzle).unwrap();
    let student = store.students.entry(uid.to_string()).or_default();
    let first = student.attempted.insert(p.id.clone());
    if first {
        p.attempts += 1;
        if uid != p.author {
            let expected = 1.0 / (1.0 + 10f64.powf((p.rating - student.rating) as f64 / 400.0));
            let actual = if run.won() { 1.0 } else { 0.0 };
            run.delta = (32.0 * (actual - expected)).round() as i32;
            p.rating -= run.delta;
            student.rating += run.delta;
        }
    }
    if run.won() && student.solved.insert(p.id.clone()) {
        p.solves += 1
    }
}

pub(super) fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let store = &mut db.learning.puzzles;
    match op {
        "learn.start" => {
            let pid = field(data, "id");
            let p = store
                .items
                .get(pid)
                .ok_or("作品がありません。問題一覧から選んでください。")?;
            if let Some(run) = store.attempts.get(uid)
                && run.puzzle == pid
                && data["restart"] != true
            {
                let current = run.clone();
                return state(db, uid, &current);
            }
            let run = Attempt {
                puzzle: pid.to_string(),
                game: p.position.game()?,
                gave_up: false,
                nonce: id(),
                delta: 0,
            };
            store.attempts.insert(uid.to_string(), run.clone());
            state(db, uid, &run)
        }
        "learn.apply" | "learn.reveal" => {
            let last = store
                .attempts
                .get(uid)
                .filter(|r| !r.done())
                .ok_or("挑戦が終わっています。問題を選び直してください。")?;
            let mut run = if op == "learn.apply" {
                let Some(Outcome::Move(next)) = result(uid, data)? else {
                    return Err(BUSY.into());
                };
                *next
            } else {
                if last.nonce != field(data, "nonce") {
                    return Err("局面が変わりました。問題を開き直してください。".into());
                }
                let mut next = last.clone();
                next.gave_up = true;
                next
            };
            if run.nonce != last.nonce {
                return Err("局面が変わりました。再読み込みしてください。".into());
            }
            let start = last.game.log.len();
            run.nonce = id();
            let path = format!("/learn/puzzles/{}", run.puzzle);
            for mv in &run.game.log[start..] {
                if mv.seat == 0
                    && !mv.penalty
                    && mv.value.bytes().all(|c| c.is_ascii_digit())
                    && let Action::Play { cards, .. } = &mv.action
                {
                    let letters = cards
                        .iter()
                        .filter_map(|c| c.chars().next())
                        .collect::<String>();
                    encounter(db, uid, "learn", &mv.value, &letters, &path);
                }
            }
            if run.done() {
                finish(db, uid, &mut run)
            }
            db.learning
                .puzzles
                .attempts
                .insert(uid.to_string(), run.clone());
            state(db, uid, &run)
        }
        "learn.publish" => {
            registered(db, uid)?;
            let Some(Outcome::Proof(position, proof)) = result(uid, data)? else {
                return Err(BUSY.into());
            };
            if proof.winner != Some(0) {
                return Err("必勝手順を確認できません。局面を編集してください。".into());
            }
            let title = text(data, "title", 60)?;
            if db
                .learning
                .puzzles
                .items
                .values()
                .any(|p| p.author == uid && p.title == title)
            {
                return Err("同じ題名で公開済みです。題名を変えてください。".into());
            }
            let p = Puzzle {
                id: id(),
                title,
                author: uid.to_string(),
                collection: field(data, "collection").chars().take(40).collect(),
                position: *position,
                proof,
                intended: field(data, "intended").chars().take(1000).collect(),
                rating: 1200,
                attempts: 0,
                solves: 0,
                votes: Default::default(),
                at: now(),
            };
            let response = json!({"id":p.id});
            db.learning.puzzles.items.insert(p.id.clone(), p);
            Ok(response)
        }
        "learn.vote" => {
            registered(db, uid)?;
            let pid = field(data, "id");
            let store = &mut db.learning.puzzles;
            let p = store
                .items
                .get_mut(pid)
                .ok_or("作品が見つかりません。一覧から選んでください。")?;
            if p.author == uid
                || !store
                    .students
                    .get(uid)
                    .is_some_and(|u| u.attempted.contains(pid))
            {
                return Err("評価できません。他の人の問題に挑戦してから評価してください。".into());
            }
            let n = data["score"]
                .as_u64()
                .filter(|n| (1..=5).contains(n))
                .ok_or("評価は1〜5から選んでください。")?;
            p.votes.insert(uid.to_string(), n as u8);
            Ok(json!({}))
        }
        _ => Err("操作が見つかりません。ページを更新してください。".into()),
    }
}

pub(super) fn ranking(db: &Db) -> Value {
    let mut rows=db.learning.puzzles.students.iter().filter_map(|(uid,s)|{
        let u=db.users.get(uid).filter(|u|u.registered())?;
        Some(json!({"id":uid,"name":u.name,"handle":u.handle,"rating":s.rating,"solved":s.solved.len()}))
    }).collect::<Vec<_>>();
    rows.sort_by_key(|v| std::cmp::Reverse((v["rating"].as_i64(), v["solved"].as_u64())));
    rows.truncate(100);
    json!(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_puzzles() {
        let puzzles = builtins();
        for p in &puzzles {
            let mut g = p.position.game().unwrap();
            for act in &p.proof.line {
                g.act(g.turn, act.clone()).unwrap()
            }
            assert!(g.finished() && g.rank[0] == 0, "{}", p.id)
        }
        assert_eq!(
            puzzles.len(),
            8,
            "{:?}",
            puzzles.iter().map(|p| &p.id).collect::<Vec<_>>()
        );
    }
}

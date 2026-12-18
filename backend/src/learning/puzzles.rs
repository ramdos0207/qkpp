pub(super) mod official;
mod review;

use crate::{Db, Reply, day, encounter, field, id, now, registered, text};
use qk_engine::{Action, Field, Game, Settings, Solution};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{LazyLock, Mutex},
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Puzzles {
    #[serde(deserialize_with = "official::load")]
    pub(super) items: BTreeMap<String, Puzzle>,
    pub(super) attempts: HashMap<String, Attempt>,
    pub(super) students: HashMap<String, Student>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Puzzle {
    pub(super) id: String,
    title: String,
    pub(super) author: String,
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
pub(super) struct Student {
    pub(super) rating: i32,
    attempted: HashSet<String>,
    pub(super) solved: HashSet<String>,
    #[serde(default)]
    history: VecDeque<review::Record>,
    // Guest history is private and provisional until registration. Rating
    // changes need a separate ledger as the review list drops older attempts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guest_day: Option<i64>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub(super) pending: HashMap<String, i32>,
}

impl Default for Student {
    fn default() -> Self {
        Self {
            rating: 1200,
            attempted: Default::default(),
            solved: Default::default(),
            history: VecDeque::new(),
            guest_day: None,
            pending: HashMap::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Attempt {
    nonce: String,
    pub(super) puzzle: String,
    game: Game,
    gave_up: bool,
    delta: i32,
    #[serde(default)]
    study: Vec<review::Study>,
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

impl Default for Puzzles {
    fn default() -> Self {
        Self {
            items: official::OFFICIAL.clone(),
            students: Default::default(),
            attempts: Default::default(),
        }
    }
}

impl Puzzles {
    fn expire_guest(&mut self, uid: &str, today: i64) {
        // A guest can continue an unfinished puzzle after midnight. Completed
        // attempts (including legacy rows without a date) cannot be reopened.
        if self.students.get(uid).and_then(|s| s.guest_day) != Some(today) {
            self.students.remove(uid);
            if self.attempts.get(uid).is_some_and(Attempt::done) {
                self.attempts.remove(uid);
            }
        }
    }

    pub(super) fn transfer(&mut self, uid: &str, today: i64) {
        self.expire_guest(uid, today);
        if let Some(s) = self.students.get_mut(uid) {
            for (id, delta) in s.pending.drain() {
                if let Some(p) = self.items.get_mut(&id) {
                    p.rating -= delta;
                    p.attempts += 1;
                    p.solves += u32::from(s.solved.contains(&id));
                }
            }
        }
    }
}

fn student<'a>(db: &'a Db, uid: &str) -> Option<&'a Student> {
    db.learning.puzzles.students.get(uid).filter(|s| {
        db.users.get(uid).is_some_and(|u| u.registered()) || s.guest_day == Some(day(now()))
    })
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
    Analysis(Box<review::Analysis>),
}
struct Job {
    owner: String,
    kind: JobKind,
    started: i64,
    result: Option<Result<Outcome, String>>,
}
#[derive(PartialEq, Eq)]
enum JobKind {
    Proof,
    Move,
    Analysis,
}
static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Default::default);
const BUSY: &str = "検証が混み合っています。少し待ってから再度お試しください。";
fn queue(
    uid: &str,
    kind: JobKind,
    compute: impl FnOnce() -> Result<Outcome, String> + Send + 'static,
) -> Reply {
    let mut jobs = JOBS.lock().map_err(|_| BUSY)?;
    jobs.retain(|_, job| job.started + 600_000 > now());
    if jobs.values().filter(|j| j.result.is_none()).count() >= 3
        || jobs.values().any(|j| j.owner == uid && j.result.is_none())
    {
        return Err(BUSY.into());
    }
    // Reviewing a move or checking a draft in a second tab must not
    // discard a completed answer waiting for learn.apply in the first.
    jobs.retain(|_, job| job.owner != uid || job.kind != kind);
    if jobs.len() >= 256 {
        return Err(BUSY.into());
    }
    let token = id();
    jobs.insert(
        token.clone(),
        Job {
            owner: uid.into(),
            kind,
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

fn info(db: &Db, uid: &str, p: &Puzzle, student: Option<&Student>) -> Value {
    let author = db.users.get(&p.author);
    let name = if p.author.is_empty() {
        "QK++"
    } else {
        author.map_or("退会したユーザー", |u| u.name.as_str())
    };
    let average = (!p.votes.is_empty())
        .then(|| p.votes.values().map(|&x| x as u32).sum::<u32>() as f64 / p.votes.len() as f64);
    json!({"id":p.id,"title":p.title,"author":name,"handle":author.map(|u|&u.handle),"official":p.author.is_empty(),
        "mine":p.author==uid,"collection":p.collection,"preset":p.position.settings.preset,"rating":p.rating,
        "attempts":p.attempts,"solves":p.solves,"average":average,"votes":p.votes.len(),"vote":p.votes.get(uid),
        "attempted":student.is_some_and(|u|u.attempted.contains(&p.id)),"solved":student.is_some_and(|u|u.solved.contains(&p.id))})
}

fn state(db: &Db, uid: &str, run: &Attempt) -> Reply {
    let p = &db.learning.puzzles.items[&run.puzzle];
    let g = &run.game;
    let mut body = json!({"puzzle":info(db,uid,p,student(db,uid)),"hands":g.hands,"deck":g.deck,"discard":g.discard,
        "field":g.field,"drew":g.drew,"revolution":g.revolution,"log":g.log,"nonce":run.nonce,
        "finished":run.done(),"won":run.won(),"gaveUp":run.gave_up,"delta":run.delta,"study":run.study});
    if let Some(hint) = official::hint(&p.id) {
        body["hint"] = json!(hint);
    }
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
            let student = student(db, uid);
            let rows = store
                .items
                .values()
                .map(|p| info(db, uid, p, student))
                .collect::<Vec<_>>();
            Ok(
                json!({"today":today,"rating":student.map_or(1200,|s|s.rating),"items":rows,
                "solved":student.map_or(0,|s|s.solved.len()),"recent":student.map(Student::recent).unwrap_or_default()}),
            )
        }
        "learn.analyze" | "learn.puzzle"
            if (data.get("record").is_some()
                || store.attempts.get(uid).is_some_and(Attempt::done))
                && store.students.contains_key(uid)
                && student(db, uid).is_none() =>
        {
            Err("ゲストの解答履歴は日本時間の当日分のみです。問題を開き直してください。".into())
        }
        "learn.analyze" => store.analyze(uid, data),
        "learn.puzzle" if data.get("record").is_some() => {
            let run = store.recover(uid, data, false)?;
            state(db, uid, &run)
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
            let mut position: Position = serde_json::from_value(data["position"].clone())
                .map_err(|_| "局面が不正です。札と場を確認してください。")?;
            let game = position.game()?;
            // A single joker clears immediately. Older saved games still
            // need to reopen, but no new work may start on that field.
            if !game.settings.is_classic() && game.field.as_ref().is_some_and(|f| f.value == "X") {
                return Err(
                    "Xの1枚出しはすぐに場が流れます。場を空にして手番を選び直してください。".into(),
                );
            }
            // Store exactly the field evaluated by the engine. Editors may
            // omit the value or send a stale staircase flag from a replay.
            position.field.clone_from(&game.field);
            queue(uid, JobKind::Proof, move || {
                Ok(Outcome::Proof(Box::new(position), game.solve()?))
            })
        }
        "learn.move" => {
            let mut run = store
                .attempts
                .get(uid)
                .filter(|r| r.nonce == field(data, "nonce"))
                .ok_or("他の画面で局面が変わりました。問題を開き直してください。")?
                .clone();
            let action: Action = serde_json::from_value(data["action"].clone())
                .map_err(|_| "手が不正です。札を選び直してください。")?;
            run.remember(data);
            queue(uid, JobKind::Move, move || {
                Ok(Outcome::Move(Box::new(run.play(action)?)))
            })
        }
        "learn.poll" => match result(uid, data)? {
            Some(Outcome::Proof(_, proof)) => Ok(json!({"ready":true,"proof":proof})),
            Some(Outcome::Analysis(payload)) => Ok(json!({"ready":true,"analysis":payload})),
            Some(Outcome::Move(_)) => Ok(json!({"ready":true})),
            None => Ok(json!({"ready":false})),
        },
        _ => Err("unknown".into()),
    }
}

fn finish(db: &mut Db, uid: &str, run: &mut Attempt, guest_day: Option<i64>) {
    let store = &mut db.learning.puzzles;
    let p = store.items.get_mut(&run.puzzle).unwrap();
    let student = store.students.entry(uid.to_string()).or_default();
    student.guest_day = guest_day;
    let first = student.attempted.insert(p.id.clone());
    if first {
        if uid != p.author {
            let expected = 1.0 / (1.0 + 10f64.powf((p.rating - student.rating) as f64 / 400.0));
            let actual = if run.won() { 1.0 } else { 0.0 };
            run.delta = (32.0 * (actual - expected)).round() as i32;
            student.rating += run.delta;
        }
        if guest_day.is_some() {
            student.pending.insert(p.id.clone(), run.delta);
        } else {
            p.rating -= run.delta;
            p.attempts += 1;
        }
    }
    if run.won() && student.solved.insert(p.id.clone()) && guest_day.is_none() {
        p.solves += 1
    }
    student.archive(run);
}

pub(super) fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let guest_day = (!db.users.get(uid).is_some_and(|u| u.registered())).then(|| day(now()));
    let store = &mut db.learning.puzzles;
    if let Some(today) = guest_day {
        store.expire_guest(uid, today);
    }
    match op {
        "learn.bookmark" => store.bookmark(uid, data),
        "learn.start" if data.get("record").is_some() => {
            let run = store.recover(uid, data, true)?;
            store.attempts.insert(uid.into(), run.clone());
            state(db, uid, &run)
        }
        "learn.start" => {
            let pid = field(data, "id");
            let p = store
                .items
                .get(pid)
                .ok_or("作品がありません。問題一覧から選んでください。")?;
            if let Some(run) = store.attempts.get_mut(uid)
                && run.puzzle == pid
                && data["restart"] != true
            {
                if run.study.is_empty() {
                    run.restore_steps();
                    if run.done() {
                        store.students.entry(uid.into()).or_default().archive(run);
                    }
                }
                let current = run.clone();
                return state(db, uid, &current);
            }
            let run = Attempt {
                puzzle: pid.to_string(),
                game: p.position.game()?,
                gave_up: false,
                nonce: id(),
                delta: 0,
                study: vec![],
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
                next.remember(data);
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
                // Classic records encode a strength index, not a played number.
                if !run.game.settings.is_classic()
                    && mv.seat == 0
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
                finish(db, uid, &mut run, guest_day)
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

//! A review is available only to the person who finished the puzzle. Retain
//! the actual moves, including CPU turns. Replaying the exact prefix preserves
//! draws, pending cards and penalties that a position editor would lose.
use super::{Action, Attempt, Game, Position, Puzzles, Solution, Student};
use crate::{Reply, field, id, now};
use qk_engine::MoveRecord;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Study {
    index: usize,
    marked: bool,
    ms: u64,
}

impl Attempt {
    /// Older installations kept the game and no per-turn study metadata.
    pub(super) fn restore_steps(&mut self) {
        if !self.study.is_empty() {
            return;
        }
        for (index, _) in self
            .game
            .log
            .iter()
            .enumerate()
            .filter(|(_, m)| m.seat == 0)
        {
            self.study.push(Study {
                index,
                marked: false,
                ms: 0,
            });
        }
        if self.gave_up {
            self.study.push(Study {
                index: self.game.log.len(),
                marked: true,
                ms: 0,
            });
        }
    }

    pub(super) fn remember(&mut self, data: &Value) {
        self.study.push(Study {
            index: self.game.log.len(),
            marked: data["marked"] == true,
            // Self-reported thinking time helps find a turn. Never use it to
            // compute an Elo change, solve count or public ranking.
            ms: data["ms"].as_u64().unwrap_or(0).min(3_600_000),
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Record {
    record: String,
    puzzle: String,
    at: i64,
    won: bool,
    gave_up: bool,
    delta: i32,
    actions: Vec<Action>,
    study: Vec<Study>,
}

impl Student {
    pub(super) fn archive(&mut self, run: &Attempt) {
        let record = Record {
            record: run.nonce.clone(),
            puzzle: run.puzzle.clone(),
            at: now(),
            won: run.won(),
            gave_up: run.gave_up,
            delta: run.delta,
            actions: run.game.log.iter().map(|r| r.action.clone()).collect(),
            study: run.study.clone(),
        };
        self.history.push_front(record);
        // Keep the latest result, even when an unusual puzzle took many moves.
        let mut actions = 0;
        let count = self
            .history
            .iter()
            .take(24)
            .take_while(|r| {
                actions += r.actions.len();
                actions <= 512
            })
            .count();
        self.history.truncate(count.max(1));
    }

    pub(super) fn recent(&self) -> Vec<Value> {
        self.history
            .iter()
            .map(|r| {
                json!({
                    "record":r.record,"id":r.puzzle,"at":r.at,"won":r.won,"gaveUp":r.gave_up,
                    "marked":r.study.iter().filter(|t|t.marked).count()
                })
            })
            .collect()
    }
}

const MISSING: &str = "解答の履歴が見つかりません。復習の一覧を開き直してください。";
const BAD_TURN: &str = "自分の手番を選んでください。";

pub(super) fn index(data: &Value) -> Result<usize, String> {
    data["index"]
        .as_u64()
        .and_then(|idx| usize::try_from(idx).ok())
        .ok_or_else(|| BAD_TURN.into())
}

impl Puzzles {
    fn history(&self, uid: &str, data: &Value) -> Result<&Record, String> {
        let key = field(data, "record");
        self.students
            .get(uid)
            .and_then(|s| s.history.iter().find(|r| r.record == key))
            .ok_or_else(|| MISSING.into())
    }

    pub(super) fn recover(&self, uid: &str, data: &Value, retry: bool) -> Result<Attempt, String> {
        let record = self.history(uid, data)?;
        if record.puzzle != field(data, "id") {
            return Err(MISSING.into());
        }
        let initial = &self.items.get(&record.puzzle).ok_or(MISSING)?.position;
        if retry {
            let cutoff = index(data)?;
            let game = record.turn(initial, cutoff)?;
            Ok(Attempt {
                game,
                puzzle: record.puzzle.clone(),
                nonce: id(),
                gave_up: false,
                delta: 0,
                study: record
                    .study
                    .iter()
                    .filter(|s| s.index < cutoff)
                    .cloned()
                    .collect(),
            })
        } else {
            let game = record.replay(initial, &record.actions)?;
            if !game.finished() && !record.gave_up {
                return Err(MISSING.into());
            }
            Ok(Attempt {
                game,
                puzzle: record.puzzle.clone(),
                nonce: record.record.clone(),
                gave_up: record.gave_up,
                delta: record.delta,
                study: record.study.clone(),
            })
        }
    }

    pub(super) fn bookmark(&mut self, uid: &str, data: &Value) -> Reply {
        let key = field(data, "record");
        let idx = index(data)?;
        let marked = data["marked"]
            .as_bool()
            .ok_or("復習するかどうかを選んでください。")?;
        let record = self
            .students
            .get_mut(uid)
            .and_then(|s| s.history.iter_mut().find(|r| r.record == key))
            .ok_or(MISSING)?;
        let step = record
            .study
            .iter_mut()
            .find(|s| s.index == idx)
            .ok_or(BAD_TURN)?;
        step.marked = marked;
        if let Some(last) = self.attempts.get_mut(uid).filter(|a| a.nonce == key) {
            last.study.clone_from(&record.study);
        }
        Ok(json!({}))
    }

    pub(super) fn analyze(&self, uid: &str, data: &Value) -> Reply {
        let record = self.history(uid, data)?.clone();
        let initial = self
            .items
            .get(&record.puzzle)
            .ok_or(MISSING)?
            .position
            .clone();
        let idx = index(data)?;
        super::queue(uid, move || {
            let snapshot = record.turn(&initial, idx)?;
            let played = record.actions.get(idx).cloned();
            Ok(super::Outcome::Analysis(Box::new(Analysis::get(
                snapshot, played,
            )?)))
        })
    }
}

impl Record {
    fn replay(&self, position: &Position, actions: &[Action]) -> Result<Game, String> {
        let mut g = position.game()?;
        for a in actions {
            g.act(g.turn, a.clone())?;
        }
        Ok(g)
    }
    fn turn(&self, position: &Position, index: usize) -> Result<Game, String> {
        let prefix = self.actions.get(..index).ok_or(BAD_TURN)?;
        if index == self.actions.len() && !self.gave_up {
            return Err(BAD_TURN.into());
        }
        let game = self.replay(position, prefix)?;
        if game.turn != 0 || game.finished() {
            return Err(BAD_TURN.into());
        }
        Ok(game)
    }
}

#[derive(Clone, Serialize)]
pub(super) struct Analysis {
    position: Position,
    discard: Vec<String>,
    drew: bool,
    proof: Solution,
    line: Vec<MoveRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    played: Option<Action>,
    after: Option<usize>,
    response: Vec<MoveRecord>,
}

impl Analysis {
    fn simulate(g: &Game, line: &[Action]) -> Result<Vec<MoveRecord>, String> {
        let mut g = g.clone();
        g.log.clear();
        for a in line {
            g.act(g.turn, a.clone())?;
        }
        Ok(g.log)
    }
    fn get(mut g: Game, played: Option<Action>) -> Result<Self, String> {
        let proof = g.solve()?;
        let mut result = Self {
            position: Position {
                settings: g.settings.clone(),
                hands: g.hands.clone(),
                deck: g.deck.iter().cloned().collect(),
                field: g.field.clone(),
                turn: g.turn,
                revolution: g.revolution,
            },
            discard: g.discard.iter().cloned().collect(),
            drew: g.drew,
            line: Self::simulate(&g, &proof.line)?,
            proof,
            played,
            after: None,
            response: vec![],
        };
        if let Some(action) = &result.played {
            g.act(0, action.clone())?;
            if g.finished() {
                result.after = g.rank.first().copied();
            } else if action == &result.proof.best {
                result.after = result.proof.winner;
                result.response = result.line.iter().skip(1).cloned().collect();
            } else {
                // A winning move need not be listed among the shortest proof's
                // first moves. Solve the actual continuation before grading it.
                let alternative = g.solve()?;
                result.after = alternative.winner;
                result.response = Self::simulate(&g, &alternative.line)?;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Db, User,
        learning::{read, write},
    };
    use std::{sync::Mutex, thread::sleep, time::Duration};

    // Solver jobs share a bounded queue with the other server tests.
    static LOCK: Mutex<()> = Mutex::new(());
    fn setup() -> (Db, String) {
        let mut db = Db::default();
        let uid = id();
        db.users.insert(
            uid.clone(),
            User {
                id: uid.clone(),
                handle: "student".into(),
                name: "学習者".into(),
                ..Default::default()
            },
        );
        (db, uid)
    }
    fn poll(db: &Db, uid: &str, ticket: &Value) -> Value {
        for _ in 0..500 {
            let state = read(db, uid, "learn.poll", ticket).unwrap();
            if state["ready"] == true {
                return state;
            }
            sleep(Duration::from_millis(5));
        }
        panic!("solver job did not finish")
    }
    fn step(db: &mut Db, uid: &str, run: &Value, action: Value) -> Value {
        let ticket = read(
            db,
            uid,
            "learn.move",
            &json!({"nonce":run["nonce"],"action":action,"ms":1200,"marked":true}),
        )
        .unwrap();
        poll(db, uid, &ticket);
        write(db, uid, "learn.apply", &ticket).unwrap()
    }

    #[test]
    fn guest_ratings_are_provisional_until_same_day_registration() {
        let _lock = LOCK.lock().unwrap();
        let (mut db, uid) = setup();
        db.users.get_mut(&uid).unwrap().handle.clear();
        let puzzle = json!({"id":"single","restart":true});
        let run = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
        let win = step(&mut db, &uid, &run, json!({"type":"play","cards":["J"]}));
        assert_eq!(win["won"], true);
        let delta = win["delta"].as_i64().unwrap() as i32;
        assert!(delta > 0);
        // More retries than the review list can hold must neither erase the
        // first result nor grant credit a second time.
        for _ in 0..25 {
            let run = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
            let retry = write(&mut db, &uid, "learn.reveal", &run).unwrap();
            assert_eq!(retry["delta"], 0);
        }
        let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        let guest = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
        assert_eq!(guest["rating"], 1200 + delta);
        assert_eq!(guest["solved"], 1);
        assert_eq!(guest["recent"].as_array().unwrap().len(), 24);
        assert_eq!(crate::learning::ranking(&db), json!([]));
        let p = &db.learning.puzzles.items["single"];
        let initial = p.rating;
        assert_eq!((p.attempts, p.solves), (0, 0));
        db.users.get_mut(&uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut db, &uid);
        let p = &db.learning.puzzles.items["single"];
        assert_eq!((p.attempts, p.solves, p.rating), (1, 1, initial - delta));
        let member = &crate::learning::ranking(&db)[0];
        assert_eq!(member["solved"], 1);
        assert_eq!(member["rating"], 1200 + delta);
        let retry = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
        assert_eq!(
            write(&mut db, &uid, "learn.reveal", &retry).unwrap()["delta"],
            0
        );
        assert_eq!(db.learning.puzzles.items["single"].attempts, 1);
    }

    #[test]
    fn registration_drops_stale_guest_puzzles_and_keeps_new_results() {
        let (mut db, uid) = setup();
        db.users.get_mut(&uid).unwrap().handle.clear();
        let yesterday = json!({"id":"cut"});
        let run = write(&mut db, &uid, "learn.start", &yesterday).unwrap();
        let loss = write(&mut db, &uid, "learn.reveal", &run).unwrap();
        db.learning
            .puzzles
            .students
            .get_mut(&uid)
            .unwrap()
            .guest_day = Some(crate::day(now()) - 1);
        let stale = json!({"id":"cut","record":loss["nonce"]});
        assert!(read(&db, &uid, "learn.puzzle", &stale).is_err());
        let fresh = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
        assert_eq!(fresh["rating"], 1200);
        assert_eq!(fresh["recent"], json!([]));
        let mut immediately = db.clone();
        immediately.users.get_mut(&uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut immediately, &uid);
        assert!(read(&immediately, &uid, "learn.puzzle", &yesterday).is_err());
        assert_eq!(crate::learning::ranking(&immediately), json!([]));

        let today = write(&mut db, &uid, "learn.start", &json!({"id":"single"})).unwrap();
        let new = write(&mut db, &uid, "learn.reveal", &today).unwrap();
        db.users.get_mut(&uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut db, &uid);
        assert!(read(&db, &uid, "learn.puzzle", &stale).is_err());
        let catalog = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
        assert_eq!(catalog["rating"], 1200 + new["delta"].as_i64().unwrap());
        assert_eq!(catalog["recent"].as_array().unwrap().len(), 1);
        assert_eq!(db.learning.puzzles.items["cut"].attempts, 0);
        assert_eq!(db.learning.puzzles.items["single"].attempts, 1);
    }

    #[test]
    fn compare_the_actual_move_then_retry_without_rating_again() {
        let _lock = LOCK.lock().unwrap();
        let (mut db, uid) = setup();
        let start = write(&mut db, &uid, "learn.start", &json!({"id":"cut"})).unwrap();
        let loss = step(&mut db, &uid, &start, json!({"type":"play","cards":["3"]}));
        assert_eq!(loss["finished"], true);
        assert_eq!(loss["won"], false);
        let target = json!({"record":loss["nonce"],"id":"cut","index":0});
        let ticket = read(&db, &uid, "learn.analyze", &target).unwrap();
        assert!(read(&db, "someone", "learn.poll", &ticket).is_err());
        let result = poll(&db, &uid, &ticket);
        let analysis = &result["analysis"];
        assert_eq!(analysis["after"], 1);
        assert_eq!(analysis["line"][0]["value"], "57");
        assert_eq!(analysis["response"][0]["seat"], 1);
        assert_eq!(analysis["response"][0]["value"], "13");
        assert_eq!(analysis["played"]["cards"][0], "3");
        // History is private. A CPU step is never a valid study position.
        assert!(read(&db, "someone", "learn.puzzle", &target).is_err());
        assert!(read(&db, "someone", "learn.analyze", &target).is_err());
        assert!(write(&mut db, "someone", "learn.start", &target).is_err());
        let mut invalid = target.clone();
        invalid["index"] = json!(1);
        assert!(write(&mut db, &uid, "learn.start", &invalid).is_err());
        let mut toggle = target.clone();
        toggle["marked"] = json!(false);
        assert!(write(&mut db, "someone", "learn.bookmark", &toggle).is_err());
        write(&mut db, &uid, "learn.bookmark", &toggle).unwrap();
        let reopened = read(&db, &uid, "learn.puzzle", &target).unwrap();
        assert_eq!(
            reopened["study"][0],
            json!({"index":0,"marked":false,"ms":1200})
        );
        let retry = write(&mut db, &uid, "learn.start", &target).unwrap();
        assert_eq!(retry["finished"], false);
        assert!(retry.get("solution").is_none());
        let next = step(
            &mut db,
            &uid,
            &retry,
            json!({"type":"play","cards":["5","7"]}),
        );
        let win = step(&mut db, &uid, &next, json!({"type":"play","cards":["3"]}));
        assert_eq!(win["delta"], 0);
        assert_eq!(win["won"], true);
        let catalog = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
        assert_eq!(catalog["recent"][0]["won"], true);
        assert_eq!(catalog["recent"][1]["won"], false);
        assert_eq!(catalog["recent"][0]["marked"], 2);
        assert_eq!(catalog["recent"][1]["marked"], 0);
        assert_eq!(
            catalog["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == "cut")
                .unwrap()["attempts"],
            1
        );
    }
    #[test]
    fn keep_draw_flag_and_replay_penalty_that_is_actually_winning() {
        let _lock = LOCK.lock().unwrap();
        let (mut db, uid) = setup();
        let start = write(&mut db, &uid, "learn.start", &json!({"id":"detour"})).unwrap();
        let drawn = step(&mut db, &uid, &start, json!({"type":"draw"}));
        let foul = step(
            &mut db,
            &uid,
            &drawn,
            json!({"type":"play","cards":["2","4"]}),
        );
        assert_eq!(foul["log"][1]["penalty"], true);
        let reveal = write(
            &mut db,
            &uid,
            "learn.reveal",
            &json!({"nonce":foul["nonce"],"marked":true}),
        )
        .unwrap();
        let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        let target = json!({"record":reveal["nonce"],"id":"detour","index":1});
        let ticket = read(&db, &uid, "learn.analyze", &target).unwrap();
        let answer = poll(&db, &uid, &ticket);
        assert_eq!(answer["analysis"]["after"], 0);
        assert_eq!(answer["analysis"]["drew"], true);
        let retry = write(&mut db, &uid, "learn.start", &target).unwrap();
        assert_eq!(retry["hands"], drawn["hands"]);
        assert_eq!(retry["drew"], true);
        assert_eq!(retry["log"], drawn["log"]);
        assert_eq!(retry["study"], drawn["study"]);
    }
    #[test]
    fn revealed_position_keeps_the_real_recycled_deck() {
        let _lock = LOCK.lock().unwrap();
        let (mut db, uid) = setup();
        let start = write(&mut db, &uid, "learn.start", &json!({"id":"pocket"})).unwrap();
        let next = step(
            &mut db,
            &uid,
            &start,
            json!({"type":"play","cards":["Q","K"]}),
        );
        let reveal = write(
            &mut db,
            &uid,
            "learn.reveal",
            &json!({"nonce":next["nonce"]}),
        )
        .unwrap();
        let target = json!({"record":reveal["nonce"],"id":"pocket","index":2});
        let ticket = read(&db, &uid, "learn.analyze", &target).unwrap();
        let info = poll(&db, &uid, &ticket);
        assert!(info["analysis"].get("played").is_none());
        assert_eq!(info["analysis"]["discard"], next["discard"]);
        let retry = write(&mut db, &uid, "learn.start", &target).unwrap();
        assert_eq!(retry["discard"], next["discard"]);
        assert_eq!(retry["deck"], next["deck"]);
        assert_eq!(retry["field"], next["field"]);
    }
    #[test]
    fn retain_only_recent_attempts() {
        let (mut db, uid) = setup();
        for _ in 0..30 {
            let start = write(
                &mut db,
                &uid,
                "learn.start",
                &json!({"id":"pair","restart":true}),
            )
            .unwrap();
            write(
                &mut db,
                &uid,
                "learn.reveal",
                &json!({"nonce":start["nonce"]}),
            )
            .unwrap();
        }
        let catalog = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
        assert_eq!(catalog["recent"].as_array().unwrap().len(), 24);
    }
}

//! Solo speed practice. The server deals a guaranteed-solvable 11-card hand,
//! validates each play with the standard engine and measures the elapsed time.
use crate::{Db, Reply, day, encounter, field, id, now};
use qk_engine::{Action, Game, Settings};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Races {
    pub(super) runs: HashMap<String, Run>,
    pub(super) scores: HashMap<String, HashMap<String, Score>>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Run {
    id: String,
    key: String,
    start: i64,
    penalty: i64,
    hand: Vec<String>,
    extra: Vec<String>,
    log: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Score {
    pub(super) time: i64,
    pub(super) steps: usize,
    pub(super) at: i64,
}

impl Races {
    pub(super) fn transfer(&mut self, uid: &str, today: i64) {
        for board in self.scores.values_mut() {
            if board.get(uid).is_some_and(|s| day(s.at) != today) {
                board.remove(uid);
            }
        }
        if self
            .runs
            .get(uid)
            .is_some_and(|r| r.key != "time" && day(r.start) != today)
        {
            self.runs.remove(uid);
        }
    }
}

pub(super) fn key(daily: bool, at: i64) -> String {
    if daily {
        format!("daily-{}", day(at))
    } else {
        "time".to_string()
    }
}

fn deal(mut rng: StdRng) -> (Vec<String>, Vec<String>) {
    let mut deck: Vec<String> = "A23456789TJQK"
        .chars()
        .flat_map(|r| "shdc".chars().map(move |s| format!("{r}{s}")))
        .collect();
    deck.shuffle(&mut rng);
    let mut hand = Vec::new();
    // Partition by length, then sample random cards until each group is a
    // prime. Re-shuffle so the hidden grouping gives no solution hint.
    for count in [3, 2, 3, 3] {
        loop {
            let text: String = deck
                .iter()
                .take(count)
                .map(|c| c.chars().next().unwrap())
                .collect();
            if qk_math::evaluate(&json!({"op":"prime","input":text}))
                .is_ok_and(|v| v["prime"] == true)
            {
                hand.extend(deck.drain(..count));
                break;
            }
            deck.shuffle(&mut rng);
        }
    }
    hand.shuffle(&mut rng);
    (hand, deck)
}

pub(super) fn scores(db: &Db, data: &Value) -> Reply {
    let name = key(data["daily"] == true, now());
    let mut scores:Vec<_>=db.learning.race.scores.get(&name).into_iter().flatten().filter_map(|(uid,s)|{
        let user=db.users.get(uid).filter(|u|u.registered())?;
        Some(json!({"name":user.name,"handle":user.handle,"time":s.time,"steps":s.steps,"at":s.at}))
    }).collect();
    scores.sort_by_key(|s| (s["time"].as_i64(), s["steps"].as_u64(), s["at"].as_i64()));
    scores.truncate(100);
    Ok(json!(scores))
}

pub(super) fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let daily = data["daily"] == true;
    // A request straddling midnight must not deal one day's cards while
    // registering the run against a different day.
    let now = now();
    let which = key(daily, now);
    let mut play = None;
    let mut mistake = false;
    if op == "learn.race" {
        let seed = if daily {
            day(now) as u64 ^ 0x514b_2b2b
        } else {
            rand::thread_rng().r#gen()
        };
        let (hand, extra) = deal(StdRng::seed_from_u64(seed));
        db.learning.race.runs.insert(
            uid.to_string(),
            Run {
                id: id(),
                key: which.clone(),
                start: now,
                penalty: 0,
                hand,
                extra,
                log: vec![],
            },
        );
    }
    let run = db
        .learning
        .race
        .runs
        .get_mut(uid)
        .filter(|run| {
            run.key == which
                && (op == "learn.race"
                    || (run.id == field(data, "id") && data["step"] == run.log.len()))
        })
        .ok_or("挑戦の状態が変わりました。最初からやり直してください。")?;
    if op == "learn.draw" {
        let card = run
            .extra
            .pop()
            .ok_or("山札がありません。出す札を選ぶかやり直してください。")?;
        run.log.push(format!("D({})", &card[..1]));
        run.hand.push(card);
        run.penalty += 3000;
    } else if op == "learn.play" {
        let action: Action = serde_json::from_value(data["action"].clone())
            .map_err(|_| "出し方が不正です。札を選び直してください。")?;
        let Action::Play { cards, .. } = &action else {
            return Err("札を選んでください。".into());
        };
        let main = cards
            .iter()
            .filter_map(|s| s.chars().next())
            .collect::<String>();
        let mut game = Game::position(
            Settings::default(),
            vec![run.hand.clone(), vec!["2".to_string()]],
            vec![],
            None,
            0,
            false,
        )?;
        game.act(0, action)?;
        let last = game
            .log
            .last()
            .ok_or("判定できません。選び直してください。")?;
        run.log.push(last.text.clone());
        mistake = last.penalty;
        if mistake {
            run.penalty += 10_000
        } else {
            run.hand.clone_from(&game.hands[0]);
            play = Some((last.value.clone(), main))
        }
    }
    let finished = run.hand.is_empty();
    let elapsed = now - run.start + run.penalty;
    let mut payload = json!({"id":run.id,"hand":run.hand,"step":run.log.len(),"log":run.log,
        "penalty":run.penalty,"elapsed":elapsed,"remaining":run.extra.len(),"mistake":mistake,"record":false});
    if finished {
        let score = Score {
            time: elapsed,
            steps: run.log.len(),
            at: now,
        };
        let board = db.learning.race.scores.entry(which).or_default();
        // Yesterday's guest personal best must not hide a slower performance
        // that is eligible for transfer today. Members keep their all-time PB.
        let guest = !db.users.get(uid).is_some_and(|u| u.registered());
        if board
            .get(uid)
            .is_none_or(|s| score.time < s.time || guest && day(s.at) != day(now))
        {
            board.insert(uid.to_string(), score);
            payload["record"] = json!(true);
        }
        db.learning.race.runs.remove(uid);
    }
    if let Some((n, cards)) = play {
        let path = if daily { "/learn/daily" } else { "/learn/time" };
        encounter(db, uid, "learn", &n, &cards, path)
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guest_only_brings_todays_daily_and_personal_best() {
        let mut db = Db::default();
        let uid = "runner";
        let at = now();
        let old = at - 86_400_000;
        db.users.insert(
            uid.into(),
            crate::User {
                id: uid.into(),
                ..Default::default()
            },
        );
        let daily = key(true, at);
        let previous = key(true, old);
        for (board, when) in [("time", old), (&previous, old), (&daily, at)] {
            db.learning
                .race
                .scores
                .entry(board.into())
                .or_default()
                .insert(
                    uid.into(),
                    Score {
                        time: 10,
                        steps: 1,
                        at: when,
                    },
                );
        }
        assert_eq!(scores(&db, &json!({})).unwrap(), json!([]));
        let mut immediately = db.clone();
        immediately.users.get_mut(uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut immediately, uid);
        assert_eq!(scores(&immediately, &json!({})).unwrap(), json!([]));
        assert_eq!(
            scores(&immediately, &json!({"daily":true})).unwrap()[0]["handle"],
            "member"
        );
        assert!(!immediately.learning.race.scores[&previous].contains_key(uid));

        // A slower finish today is still the first eligible score. Members
        // retain their earlier best across days under the same conditions.
        let play = json!({"id":"run","step":0,"action":{"type":"play","cards":["J"]}});
        let finish = |db: &mut Db| {
            db.learning.race.runs.insert(
                uid.into(),
                Run {
                    id: "run".into(),
                    key: "time".into(),
                    start: at - 5000,
                    penalty: 0,
                    hand: vec!["J".into()],
                    extra: vec![],
                    log: vec![],
                },
            );
            write(db, uid, "learn.play", &play).unwrap()
        };
        let mut member = db.clone();
        member.users.get_mut(uid).unwrap().handle = "old".into();
        assert_eq!(finish(&mut member)["record"], false);
        let result = finish(&mut db);
        assert_eq!(result["record"], true);
        db.users.get_mut(uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut db, uid);
        assert_eq!(
            scores(&db, &json!({})).unwrap()[0]["time"],
            result["elapsed"]
        );
    }

    #[test]
    fn same_daily_deal() {
        for seed in 0..100 {
            let first = deal(StdRng::seed_from_u64(seed));
            let second = deal(StdRng::seed_from_u64(seed));
            assert_eq!(first, second);
            assert_eq!(first.0.len(), 11);
            let mut all = first.0;
            all.extend(first.1);
            all.sort();
            all.dedup();
            assert_eq!(all.len(), 52);
        }
    }
}

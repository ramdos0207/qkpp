use crate::{
    Db, User, id,
    learning::{read, write},
    now,
};
use serde_json::{Value, json};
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
        &json!({"nonce":run["nonce"],"action":action}),
    )
    .unwrap();
    poll(db, uid, &ticket);
    write(db, uid, "learn.apply", &ticket).unwrap()
}

fn position(hands: Value) -> Value {
    json!({"position":{
        "settings":qk_engine::Settings::default(), "hands":hands,
        "field":null,"turn":0,"deck":[],"revolution":false
    }})
}

fn submission(ticket: &Value) -> Value {
    json!({"ticket":ticket["ticket"],"title":"検証用の局面"})
}

#[test]
fn a_win_requiring_a_cpu_pass_cannot_be_published_with_no_cpu_turn() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    let mut input = position(json!([["2", "5"], ["4"]]));
    let normal = read(&db, &uid, "learn.verify", &input).unwrap();
    assert_eq!(poll(&db, &uid, &normal)["proof"]["winner"], 0);
    input["position"]["noCpuTurn"] = json!(true);
    let ticket = read(&db, &uid, "learn.verify", &input).unwrap();
    assert_eq!(poll(&db, &uid, &ticket)["proof"]["winner"], 1);
    assert!(write(&mut db, &uid, "learn.publish", &submission(&ticket)).is_err());
}

#[test]
fn only_the_playable_cards_count_in_a_single_turn_puzzle() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    let mut input = position(json!([["3"], ["K"]]));
    let pos = &mut input["position"];
    pos["noCpuTurn"] = json!(true);
    pos["field"] = json!({"seat":1,"cards":["2"],"jokers":[],"value":"2","stair":false});
    pos["deck"] = json!(vec!["4"; 15]);
    assert!(read(&db, &uid, "learn.verify", &input).is_err());
    input["position"]["deck"].as_array_mut().unwrap().pop();
    let ticket = read(&db, &uid, "learn.verify", &input).unwrap();
    assert_eq!(poll(&db, &uid, &ticket)["proof"]["winner"], 0);
    let puzzle = write(&mut db, &uid, "learn.publish", &submission(&ticket)).unwrap();
    let pid = puzzle["id"].as_str().unwrap();
    assert!(db.learning.puzzles.items[pid].position.hands[1].is_empty());
    let start = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    assert_eq!(start["hands"], json!([["3"], []]));

    // Restored puzzles and attempts can still contain a legacy CPU hand.
    let mut saved = serde_json::to_value(&db).unwrap();
    let store = &mut saved["learning"]["puzzles"];
    store["items"][pid]["position"]["hands"][1] = json!(["K"]);
    let game = &mut store["attempts"][&uid]["game"];
    game["hands"][1] = json!(["K"]);
    game["opening"]["hands"][1] = json!(["K"]);
    game["opening"]
        .as_object_mut()
        .unwrap()
        .remove("single_turn");
    let mut db = serde_json::from_value(saved).unwrap();
    assert_eq!(read(&db, &uid, "learn.puzzle", &puzzle).unwrap(), start);
    let shown = write(&mut db, &uid, "learn.reveal", &start).unwrap();
    assert_eq!(shown["position"]["hands"], start["hands"]);
    assert_eq!(shown["hands"], start["hands"]);
}

#[test]
fn handoff_loss_survives_reload_and_retry_without_a_cpu_move() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, author) = setup();
    let uid = "solver";
    db.users.insert(
        uid.into(),
        User {
            id: uid.into(),
            handle: uid.into(),
            ..Default::default()
        },
    );
    let mut input = position(json!([["5", "7", "3"], []]));
    assert!(read(&db, &author, "learn.verify", &input).is_err());
    input["position"]["noCpuTurn"] = json!(true);
    let ticket = read(&db, &author, "learn.verify", &input).unwrap();
    assert_eq!(poll(&db, &author, &ticket)["proof"]["winner"], 0);
    let puzzle = write(&mut db, &author, "learn.publish", &submission(&ticket)).unwrap();
    let start = write(&mut db, uid, "learn.start", &puzzle).unwrap();
    assert_eq!(start["puzzle"]["noCpuTurn"], true);
    let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    let loss = step(&mut db, uid, &start, json!({"type":"play","cards":["3"]}));
    assert_eq!(loss["finished"], true);
    assert_eq!(loss["won"], false);
    assert_eq!(loss["gaveUp"], false);
    assert_eq!(loss["log"].as_array().unwrap().len(), 1);
    assert!(loss["delta"].as_i64().unwrap() < 0);
    assert!(write(&mut db, uid, "learn.reveal", &loss).is_err());

    let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    assert_eq!(read(&db, uid, "learn.puzzle", &puzzle).unwrap(), loss);
    let restart = json!({"id":puzzle["id"],"restart":true});
    let retry = write(&mut db, uid, "learn.start", &restart).unwrap();
    let cut = step(
        &mut db,
        uid,
        &retry,
        json!({"type":"play","cards":["5","7"]}),
    );
    assert_eq!(cut["finished"], false);
    // A longer solution can draw from the recycled pile after the cut.
    let draw = step(&mut db, uid, &cut, json!({"type":"draw"}));
    assert_eq!(draw["finished"], false);
    let win = step(
        &mut db,
        uid,
        &draw,
        json!({"type":"play","cards":["5","3"]}),
    );
    assert_eq!(win["won"], true);
    assert_eq!(win["delta"], 0);
    assert_eq!(win["puzzle"]["attempts"], 1);
    assert_eq!(win["puzzle"]["solves"], 1);
    assert_eq!(win["position"]["noCpuTurn"], true);
}

#[test]
fn only_proven_positions_can_be_published_and_field_is_canonical() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    let initial = db.learning.puzzles.items.len();
    // Neither player can go out. Passing repeats the position.
    let draw = position(json!([["4"], ["6"]]));
    let ticket = read(&db, &uid, "learn.verify", &draw).unwrap();
    assert_eq!(poll(&db, &uid, &ticket)["proof"]["winner"], Value::Null);
    assert!(write(&mut db, &uid, "learn.publish", &submission(&ticket)).is_err());
    assert_eq!(db.learning.puzzles.items.len(), initial);

    let mut exact = position(json!([["Q", "K"], ["K"]]));
    let pos = &mut exact["position"];
    pos["field"] = json!({"seat":1,"cards":["9","J"],"jokers":[],"value":"99","stair":true});
    pos["deck"] = json!(["2", "3", "4", "5", "6", "7", "8", "9", "T", "J", "Q", "K"]);
    assert!(read(&db, &uid, "learn.verify", &exact).is_err());
    exact["position"]["deck"].as_array_mut().unwrap().pop();
    let ticket = read(&db, &uid, "learn.verify", &exact).unwrap();
    assert_eq!(poll(&db, &uid, &ticket)["proof"]["winner"], 0);
    let puzzle = write(&mut db, &uid, "learn.publish", &submission(&ticket)).unwrap();
    assert_eq!(db.learning.puzzles.items.len(), initial + 1);
    let run = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    assert_eq!(run["field"]["value"], "911");
    assert_eq!(run["field"]["stair"], false);
    assert!(run.get("solution").is_none());
    let win = step(
        &mut db,
        &uid,
        &run,
        json!({"type":"play","cards":["Q","K"]}),
    );
    assert_eq!(win["won"], true);
    assert_eq!(win["delta"], 0); // No points from one's own puzzle.
    assert_eq!(win["position"]["field"], run["field"]);
}

#[test]
fn a_slow_reply_does_not_commit_a_failed_move_or_score_a_loss() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    // An immediate out is provable, but a pass creates a huge unsolved
    // position. The worker must fail atomically, even at the 16-card limit.
    let large = position(json!([
        ["J"],
        [
            "2", "2", "2", "4", "4", "4", "6", "6", "6", "8", "8", "T", "T", "Q", "Q"
        ]
    ]));
    let ticket = read(&db, &uid, "learn.verify", &large).unwrap();
    assert_eq!(poll(&db, &uid, &ticket)["proof"]["winner"], 0);
    let puzzle = write(&mut db, &uid, "learn.publish", &submission(&ticket)).unwrap();
    let run = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    let pass = json!({"nonce":run["nonce"],"action":{"type":"pass"}});
    let job = read(&db, &uid, "learn.move", &pass).unwrap();
    let failure = (0..1000)
        .find_map(|_| {
            sleep(Duration::from_millis(5));
            read(&db, &uid, "learn.poll", &job).err()
        })
        .expect("large continuation exceeded the test budget");
    assert!(failure.contains("必勝を証明できません"), "{failure}");
    assert!(write(&mut db, &uid, "learn.apply", &job).is_err());
    assert_eq!(read(&db, &uid, "learn.puzzle", &puzzle).unwrap(), run);
    let win = step(&mut db, &uid, &run, json!({"type":"play","cards":["J"]}));
    assert_eq!(win["won"], true);
    assert_eq!(win["puzzle"]["attempts"], 1);
}

#[test]
fn verification_in_another_tab_preserves_ready_moves_but_a_restart_invalidates_them() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    let start = json!({"id":"single","restart":true});
    let move_ticket = |db: &Db, run: &Value| {
        let action = json!({"nonce":run["nonce"],"action":{"type":"play","cards":["J"]}});
        let ticket = read(db, &uid, "learn.move", &action).unwrap();
        poll(db, &uid, &ticket);
        ticket
    };
    let run = write(&mut db, &uid, "learn.start", &start).unwrap();
    let stale = move_ticket(&db, &run);
    let retry = write(&mut db, &uid, "learn.start", &start).unwrap();
    assert!(write(&mut db, &uid, "learn.apply", &stale).is_err());
    assert_eq!(read(&db, &uid, "learn.puzzle", &start).unwrap(), retry);
    let ready = move_ticket(&db, &retry);
    assert!(read(&db, "someone", "learn.poll", &ready).is_err());
    assert!(read(&db, "someone", "learn.puzzle", &start).is_err());
    let prompt = position(json!([["2", "3", "5"], ["6"]]));
    let proof = read(&db, &uid, "learn.verify", &prompt).unwrap();
    let answer = poll(&db, &uid, &proof);
    assert_eq!(answer["proof"]["line"].as_array().unwrap().len(), 1);
    let win = write(&mut db, &uid, "learn.apply", &ready).unwrap();
    assert_eq!(win["won"], true);
    assert!(win["delta"].as_i64().unwrap() > 0);
    assert!(write(&mut db, &uid, "learn.apply", &ready).is_err());

    // A longer win is just as valid, even if the shortest solution only
    // lists single-turn finishes.
    let puzzle = write(&mut db, &uid, "learn.publish", &submission(&proof)).unwrap();
    let first = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    // Existing works and in-progress attempts predate the optional rule.
    let mut saved = serde_json::to_value(&db).unwrap();
    let store = &mut saved["learning"]["puzzles"];
    store["items"][puzzle["id"].as_str().unwrap()]["position"]
        .as_object_mut()
        .unwrap()
        .remove("noCpuTurn");
    store["attempts"][&uid]
        .as_object_mut()
        .unwrap()
        .remove("no_cpu_turn");
    let mut db: Db = serde_json::from_value(saved).unwrap();
    assert_eq!(read(&db, &uid, "learn.puzzle", &puzzle).unwrap(), first);
    let next = step(
        &mut db,
        &uid,
        &first,
        json!({"type":"play","cards":["2","3"]}),
    );
    assert_eq!(next["log"][1]["action"]["type"], "pass");
    let result = step(&mut db, &uid, &next, json!({"type":"play","cards":["5"]}));
    assert_eq!(result["won"], true);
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
    // Retrying must neither erase the first result nor grant credit twice.
    let run = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    let retry = write(&mut db, &uid, "learn.reveal", &run).unwrap();
    assert_eq!(retry["delta"], 0);
    let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    let guest = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
    assert_eq!(guest["rating"], 1200 + delta);
    assert_eq!(guest["solved"], 1);
    assert!(guest.get("recent").is_none());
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
    write(&mut db, &uid, "learn.reveal", &run).unwrap();
    db.learning
        .puzzles
        .students
        .get_mut(&uid)
        .unwrap()
        .guest_day = Some(crate::day(now()) - 1);
    assert!(read(&db, &uid, "learn.puzzle", &yesterday).is_err());
    let fresh = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
    assert_eq!(fresh["rating"], 1200);
    let mut immediately = db.clone();
    immediately.users.get_mut(&uid).unwrap().handle = "member".into();
    crate::learning::transfer(&mut immediately, &uid);
    assert!(read(&immediately, &uid, "learn.puzzle", &yesterday).is_err());
    assert_eq!(crate::learning::ranking(&immediately), json!([]));

    let today = write(&mut db, &uid, "learn.start", &json!({"id":"single"})).unwrap();
    let new = write(&mut db, &uid, "learn.reveal", &today).unwrap();
    db.users.get_mut(&uid).unwrap().handle = "member".into();
    crate::learning::transfer(&mut db, &uid);
    assert!(read(&db, &uid, "learn.puzzle", &yesterday).is_err());
    let catalog = read(&db, &uid, "learn.catalog", &json!({})).unwrap();
    assert_eq!(catalog["rating"], 1200 + new["delta"].as_i64().unwrap());
    assert_eq!(db.learning.puzzles.items["cut"].attempts, 0);
    assert_eq!(db.learning.puzzles.items["single"].attempts, 1);
}

#[test]
fn restart_after_a_loss_without_rating_again() {
    let _lock = LOCK.lock().unwrap();
    let (mut db, uid) = setup();
    let start = write(&mut db, &uid, "learn.start", &json!({"id":"cut"})).unwrap();
    let loss = step(&mut db, &uid, &start, json!({"type":"play","cards":["3"]}));
    assert_eq!(loss["finished"], true);
    assert_eq!(loss["won"], false);
    let retry = write(
        &mut db,
        &uid,
        "learn.start",
        &json!({"id":"cut","restart":true}),
    )
    .unwrap();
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
fn old_progress_preserves_the_current_attempt_and_rating_without_archived_answers() {
    let (mut db, uid) = setup();
    let puzzle = json!({"id":"single"});
    let start = write(&mut db, &uid, "learn.start", &puzzle).unwrap();
    let result = write(&mut db, &uid, "learn.reveal", &start).unwrap();
    let mut old = serde_json::to_value(&db.learning.puzzles).unwrap();
    old["attempts"][&uid]["study"] = json!([{"index":0,"marked":true,"ms":1200}]);
    old["students"][&uid]["history"] = json!([{"record":result["nonce"]}]);
    db.learning.puzzles = serde_json::from_value(old).unwrap();
    assert!(result.get("study").is_none());
    assert_eq!(
        write(&mut db, &uid, "learn.start", &puzzle).unwrap(),
        result
    );
    let saved = serde_json::to_value(&db.learning.puzzles).unwrap();
    assert!(saved["attempts"][&uid].get("study").is_none());
    assert!(saved["students"][&uid].get("history").is_none());
    assert_eq!(
        saved["students"][&uid]["rating"],
        1200 + result["delta"].as_i64().unwrap()
    );
}

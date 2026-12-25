use super::*;
use crate::User;
use turns::tick_at;

/// The score sheet rebuilt from the authoritative table.
fn game(db: &Db, id: &str) -> Arc<Game> {
    let room = &db.play.rooms[id];
    Arc::new(
        room.event_game
            .as_ref()
            .unwrap()
            .record(room.config.settings.clone())
            .unwrap(),
    )
}

fn setup() -> (Db, String) {
    let mut db = Db::default();
    for uid in ["alice", "bob", "eve", "guest"] {
        let user = User {
            id: uid.into(),
            name: uid.into(),
            handle: if uid == "guest" { "" } else { uid }.into(),
            ..User::default()
        };
        db.users.insert(uid.into(), user);
    }
    let room = write(&mut db, "alice", "play.create", &json!({})).unwrap();
    (db, room["id"].as_str().unwrap().to_owned())
}

fn casual_room() -> (Db, String) {
    let (mut db, id) = setup();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"ranked":false}}),
    )
    .unwrap();
    (db, id)
}

fn start(db: &mut Db, id: &str, ranked: bool) {
    let config = json!({"first":0,"ranked":ranked});
    write(
        db,
        "alice",
        "play.config",
        &json!({"id":id,"config":config}),
    )
    .unwrap();
    write(db, "bob", "play.join", &json!({"id":id})).unwrap();
    write(db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    write(db, "alice", "play.start", &json!({"id":id})).unwrap();
}

fn play(db: &mut Db, id: &str, uid: &str, index: usize, action: Value) -> Reply {
    // Resolve named test cards against the current deal before sending the form.
    let action = if action["type"] == "play" {
        let room = &db.play.rooms[id];
        json!(
            room.event_game
                .as_ref()
                .unwrap()
                .action_input(room.seat(uid).unwrap(), parse(&action)?)?
        )
    } else {
        action
    };
    write(
        db,
        uid,
        "play.action",
        &json!({"id":id,"action":action,"index":index}),
    )
}

#[test]
fn editor_settings_open_a_private_room_or_a_complete_bot_game_in_one_step() {
    let (mut db, _) = setup();
    let settings = json!({"handSize": 5, "base": 8});
    let opened = write(
        &mut db,
        "alice",
        "play.create",
        &json!({"settings":settings}),
    )
    .unwrap();
    let id = opened["id"].as_str().unwrap();
    let room = &db.play.rooms[id];
    assert!(room.config.access == Access::Private && room.config.title.is_empty());
    assert!(!room.config.ranked);
    assert_eq!(room.config.settings.base, 8);
    assert!(read(&db, "eve", "play.room", &opened).is_err());
    let rows = read(&db, "alice", "play.lobby", &json!({})).unwrap();
    assert!(
        rows["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == id && r["isHost"] == true)
    );

    let count = db.play.rooms.len();
    for seats in [0, 1, 17] {
        let bad = json!({"settings":settings,"seats":seats,"level":2});
        assert!(write(&mut db, "alice", "play.solo", &bad).is_err());
    }
    assert!(
        write(
            &mut db,
            "alice",
            "play.create",
            &json!({"settings":{"handSize":0}})
        )
        .is_err()
    );
    assert_eq!(db.play.rooms.len(), count);
    let solo = write(
        &mut db,
        "alice",
        "play.solo",
        &json!({"settings":settings,"seats":4,"level":2}),
    )
    .unwrap();
    let solo = solo["id"].as_str().unwrap();
    let room = &db.play.rooms[solo];
    assert!(room.config.access == Access::Public && !room.config.ranked && !room.practice);
    assert_eq!(room.players.len(), 4);
    assert!(room.players[1..].iter().all(|p| p.level == 2));
    assert!(game(&db, solo).hands.iter().all(|hand| hand.len() == 5));
}

#[test]
fn solo_rates_only_registered_players_using_official_settings_and_bots() {
    let (mut db, _) = setup();
    for (uid, data, ranked) in [
        ("alice", json!({"level":1}), true),
        ("guest", json!({"policy":{"official":"easy"}}), false),
        (
            "alice",
            json!({
                "policy": {"official": "easy"},
                "seats": 3,
                "settings": Settings::preset("classic")
            }),
            true,
        ),
        (
            "alice",
            json!({"level":2, "settings":{"handSize":5}}),
            false,
        ),
    ] {
        let created = write(&mut db, uid, "play.solo", &data).unwrap();
        let room = read(&db, uid, "play.room", &created).unwrap();
        assert_eq!(room["config"]["ranked"], ranked);
        assert_eq!(room["config"]["access"], "public");
        assert_eq!(room["config"]["clock"]["mode"], "perTurn");
        assert_eq!(room["config"]["clock"]["seconds"], 60);
        let timer = &db.play.rooms[created["id"].as_str().unwrap()].timer;
        assert_eq!(timer.deadline, Some(timer.since + 60_000));
        assert_eq!(room["config"]["first"], 0);
        write(&mut db, uid, "play.leave", &created).unwrap();
    }
}

#[test]
fn adding_bots_is_atomic_and_respects_current_seats() {
    let (mut db, id) = setup();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"capacity":4}}),
    )
    .unwrap();
    let rev = db.play.rooms[&id].setup_revision;
    let request = |count: usize| json!({"id":id, "level":2, "count":count, "setupRevision":rev});
    for count in [0, 4, 16] {
        assert!(write(&mut db, "alice", "play.bot", &request(count)).is_err());
        assert_eq!(db.play.rooms[&id].players.len(), 1);
        assert_eq!(db.play.rooms[&id].setup_revision, rev);
    }
    write(&mut db, "alice", "play.bot", &request(2)).unwrap();
    assert!(write(&mut db, "alice", "play.bot", &request(1)).is_err());
    let room = &db.play.rooms[&id];
    assert_eq!(room.players.len(), 3);
    assert_ne!(room.players[1].uid, room.players[2].uid);
}

#[test]
fn changing_bot_strength_starts_a_new_series_and_checks_the_seat() {
    let (mut db, id) = setup();
    let room = json!({"id": id});
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":1})).unwrap();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"first":1}}),
    )
    .unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let next = write(&mut db, "alice", "play.rematch", &room).unwrap();
    let key = next["id"].as_str().unwrap();
    let revision = db.play.rooms[key].setup_revision;
    let update = json!({"id": key,"level":4,"seat":1,"setupRevision":revision});
    assert!(
        write(
            &mut db,
            "alice",
            "play.bot",
            &json!({"id":key,"level":4,"seat":1})
        )
        .is_err()
    );
    write(&mut db, "alice", "play.bot", &update).unwrap();
    assert!(write(&mut db, "alice", "play.bot", &update).is_err());
    let next = &db.play.rooms[key];
    assert_eq!(next.players.len(), 2);
    assert_eq!(next.players[1].level, 4);
    assert_eq!(next.players[1].wins, 0);
    assert_eq!(next.config.first, Some(1));
    assert!(next.previous.is_empty());
    assert_eq!(next.round, 1);
    let table = db.play.rooms.get_mut(key).unwrap();
    table.config.ranked = true;
    assert!(table.change_bot(1, 5).is_err());
}

#[test]
fn waiting_room_departure_cannot_forfeit_a_just_started_rated_game() {
    let (mut db, id) = setup();
    let waiting = json!({"id": id, "expectedPhase": "waiting"});
    let resign = json!({"id": id, "expectedPhase": "playing"});
    assert!(write(&mut db, "alice", "play.leave", &resign).is_err());
    start(&mut db, &id, true);
    let before = &db.play.rooms[&id];
    let deadline = before.timer.deadline;
    assert!(before.config.ranked);
    for request in [&waiting, &json!({"id":id,"expectedPhase":null})] {
        assert!(write(&mut db, "bob", "play.leave", request).is_err());
    }
    let current = &db.play.rooms[&id];
    assert_eq!(current.phase(), "playing");
    assert_eq!(current.timer.deadline, deadline);
    let game = game(&db, &id);
    assert!(game.log.is_empty() && game.left.is_empty() && game.rank.is_empty());
    write(&mut db, "bob", "play.leave", &resign).unwrap();
    assert!(db.play.rooms[&id].done());
    let (mut db, id) = setup();
    write(
        &mut db,
        "alice",
        "play.leave",
        &json!({"id":id,"expectedPhase":"waiting"}),
    )
    .unwrap();
    assert!(!db.play.rooms.contains_key(&id));
}

#[test]
fn only_ready_members_can_start_and_host_changes_require_consent() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    assert!(write(&mut db, "alice", "play.start", &room).is_err());
    write(&mut db, "bob", "play.join", &room).unwrap();
    write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    assert!(write(&mut db, "bob", "play.start", &room).is_err());
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"first":1}}),
    )
    .unwrap();
    assert!(write(&mut db, "alice", "play.start", &room).is_err());
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let state = read(&db, "bob", "play.room", &room).unwrap();
    assert_eq!(state["host"], "bob");
    assert_eq!(state["config"]["first"], 0);
    write(&mut db, "bob", "play.leave", &room).unwrap();
    assert!(read(&db, "eve", "play.room", &room).is_err());
}

#[test]
fn private_link_required_but_a_member_can_reconnect_without_it() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"access":"private","spectatorHands":true}}),
    )
    .unwrap();
    assert!(!public(&db, &id));
    let key = read(&db, "alice", "play.room", &room).unwrap()["key"].clone();
    assert_ne!(key, Value::Null);
    let token = json!({"id":id,"key":key});
    let lobby = read(&db, "guest", "play.lobby", &json!({})).unwrap();
    assert_eq!(lobby["rooms"], json!([]));
    assert!(read(&db, "guest", "play.room", &room).is_err());
    assert!(write(&mut db, "guest", "play.join", &room).is_err());
    write(&mut db, "guest", "play.join", &token).unwrap();
    assert_eq!(read(&db, "guest", "play.room", &room).unwrap()["me"], 1);
    write(
        &mut db,
        "guest",
        "play.chat",
        &json!({"id":id,"body":"こんにちは"}),
    )
    .unwrap();
    let visitor = read(&db, "eve", "play.room", &token).unwrap();
    assert!(visitor.get("chat").is_none());
    assert!(visitor.get("key").is_none());
    assert_eq!(
        read(&db, "alice", "play.room", &room).unwrap()["chat"][0]["body"],
        "こんにちは"
    );
    let ready = json!({"id":id,"ready":true,"setupRevision":visitor["setupRevision"]});
    write(&mut db, "guest", "play.ready", &ready).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    assert!(read(&db, "eve", "play.room", &room).is_err());
    let visitor = read(&db, "eve", "play.room", &token).unwrap();
    assert_ne!(visitor["eventView"]["hands"][0][0]["card"], "?");
    assert!(visitor.get("chat").is_none() && visitor.get("key").is_none());
}

#[test]
fn changing_audience_clears_chat_and_rejects_delayed_edits_and_messages() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    let private_config = json!({"access":"private","title":"友人戦"});
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":id,"name":"公開戦"}),
    )
    .unwrap();
    let template = read(&db, "alice", "play.templates", &json!({})).unwrap()[0]["id"].clone();
    let before = read(&db, "alice", "play.room", &room).unwrap();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({
            "id":id,"setupRevision":before["setupRevision"],"config":private_config
        }),
    )
    .unwrap();
    let key = db.play.rooms[&id].key.clone();
    let revision = db.play.rooms[&id].setup_revision;
    for (op, data) in [
        (
            "play.config",
            json!({"id":id, "config":before["config"], "setupRevision":before["setupRevision"]}),
        ),
        (
            "play.applyTemplate",
            json!({"id":id,"template":template,"setupRevision":before["setupRevision"]}),
        ),
    ] {
        assert!(write(&mut db, "alice", op, &data).is_err());
    }
    assert_eq!(db.play.rooms[&id].setup_revision, revision);
    assert_eq!(db.play.rooms[&id].key, key);
    assert!(!public(&db, &id));
    write(&mut db, "bob", "play.join", &json!({"id":id,"key":key})).unwrap();
    write(
        &mut db,
        "bob",
        "play.chat",
        &json!({"id":id,"body":"参加者だけの会話"}),
    )
    .unwrap();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"access":"private","title":"別名"}}),
    )
    .unwrap();
    assert_eq!(db.play.rooms[&id].chat.len(), 1);
    assert_eq!(db.play.rooms[&id].key, key);
    // A failed change cannot clear the existing chat.
    assert!(
        write(
            &mut db,
            "alice",
            "play.config",
            &json!({"id":id,"config":{"capacity":1}})
        )
        .is_err()
    );
    assert_eq!(db.play.rooms[&id].chat.len(), 1);
    let old = db.play.rooms[&id].setup_revision;
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{},"setupRevision":old}),
    )
    .unwrap();
    assert_ne!(db.play.rooms[&id].key, key);
    assert!(
        write(
            &mut db,
            "bob",
            "play.chat",
            &json!({"id":id,"body":"変更前","setupRevision":old})
        )
        .is_err()
    );
    write(&mut db, "eve", "play.join", &room).unwrap();
    assert_eq!(
        read(&db, "eve", "play.room", &room).unwrap()["chat"],
        json!([])
    );
    for uid in ["eve", "bob"] {
        write(&mut db, uid, "play.leave", &room).unwrap();
    }
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":private_config}),
    )
    .unwrap();
    write(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"公開しない"}),
    )
    .unwrap();
    let current = db.play.rooms[&id].setup_revision;
    write(
        &mut db,
        "alice",
        "play.applyTemplate",
        &json!({"id":id,"template":template,"setupRevision":current}),
    )
    .unwrap();
    assert!(public(&db, &id));
    assert!(db.play.rooms[&id].chat.is_empty());
}

#[test]
fn new_official_rooms_default_to_ranked_only_for_registered_hosts() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    assert!(db.play.rooms[&id].config.ranked);
    write(&mut db, "bob", "play.join", &room).unwrap();
    write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    write(&mut db, "bob", "play.leave", &room).unwrap();
    let result = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(result["config"]["ranked"], true);
    assert!(result["result"]["alice"]["delta"].as_i64().unwrap() > 0);

    let guest = write(&mut db, "guest", "play.create", &json!({})).unwrap();
    let state = read(&db, "guest", "play.room", &guest).unwrap();
    assert_eq!(state["config"]["ranked"], false);
    let preset = write(
        &mut db,
        "alice",
        "play.create",
        &json!({"settings":Settings::preset("classic")}),
    )
    .unwrap();
    let state = read(&db, "alice", "play.room", &preset).unwrap();
    assert_eq!(state["config"]["ranked"], true);
}

#[test]
fn guest_ranked_rejected_and_custom_settings_downgrade_to_casual() {
    let (mut db, id) = setup();
    let lobby = read(&db, "guest", "play.lobby", &json!({})).unwrap();
    assert_eq!(lobby["rooms"][0]["restriction"], "rated");
    assert!(db.play.rooms[&id].restriction(&db, "bob").is_none());
    assert!(write(&mut db, "guest", "play.join", &json!({"id":id})).is_err());
    let custom = json!({"ranked":true,"settings":{"handSize":6},"capacity":2});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":custom}),
    )
    .unwrap();
    write(&mut db, "guest", "play.join", &json!({"id":id})).unwrap();
    assert_eq!(db.play.rooms[&id].restriction(&db, "bob"), Some("full"));
    assert!(write(&mut db, "bob", "play.join", &json!({"id":id})).is_err());
    let state = read(&db, "guest", "play.room", &json!({"id":id})).unwrap();
    assert_eq!(state["config"]["ranked"], false);
    assert_eq!(state["official"], false);
    assert_eq!(state["players"].as_array().unwrap().len(), 2);
}

#[test]
fn correspondence_lobby_explains_a_friendship_requirement_before_join() {
    let (mut db, id) = setup();
    let config = json!({"clock":{"mode":"correspondence","seconds":86400,"increment":5}});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":config}),
    )
    .unwrap();
    let request = json!({"id":id});
    assert_eq!(
        read(&db, "eve", "play.room", &request).unwrap()["restriction"],
        "friends"
    );
    assert!(write(&mut db, "eve", "play.join", &request).is_err());
    for (a, b) in [("alice", "bob"), ("bob", "alice")] {
        crate::social::write(&mut db, a, "users.follow", &json!({"id":b,"follow":true})).unwrap();
    }
    assert_eq!(
        read(&db, "bob", "play.room", &request).unwrap()["restriction"],
        Value::Null
    );
    write(&mut db, "bob", "play.join", &request).unwrap();
}

#[test]
fn stale_moves_are_rejected_draw_spends_the_same_clock_and_overlay_is_blind() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    let before = read(&db, "alice", "play.room", &json!({"id":id})).unwrap();
    assert!(play(&mut db, &id, "alice", 0, json!({"type":"draw"})).is_err());
    assert!(play(&mut db, &id, "bob", 0, json!({"id":"pass"})).is_err());
    assert!(play(&mut db, &id, "alice", 0, json!({"id":"$timeout"})).is_err());
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    assert!(play(&mut db, &id, "alice", 0, json!({"id":"pass"})).is_err());
    assert!(play(&mut db, &id, "alice", 1, json!({"id":"draw"})).is_err());
    let after = read(&db, "alice", "play.room", &json!({"id":id})).unwrap();
    assert_eq!(before["timer"], after["timer"]);
    assert_ne!(after["eventView"]["log"][0]["text"], "D(?)");
    let spectator = read(
        &db,
        "alice",
        "play.room",
        &json!({"id":id,"spectator":true}),
    )
    .unwrap();
    assert_eq!(spectator["eventView"]["log"][0]["text"], "D(?)");
    assert!(spectator["view"].is_null());
    assert!(
        spectator["eventView"]["hands"]
            .as_array()
            .unwrap()
            .iter()
            .all(|h| h.as_array().unwrap().iter().all(|c| c["card"] == "?"))
    );
    assert!(spectator.get("score").is_none());
    assert!(spectator.get("key").is_none());
    assert!(read(&db, "alice", "play.review", &json!({"id":id,"index":0})).is_err());
}

#[test]
fn rated_spectators_follow_live_moves_clocks_and_chat_without_private_information() {
    let (mut db, id) = setup();
    start(&mut db, &id, true);
    let room = json!({"id":id});
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    play(&mut db, &id, "alice", 1, json!({"id":"pass"})).unwrap();
    play(&mut db, &id, "bob", 2, json!({"id":"pass"})).unwrap();
    let active = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(active["eventView"]["revision"], 3);
    assert!(active["view"].is_null());
    let before = json!(db.play.rooms[&id]);
    let observer = read(&db, "eve", "play.room", &room).unwrap();
    assert!(observer.get("delay").is_none());
    assert_eq!(observer["timer"], active["timer"]);
    assert_eq!(observer["eventView"]["revision"], 3);
    assert_eq!(observer["eventView"]["log"][0]["text"], "D(?)");
    assert!(observer.get("key").is_none());
    assert!(read(&db, "eve", "play.room", &json!({"id":id,"replayIndex":0})).is_err());
    assert!(
        write(
            &mut db,
            "eve",
            "play.chat",
            &json!({"id":id,"body":"送信不可"})
        )
        .is_err()
    );
    assert_eq!(before, json!(db.play.rooms[&id]));
    write(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"よろしく"}),
    )
    .unwrap();
    let overlay = read(
        &db,
        "alice",
        "play.room",
        &json!({"id":id,"spectator":true}),
    )
    .unwrap();
    assert_eq!(observer["eventView"], overlay["eventView"]);
    assert_eq!(overlay["timer"], active["timer"]);
    assert!(overlay.get("key").is_none());
    assert_eq!(overlay["chat"][0]["body"], "よろしく");
    let player = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(active["eventView"], player["eventView"]);
    assert_eq!(player["chat"][0]["body"], "よろしく");
    play(&mut db, &id, "alice", 3, json!({"id":"pass"})).unwrap();
    let updated = read(&db, "eve", "play.room", &room).unwrap();
    assert_eq!(updated["eventView"]["revision"], 4);
    assert_eq!(updated["chat"], player["chat"]);
    let restored: Db = serde_json::from_value(json!(db)).unwrap();
    assert_eq!(
        read(&restored, "eve", "play.room", &room).unwrap()["eventView"],
        updated["eventView"]
    );
    write(&mut db, "bob", "play.leave", &room).unwrap();
    let result = read(&db, "eve", "play.room", &room).unwrap();
    assert!(result.get("delay").is_none());
    assert_eq!(result["eventView"]["revision"], 5);
    assert_eq!(result["view"]["log"].as_array().unwrap().len(), 5);
    assert_ne!(result["view"]["log"][0]["text"], "D(?)");
}

#[test]
fn ranked_viewers_see_live_turns_and_rematch_preserves_immutable_replay() {
    let (mut db, id) = setup();
    start(&mut db, &id, true);
    let room = json!({"id":id});
    for (i, uid) in ["alice", "bob", "alice"].iter().enumerate() {
        play(&mut db, &id, uid, i, json!({"id":"pass"})).unwrap();
    }
    let watcher = read(&db, "eve", "play.room", &room).unwrap();
    assert!(watcher["view"].is_null());
    assert_eq!(watcher["eventView"]["revision"], 3);
    assert_eq!(watcher["eventView"]["hands"][0][0]["card"], "?");
    assert!(watcher["timer"]["deadline"].is_number());
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let result = read(&db, "eve", "play.room", &room).unwrap();
    assert_eq!(result["view"]["rank"], json!([1, 0]));
    assert!(result["result"]["alice"]["delta"].as_i64().unwrap() < 0);
    assert!(result["result"]["alice"].get("hnp").is_none());
    let review = read(
        &db,
        "eve",
        "play.review",
        &json!({"id":id,"index":1,"history":true}),
    )
    .unwrap();
    assert_eq!(review["history"].as_array().unwrap().len(), 5);
    assert_ne!(review["view"]["hands"][0][0], "?");
    let rematch = write(&mut db, "bob", "play.rematch", &room).unwrap();
    assert_ne!(rematch, room);
    assert_eq!(
        rematch,
        write(&mut db, "alice", "play.rematch", &room).unwrap()
    );
    let second = read(&db, "bob", "play.room", &rematch).unwrap();
    assert_eq!(second["round"], 2);
    assert_eq!(second["players"][1]["wins"], 1);
    let next = rematch["id"].as_str().unwrap();
    assert_eq!(db.play.rooms[next].previous, [1, 0]);
    write(
        &mut db,
        "bob",
        "play.seat",
        &json!({"id":next,"from":1,"to":0}),
    )
    .unwrap();
    let swapped = &db.play.rooms[next];
    assert!(swapped.previous.is_empty());
    assert!(swapped.previous_id.is_none());
    assert_eq!(swapped.round, 1);
    assert!(swapped.players.iter().all(|player| player.wins == 0));
    write(
        &mut db,
        "alice",
        "play.ready",
        &json!({"id":next,"ready":true}),
    )
    .unwrap();
    write(&mut db, "bob", "play.start", &rematch).unwrap();
    assert_eq!(db.play.rooms[next].phase(), "playing");
    assert_eq!(
        result["score"],
        read(&db, "alice", "play.room", &room).unwrap()["score"]
    );
}

#[test]
fn rematch_does_not_reidentify_an_old_guest_or_reseat_a_deleted_player() {
    let (mut db, id) = setup();
    db.users.get_mut("alice").unwrap().handle.clear();
    start(&mut db, &id, false);
    let room = json!({"id": id});
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let user = db.users.get_mut("alice").unwrap();
    user.handle = "newaccount".into();
    user.created = now() + 86_400_000;
    user.icon_id = Some("private".into());
    let guest = &read(&db, "bob", "play.room", &room).unwrap()["players"][0];
    assert_eq!(guest["guest"], true);
    assert!(guest.get("iconUrl").is_none());
    assert!(write(&mut db, "bob", "play.rematch", &room).is_err());
    assert_eq!(db.play.rooms.len(), 1);
    db.users.get_mut("alice").unwrap().deleted = true;
    assert!(write(&mut db, "bob", "play.rematch", &room).is_err());
    assert_eq!(db.play.rooms.len(), 1);
}

#[test]
fn rematch_link_respects_the_successors_current_audience() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    let room = json!({"id": id});
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let next = write(&mut db, "bob", "play.rematch", &room).unwrap();
    let link = |db: &Db, uid: &str| read(db, uid, "play.room", &room).unwrap()["rematch"].clone();
    assert_eq!(link(&db, "eve"), next["id"]);
    assert_eq!(
        read(&db, "eve", "play.room", &next).unwrap()["previousId"],
        id
    );
    write(
        &mut db,
        "bob",
        "play.config",
        &json!({"id":next["id"],"config":{"access":"private"}}),
    )
    .unwrap();
    assert!(link(&db, "eve").is_null());
    assert_eq!(link(&db, "alice"), next["id"]);
    let hosted = read(&db, "bob", "play.room", &next).unwrap();
    assert_eq!(hosted["previousId"], id);
    let stream = json!({"id":next["id"],"key":hosted["key"],"spectator":true});
    assert!(
        read(&db, "eve", "play.room", &stream)
            .unwrap()
            .get("previousId")
            .is_none()
    );
    assert!(
        read(&db, "bob", "play.room", &stream)
            .unwrap()
            .get("previousId")
            .is_none()
    );
    write(
        &mut db,
        "bob",
        "play.remove",
        &json!({"id":next["id"],"seat":0}),
    )
    .unwrap();
    assert!(link(&db, "alice").is_null());
    assert!(
        read(&db, "bob", "play.room", &next)
            .unwrap()
            .get("previousId")
            .is_none()
    );
    assert!(write(&mut db, "alice", "play.rematch", &room).is_err());
    assert_eq!(link(&db, "bob"), next["id"]);
    write(&mut db, "bob", "play.leave", &next).unwrap();
    assert!(link(&db, "bob").is_null());
}

#[test]
fn practice_limits_players_by_the_number_of_hands() {
    let (mut db, _) = setup();
    let rooms = db.play.rooms.len();
    let request = |count| {
        json!({
            "level":2,"seat":0,"position":{
                "settings":{},"hands":vec![["3"]; count],"deck":[],
                "turn":0,"revolution":false
            }
        })
    };
    for count in [0, 1, 17] {
        assert!(write(&mut db, "alice", "play.practice", &request(count)).is_err());
    }
    assert_eq!(db.play.rooms.len(), rooms);
    let room = write(&mut db, "alice", "play.practice", &request(16)).unwrap();
    assert_eq!(
        db.play.rooms[room["id"].as_str().unwrap()].players.len(),
        16
    );
}

#[test]
fn practice_position_plays_through_the_server_with_declared_factors() {
    let (mut db, _) = setup();
    let data = json!({
        "level":2,"seat":1,"position":{
            "settings":{},"hands":[["Th","8s"],["6s","2h","3c"]],"deck":[],
            "turn":1,"revolution":false,"field":null
        }
    });
    let room = write(&mut db, "alice", "play.practice", &data).unwrap();
    let state = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(state["config"]["access"], "private");
    assert_eq!(state["config"]["clock"]["mode"], "none");
    assert!(state["timer"]["deadline"].is_null());
    let action =
        json!({"type":"play","cards":["6s"],"factors":[{"cards":["2h"]},{"cards":["3c"]}]});
    play(&mut db, room["id"].as_str().unwrap(), "alice", 0, action).unwrap();
    let result = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(result["view"]["rank"], json!([1, 0]));
    assert!(result["score"].as_str().unwrap().contains("6=2*3#"));
    assert_eq!(result["result"], json!({}));
}

#[test]
fn untimed_rated_bot_game_forfeits_once_even_after_chat_draw_and_restart() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    let config = json!({"ranked":true,"first":0,"clock":{"mode":"none","seconds":0,"increment":0}});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":config}),
    )
    .unwrap();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":1})).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    let end = db.play.rooms[&id].timer.since + 86_400_000;
    assert_eq!(
        read(&db, "alice", "play.room", &room).unwrap()["timer"]["deadline"],
        end
    );
    let solo = json!({"level":1});
    assert!(write(&mut db, "alice", "play.solo", &solo).is_err());
    write_at(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"hello"}),
        end - 2,
    )
    .unwrap();
    write_at(
        &mut db,
        "alice",
        "play.action",
        &json!({"id":id,"index":0,"action":{"id":"draw"}}),
        end - 1,
    )
    .unwrap();
    let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    db.online.insert("alice".into());
    assert!(!tick_at(&mut db, end - 1));
    assert!(
        write_at(
            &mut db,
            "alice",
            "play.action",
            &json!({"id":id,"index":1,"action":{"id":"pass"}}),
            end
        )
        .is_err()
    );
    assert!(tick_at(&mut db, end));
    assert!(!tick_at(&mut db, end + 1));
    assert_eq!(game(&db, &id).left, [0]);
    assert_eq!(
        read(&db, "alice", "play.lobby", &json!({})).unwrap()["rooms"],
        json!([])
    );
    let history = crate::stats::read(&db, "alice", "stats.history", &json!({})).unwrap();
    assert_eq!(history.as_array().unwrap().len(), 1);
    assert_eq!(history[0]["ranked"], true);
    assert_eq!(history[0]["left"], true);
    assert_eq!(history[0]["rank"], 2);
    assert!(history[0]["delta"].as_i64().unwrap() < 0);
    write(&mut db, "alice", "play.solo", &solo).unwrap();
}

#[test]
fn rated_bot_games_block_another_deal_only_while_the_human_can_play() {
    let (mut db, id) = setup();
    let solo = json!({"level":1,"seats":3});
    let first = write(&mut db, "alice", "play.solo", &solo).unwrap();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":1})).unwrap();
    let room = json!({"id":id});
    assert!(write(&mut db, "alice", "play.start", &room).is_err());
    assert!(!db.play.rooms[&id].started());
    write(&mut db, "bob", "play.solo", &solo).unwrap();
    write(
        &mut db,
        "alice",
        "play.solo",
        &json!({"level":1,"settings":{"handSize":5}}),
    )
    .unwrap();
    write(&mut db, "alice", "play.leave", &first).unwrap();
    assert!(!db.play.rooms[first["id"].as_str().unwrap()].done());
    write(&mut db, "alice", "play.start", &room).unwrap();
}

#[test]
fn rated_bot_game_times_out_once_then_forfeits_instead_of_pausing() {
    let (mut db, _) = setup();
    let room = write(&mut db, "alice", "play.solo", &json!({"level":1})).unwrap();
    let id = room["id"].as_str().unwrap();
    let at = db.play.rooms[id].timer.since;
    // Force the bot's own deadline too. Its timeout never resigns for the human.
    for n in 1..=3 {
        assert!(tick_at(&mut db, at + n * 60_000));
        assert_eq!(db.play.rooms[id].done(), n == 3);
    }
    assert_eq!(game(&db, id).left, [0]);
    assert_eq!(game(&db, id).log[0].action, Action::Timeout);
}

#[test]
fn previously_paused_rated_bot_game_resumes_and_a_completed_turn_clears_misses() {
    let (mut db, _) = setup();
    let room = write(&mut db, "alice", "play.solo", &json!({"level":1})).unwrap();
    let id = room["id"].as_str().unwrap();
    let at = db.play.rooms[id].timer.since;
    assert!(tick_at(&mut db, at + 60_000));
    // Recreate the old pause immediately after a second missed human turn.
    let old = db.play.rooms.get_mut(id).unwrap();
    old.timer.misses[0] = 2;
    old.paused = true;
    let mut db: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    let restart = at + 600_000;
    assert!(tick_at(&mut db, restart));
    assert!(!db.play.rooms[id].paused);
    assert_eq!(db.play.rooms[id].timer.deadline, Some(restart + 60_000));
    assert!(tick_at(&mut db, restart + 60_000));
    write_at(
        &mut db,
        "alice",
        "play.action",
        &json!({"id":id,"index":2,"action":{"id":"pass"}}),
        restart + 61_000,
    )
    .unwrap();
    assert_eq!(db.play.rooms[id].timer.misses[0], 0);
    for n in 1..=2 {
        assert!(tick_at(&mut db, restart + 61_000 + n * 60_000));
    }
    assert_eq!(db.play.rooms[id].timer.misses[0], 1);
    assert!(!db.play.rooms[id].done());
}

#[test]
fn open_lobby_tabs_do_not_prevent_a_pause_or_forfeit_a_human_match() {
    let (mut db, id) = setup();
    start(&mut db, &id, true);
    db.online.insert("alice".into());
    db.online.insert("bob".into());
    let at = db.play.rooms[&id].timer.since;
    for n in 1..=4 {
        assert!(tick_at(&mut db, at + n * 60_000));
    }
    assert!(db.play.rooms[&id].paused);
    assert!(!db.play.rooms[&id].done());
    assert!(game(&db, &id).left.is_empty());
}

#[test]
fn idle_untimed_table_is_listed_only_for_players_until_resumed() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    let config = json!({"first":0,"clock":{"mode":"none","seconds":0,"increment":0}});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":config}),
    )
    .unwrap();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":1})).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    db.online.insert("alice".into());
    let at = db.play.rooms[&id].timer.since;
    let list = |db: &Db, uid| read(db, uid, "play.lobby", &json!({})).unwrap()["rooms"].clone();
    assert!(!tick_at(&mut db, at + 899_999));
    assert_eq!(list(&db, "bob")[0]["id"], id);
    assert!(tick_at(&mut db, at + 900_000));
    assert_eq!(list(&db, "bob"), json!([]));
    assert_eq!(list(&db, "alice")[0]["paused"], true);
    assert!(!tick_at(&mut db, at + 86_400_000));
    write_at(&mut db, "alice", "play.resume", &room, at + 86_400_000).unwrap();
    assert!(!tick_at(&mut db, at + 86_400_001));
    assert_eq!(list(&db, "bob")[0]["paused"], false);
    assert!(game(&db, &id).log.is_empty());
}

#[test]
fn a_restart_keeps_deadlines_and_two_missed_turns_pause_disconnected_tables() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    let at = db.play.rooms[&id].timer.since;
    let encoded = serde_json::to_vec(&db).unwrap();
    let mut db: Db = serde_json::from_slice(&encoded).unwrap();
    for n in 1..=4 {
        assert!(tick_at(&mut db, at + 60_000 * n));
    }
    assert!(!tick_at(&mut db, at + 600_000));
    let room = &db.play.rooms[&id];
    assert!(room.paused);
    assert_eq!(room.timer.misses, [2, 2]);
    assert!(
        game(&db, &id)
            .log
            .iter()
            .all(|m| m.action == Action::Timeout)
    );
    write(&mut db, "alice", "play.resume", &json!({"id":id})).unwrap();
    assert!(!db.play.rooms[&id].paused);
}

#[test]
fn template_is_personal_and_waiting_hosts_can_reconnect_during_grace_period() {
    let (mut db, id) = casual_room();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":3})).unwrap();
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":id,"name":"友人戦"}),
    )
    .unwrap();
    assert_eq!(
        read(&db, "bob", "play.templates", &json!({})).unwrap(),
        json!([])
    );
    let template = read(&db, "alice", "play.templates", &json!({})).unwrap()[0]["id"].clone();
    assert!(!tick_at(&mut db, 0));
    db.online.insert("alice".into());
    assert!(!tick_at(&mut db, 880_000));
    db.online.clear();
    assert!(!tick_at(&mut db, 1_100_000));
    assert!(tick_at(&mut db, 2_000_000));
    assert!(!db.play.rooms.contains_key(&id));
    let room = write(
        &mut db,
        "alice",
        "play.create",
        &json!({"template":template}),
    )
    .unwrap();
    let state = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(state["players"][1]["level"], 3);
    assert_eq!(state["config"]["ranked"], false);
}

#[test]
fn bot_dispatch_uses_real_clock_gate_and_survives_state_persistence() {
    let (mut db, id) = setup();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":2})).unwrap();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"first":1}}),
    )
    .unwrap();
    write(&mut db, "alice", "play.start", &json!({"id":id})).unwrap();
    let t = db.play.rooms[&id].timer.since;
    assert!(!tick_at(&mut db, t)); // queue the decision but do not play yet
    let mut restored: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    assert!(!tick_at(&mut restored, t));
    assert!(!tick_at(&mut restored, t + 10));
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !tick_at(&mut restored, t + 10_000) {
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let room = read(&restored, "alice", "play.room", &json!({"id":id})).unwrap();
    assert_eq!(room["eventView"]["log"][0]["seat"], 1);
    assert_ne!(game(&restored, &id).log[0].action, Action::Timeout);
}

fn tournament(db: &mut Db, players: &[String], reveal: bool) -> String {
    Tournament::legacy("standard", reveal).open(
        db,
        &players[0],
        players,
        &HashMap::new(),
        "対戦会 第1回戦",
        ("test", 1),
    )
}

#[test]
fn event_forfeit_only_cancels_unstarted_tournament_rooms() {
    let (mut db, casual) = setup();
    assert!(cancel_tournament(&mut db, &casual).is_err());
    let players = vec!["alice".to_string(), "bob".to_string()];
    let waiting = tournament(&mut db, &players, false);
    assert_eq!(
        db.play.rooms[&waiting].restriction(&db, "eve"),
        Some("tournament")
    );
    assert_eq!(db.play.rooms[&waiting].config.title, "対戦会 第1回戦");
    cancel_tournament(&mut db, &waiting).unwrap();
    assert!(!db.play.rooms.contains_key(&waiting));
    let active = tournament(&mut db, &players, false);
    for uid in players {
        write(
            &mut db,
            &uid,
            "play.ready",
            &json!({"id":active,"ready":true}),
        )
        .unwrap();
    }
    assert!(cancel_tournament(&mut db, &active).is_err());
    write(&mut db, "alice", "play.leave", &json!({"id":active})).unwrap();
    assert!(cancel_tournament(&mut db, &active).is_err());
}

#[test]
fn assigned_opener_follows_a_seat_move_and_private_links_rotate_after_kick() {
    let (mut db, id) = setup();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"first":0,"access":"private"}}),
    )
    .unwrap();
    let old_key = db.play.rooms[&id].key.clone();
    let invitation = json!({"id":id,"key":old_key});
    write(&mut db, "bob", "play.join", &invitation).unwrap();
    write(
        &mut db,
        "alice",
        "play.seat",
        &json!({"id":id,"from":0,"to":1}),
    )
    .unwrap();
    assert_eq!(db.play.rooms[&id].config.first, Some(1));
    write(&mut db, "alice", "play.remove", &json!({"id":id,"seat":0})).unwrap();
    assert_eq!(db.play.rooms[&id].config.first, Some(0));
    assert!(write(&mut db, "bob", "play.join", &invitation).is_err());
}

#[test]
fn many_players_have_distinct_names_even_when_some_suffixes_already_exist() {
    let (mut db, id) = setup();
    db.users.get_mut("bob").unwrap().name = "alice (2)".into();
    db.users.get_mut("eve").unwrap().name = "alice".into();
    db.users.get_mut("guest").unwrap().name = "alice".into();
    let mut room = db.play.rooms.remove(&id).unwrap();
    for uid in ["bob", "eve", "guest"] {
        room.players.push(Player::human(uid, true));
    }
    assert_eq!(
        room.names(&db),
        ["alice", "alice (2)", "alice (3)", "alice (4)"]
    );
    room.add_bots(std::iter::repeat_n(1, 1_000)).unwrap();
    let removed = room.players.remove(23);
    room.add_bots([1, 2, 1]).unwrap();
    assert_eq!(room.players[1_003].uid, removed.uid);
    assert_eq!(room.players[1_005].uid, "bot:入門bot 1001");
    let names = room.names(&db);
    assert_eq!(
        names.iter().collect::<std::collections::HashSet<_>>().len(),
        names.len()
    );
}

#[test]
fn spectator_hands_preserve_ratings_and_require_fresh_consent() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    write(&mut db, "bob", "play.join", &room).unwrap();
    let mut ready = json!({"id":id,"ready":true,"setupRevision":db.play.rooms[&id].setup_revision});
    write(&mut db, "bob", "play.ready", &ready).unwrap();
    let change = json!({"id":id,"config":{"first":0,"ranked":true,"spectatorHands":true}});
    assert!(write(&mut db, "bob", "play.config", &change).is_err());
    write(&mut db, "alice", "play.config", &change).unwrap();
    assert!(write(&mut db, "alice", "play.start", &room).is_err());
    assert!(write(&mut db, "bob", "play.ready", &ready).is_err());
    assert!(write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).is_err());
    let summary = &read(&db, "eve", "play.lobby", &json!({})).unwrap()["rooms"][0];
    assert_eq!(summary["spectatorHands"], true);
    assert_eq!(summary["openHands"], false);
    assert_eq!(summary["ranked"], true);
    assert_eq!(summary["official"], true);
    ready["setupRevision"] = json!(db.play.rooms[&id].setup_revision);
    write(&mut db, "bob", "play.ready", &ready).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    assert!(write(&mut db, "alice", "play.config", &change).is_err());
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();

    let db: Db = serde_json::from_value(json!(db)).unwrap();
    let observer = read(&db, "eve", "play.room", &room).unwrap();
    let view = &observer["eventView"];
    assert_eq!(view["log"][0]["text"], "D(?)");
    assert_eq!(view["actions"], json!([]));
    assert!(view["deck"].as_array().unwrap().iter().all(|c| c == "?"));
    for (i, uid) in ["alice", "bob"].into_iter().enumerate() {
        let player = read(&db, uid, "play.room", &room).unwrap();
        let hands = &player["eventView"]["hands"];
        assert_eq!(hands[1 - i][0]["card"], "?");
        for (j, card) in hands[i].as_array().unwrap().iter().enumerate() {
            assert_eq!(view["hands"][i][j]["card"], card["card"]);
            assert!(view["hands"][i][j]["id"].is_null());
        }
        let watch = read(&db, uid, "play.room", &json!({"id":id,"spectator":true})).unwrap();
        assert!(watch["me"].is_null());
        assert_eq!(watch["eventView"]["hands"][1 - i][0]["card"], "?");
    }
}

#[test]
fn switching_to_ranked_keeps_earlier_messages_private_after_reload() {
    let (mut db, id) = casual_room();
    let room = json!({"id":id});
    write(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"参加者のみ"}),
    )
    .unwrap();
    start(&mut db, &id, true);
    write(
        &mut db,
        "bob",
        "play.chat",
        &json!({"id":id,"body":"観戦者にも"}),
    )
    .unwrap();
    let before = read(&db, "eve", "play.room", &room).unwrap();
    assert_eq!(before["chat"].as_array().unwrap().len(), 1);
    assert_eq!(before["chat"][0]["body"], "観戦者にも");
    let db: Db = serde_json::from_value(json!(db)).unwrap();
    let watch = read(&db, "eve", "play.room", &room).unwrap();
    assert_eq!(watch["config"]["spectatorHands"], false);
    assert_eq!(watch["chat"], before["chat"]);
    assert_eq!(
        read(&db, "bob", "play.room", &room).unwrap()["chat"][0]["body"],
        "参加者のみ"
    );
}

#[test]
fn tournament_spectators_follow_the_first_draw_with_optional_hands() {
    let (mut db, _) = setup();
    let players = ["alice".to_owned(), "bob".to_owned()];
    for reveal in [false, true] {
        let id = tournament(&mut db, &players, reveal);
        let ready = json!({"id":id,"ready":true,"setupRevision":0});
        for uid in &players {
            write(&mut db, uid, "play.ready", &ready).unwrap();
        }
        let first = game(&db, &id).turn;
        play(&mut db, &id, &players[first], 0, json!({"id":"draw"})).unwrap();
        write(
            &mut db,
            "bob",
            "play.chat",
            &json!({"id":id,"body":"よろしく"}),
        )
        .unwrap();
        let watch = read(&db, "eve", "play.room", &json!({"id":id,"spectator":true})).unwrap();
        assert!(watch.get("delay").is_none());
        assert_eq!(watch["config"]["ranked"], true);
        assert!(watch["timer"]["deadline"].is_number());
        assert_eq!(watch["chat"][0]["body"], "よろしく");
        assert_eq!(watch["eventView"]["revision"], 1);
        assert_eq!(watch["eventView"]["hands"][first][0]["card"] != "?", reveal);
    }
}

#[test]
fn explicit_open_tables_are_casual_and_reveal_current_hands_to_everyone() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    write(&mut db, "bob", "play.join", &room).unwrap();
    let ready = json!({"id":id,"ready":true});
    let previous = db.play.rooms[&id].setup_revision;
    write(&mut db, "bob", "play.ready", &ready).unwrap();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({
            "id":id,"config":{"first":0,"settings":{"openHands":true},"ranked":true}
        }),
    )
    .unwrap();
    assert!(write(&mut db, "alice", "play.start", &room).is_err());
    let lobby = read(&db, "guest", "play.lobby", &json!({})).unwrap();
    assert_eq!(lobby["rooms"][0]["openHands"], true);
    assert_eq!(lobby["rooms"][0]["ranked"], false);
    assert!(write(&mut db, "bob", "play.ready", &ready).is_err());
    let mut ready = json!({"id":id,"ready":true, "setupRevision":previous});
    assert!(write(&mut db, "bob", "play.ready", &ready).is_err());
    ready["setupRevision"] = read(&db, "bob", "play.room", &room).unwrap()["setupRevision"].clone();
    write(&mut db, "bob", "play.ready", &ready).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    let view = &read(&db, "guest", "play.room", &room).unwrap()["eventView"];
    let hands: Vec<Vec<Value>> = view["hands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            h.as_array()
                .unwrap()
                .iter()
                .map(|c| c["card"].clone())
                .collect()
        })
        .collect();
    assert_eq!(json!(hands), json!(game(&db, &id).hands));
    let cards = json!([hands[0][0]]);
    for action in ["give", "discard"] {
        assert!(
            play(
                &mut db,
                &id,
                "alice",
                1,
                json!({"type":action,"cards":cards})
            )
            .is_err()
        );
    }
}

#[test]
fn account_removal_leaves_active_games_and_anonymizes_stored_scores() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    let waiting = write(&mut db, "alice", "play.create", &json!({})).unwrap();
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":id, "name":"標準"}),
    )
    .unwrap();
    start(&mut db, &id, false);
    write(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"よろしく"}),
    )
    .unwrap();
    withdraw(&mut db, "alice");
    db.users.get_mut("alice").unwrap().name = "退会したユーザー".into();
    assert!(!db.play.templates.contains_key("alice"));
    assert!(read(&db, "bob", "play.room", &waiting).is_err());
    let view = read(&db, "bob", "play.room", &room).unwrap();
    assert_eq!(view["chat"], json!([]));
    assert_eq!(view["view"]["rank"], json!([1, 0]));
    assert_eq!(view["phase"], "finished");
    assert!(
        view["score"]
            .as_str()
            .unwrap()
            .contains("退会したユーザー:")
    );
    assert!(!view["score"].as_str().unwrap().contains("alice:"));
}

#[test]
fn a_bot_only_stalemate_pauses_every_two_laps_and_keeps_the_same_cards() {
    let (mut db, _) = setup();
    let data = json!({
        "level":2,"seat":0,"position":{
            "settings":{},"hands":[["As"],["4s"],["6s"]],"deck":[],
            "turn":0,"revolution":false,"field":null
        }
    });
    let room = write(&mut db, "alice", "play.practice", &data).unwrap();
    let id = room["id"].as_str().unwrap();
    write(&mut db, "alice", "play.leave", &room).unwrap();
    let hands = game(&db, id).hands.clone();
    for lap in 0..2 {
        for offset in 1..=4 {
            let state = &db.play.rooms[id];
            assert!(!state.paused);
            let seat = game(&db, id).turn;
            let uid = state.players[seat].uid.clone();
            play(&mut db, id, &uid, lap * 4 + offset, json!({"id":"pass"})).unwrap();
        }
        assert!(db.play.rooms[id].paused);
        assert!(!tick_at(&mut db, now() + 1_000_000));
        let state = game(&db, id);
        assert_eq!(state.hands, hands);
        assert_eq!(state.log.len(), 5 + lap * 4);
        assert!(!state.finished());
        let key = db.play.rooms[id].key.clone();
        assert!(write(&mut db, "eve", "play.resume", &json!({"id":id, "key":key})).is_err());
        let listed = read(&db, "alice", "play.lobby", &json!({})).unwrap();
        assert!(
            listed["rooms"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == id && r["paused"] == true)
        );
        write(&mut db, "alice", "play.resume", &room).unwrap();
        assert!(!db.play.rooms[id].paused);
    }
}

#[test]
fn drawing_new_cards_gives_the_remaining_bots_more_time_to_find_a_play() {
    let (mut db, _) = setup();
    let data = json!({
        "level":2,"seat":0,"position":{
            "settings":{},"hands":[["As"],["4s"],["6s"]],"deck":["4d","4h","6h","6c"],
            "turn":0,"revolution":false,"field":null
        }
    });
    let room = write(&mut db, "alice", "play.practice", &data).unwrap();
    let id = room["id"].as_str().unwrap();
    write(&mut db, "alice", "play.leave", &room).unwrap();
    for turn in 0..8 {
        let state = &db.play.rooms[id];
        assert!(!state.paused);
        let game = game(&db, id);
        let uid = state.players[game.turn].uid.clone();
        let mut index = game.log.len();
        if turn < 4 {
            play(&mut db, id, &uid, index, json!({"id":"draw"})).unwrap();
            index += 1;
        }
        play(&mut db, id, &uid, index, json!({"id":"pass"})).unwrap();
    }
    assert!(db.play.rooms[id].paused);
}

#[test]
fn a_bot_plays_its_own_turn_through_the_same_checked_action_as_a_browser() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({
            "id":id,"config":{"ranked":true,"access":"private","first":0}
        }),
    )
    .unwrap();
    write(&mut db, "alice", "play.bot", &json!({"id":id,"level":2})).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    play(&mut db, &id, "alice", 1, json!({"id":"pass"})).unwrap();
    let uid = db.play.rooms[&id].players[1].uid.clone();
    let browser = read(&db, &uid, "play.room", &room).unwrap();
    assert_eq!(browser["config"]["ranked"], true);
    assert_eq!(browser["players"][1]["level"], 2);
    let table = db.play.rooms[&id].event_game.clone().unwrap();
    assert!(table.sandbox().bot_turn(0, 2, 7, &Policy::Auto).is_err());
    let (input, _) = table.sandbox().bot_turn(1, 2, 7, &Policy::Auto).unwrap();
    // The proposal refers only to the bot's own cards.
    let own: Vec<_> = browser["eventView"]["hands"][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    assert!(
        input
            .cards
            .values()
            .flatten()
            .all(|id| own.contains(&json!(id)))
    );
    play(&mut db, &id, &uid, 2, json!(input)).unwrap();
    assert!(play(&mut db, &id, &uid, 2, json!({"id":"pass"})).is_err());
}

#[test]
fn branch_restores_the_exact_turn_without_revealing_or_recrediting_the_original() {
    let (mut db, _) = setup();
    let data = json!({"level":1,"seat":0,"position":{
        "settings":{},"hands":[["5s","7h"],["4c"]],"deck":["3d","As"],
        "turn":0,"field":null,"revolution":false
    }});
    let room = write(&mut db, "alice", "play.practice", &data).unwrap();
    let id = room["id"].as_str().unwrap();
    play(&mut db, id, "alice", 0, json!({"id":"draw"})).unwrap();
    let key = db.play.rooms[id].key.clone();
    let from_draw = json!({"id":id,"key":key,"index":1,"level":3});
    assert!(write(&mut db, "bob", "play.branch", &from_draw).is_err());
    play(
        &mut db,
        id,
        "alice",
        1,
        json!({"type":"play","cards":["5s","7h"]}),
    )
    .unwrap();
    play(
        &mut db,
        id,
        "alice",
        2,
        json!({"type":"play","cards":["3d"]}),
    )
    .unwrap();
    let original = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(original["phase"], "finished");
    for request in [
        json!({"id":id,"index":1,"level":3}),
        json!({"id":id,"key":key,"index":3,"level":3}),
        json!({"id":id,"key":key,"index":2,"seat":4,"level":3}),
    ] {
        assert!(write(&mut db, "bob", "play.branch", &request).is_err());
    }
    let copy = write(&mut db, "bob", "play.branch", &from_draw).unwrap();
    let state = read(&db, "bob", "play.room", &copy).unwrap();
    assert_ne!(state["key"], key);
    assert_eq!(state["practiceFrom"], 1);
    assert_eq!(state["config"]["access"], "private");
    assert_eq!(state["practice"], true);
    assert_eq!(state["config"]["ranked"], false);
    let cards = |seat: usize| -> Vec<Value> {
        state["eventView"]["hands"][seat]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["card"].clone())
            .collect()
    };
    assert_eq!(cards(0), [json!("5s"), json!("7h"), json!("3d")]);
    assert_eq!(cards(1), [json!("?")]);
    let practice = game(&db, copy["id"].as_str().unwrap());
    assert!(practice.drew);
    assert_eq!(practice.remaining(), 1);
    assert_eq!(practice.log.len(), 1);
    assert!(
        play(
            &mut db,
            copy["id"].as_str().unwrap(),
            "bob",
            1,
            json!({"id":"draw"})
        )
        .is_err()
    );
    assert!(read(&db, "alice", "play.room", &copy).is_err());
    let second = write(
        &mut db,
        "bob",
        "play.branch",
        &json!({"id":id,"key":key,"index":2,"level":2}),
    )
    .unwrap();
    let second_id = second["id"].as_str().unwrap();
    play(
        &mut db,
        second_id,
        "bob",
        2,
        json!({"type":"play","cards":["3d"]}),
    )
    .unwrap();
    let book = crate::stats::read(&db, "bob", "stats.book", &json!({})).unwrap();
    assert_eq!(book["entries"].as_array().unwrap().len(), 1);
    assert_eq!(
        read(&db, "alice", "play.room", &room).unwrap()["score"],
        original["score"]
    );
}

#[test]
fn online_seats_get_turn_notices_outside_the_table_and_only_until_the_turn_ends() {
    let (mut db, id) = setup();
    db.online.insert("alice".into());
    db.online.insert("bob".into());
    notify(&mut db, "alice", "follow", "friend", "/user/bob");
    start(&mut db, &id, false);
    let list = |db: &Db, user| db.read(user, "notices.list", &json!({})).unwrap();
    let notice = list(&db, "alice")[0].clone();
    assert_eq!(notice["kind"], "turn");
    assert_eq!(notice["path"], format!("/room/{id}"));
    db.write("alice", "notices.read", &json!({"kind":"follow"}))
        .unwrap();
    assert_eq!(list(&db, "alice")[0]["read"], false);
    assert_eq!(list(&db, "alice")[1]["read"], true);
    let key = list(&db, "alice")[1]["id"].clone();
    db.write("alice", "notices.read", &json!({"id":key, "read":false}))
        .unwrap();
    assert_eq!(list(&db, "alice")[1]["read"], false);
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    assert_eq!(list(&db, "alice")[0]["id"], notice["id"]);
    play(&mut db, &id, "alice", 1, json!({"id":"pass"})).unwrap();
    assert_eq!(list(&db, "alice")[0]["kind"], "follow");
    assert_eq!(list(&db, "bob")[0]["kind"], "turn");
    write(&mut db, "alice", "play.leave", &json!({"id":id})).unwrap();
    assert_eq!(list(&db, "bob"), json!([]));
}

#[test]
fn waiting_room_enforces_table_capacity_and_rejects_retired_rule_slots() {
    let (mut db, id) = setup();
    for config in [
        json!({"capacity":17}),
        json!({"settings":{"modules":[]}}),
        json!({"settings":{"systemRules":{}}}),
    ] {
        let data = json!({"id":id,"config":config});
        assert!(write(&mut db, "alice", "play.config", &data).is_err());
    }
    let full = json!({"id":id,"config":{"capacity":16}});
    write(&mut db, "alice", "play.config", &full).unwrap();
    assert_eq!(db.play.rooms[&id].config.capacity, 16);
}

fn test_build(db: &mut Db, preset: &str) -> String {
    use crate::compiler::{Artifact, Build, Output};
    db.builds.insert(
        "alice",
        Build {
            project: json!({}),
            artifact: Some(Artifact {
                hash: preset.into(),
                output: Output::Rules(qk_engine::events::Bundle::builtin(preset).unwrap()),
            }),
        },
    )
}

#[test]
fn host_can_reuse_only_a_saved_custom_rule_with_other_players_seated() {
    let (mut db, id) = setup();
    let build = test_build(&mut db, "doubt");
    let source = write(&mut db, "alice", "play.create", &json!({"buildId":build})).unwrap();
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":source["id"],"name":"練習用"}),
    )
    .unwrap();
    let saved = read(&db, "alice", "play.templates", &json!({})).unwrap();
    let room = json!({"id":id});
    write(&mut db, "bob", "play.join", &room).unwrap();
    write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    write(
        &mut db,
        "bob",
        "play.chat",
        &json!({"id":id,"body":"こんにちは"}),
    )
    .unwrap();
    let before = read(&db, "alice", "play.room", &room).unwrap();
    let mut change = json!({"id":id, "setupRevision":before["setupRevision"],
        "ruleTemplate":saved[0]["id"], "config":{"title":"友達と","ranked":true}});
    change["config"]["settings"] = json!({"preset":"classic"});
    assert!(write(&mut db, "alice", "play.config", &change).is_err());
    change["config"]["settings"] = saved[0]["config"]["settings"].clone();
    write(&mut db, "alice", "play.config", &change).unwrap();
    assert!(write(&mut db, "alice", "play.config", &change).is_err());
    let after = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(after["eventPreset"], saved[0]["eventBundle"]["preset"]);
    assert_eq!(after["key"], before["key"]);
    assert_eq!(after["chat"], before["chat"]);
    assert_eq!(after["players"][1]["uid"], "bob");
    assert_eq!(after["players"][1]["ready"], false);
    assert_eq!(after["config"]["access"], "public");
    assert_eq!(after["config"]["title"], "友達と");
    assert_eq!(after["config"]["ranked"], false);
}

#[test]
fn a_user_bundle_with_official_code_stays_custom_through_templates_and_history() {
    let (mut db, id) = setup();
    let build = test_build(&mut db, "standard");
    let request = json!({"id":id,"config":{"ranked":true,"first":0},"buildId":build});
    write(&mut db, "alice", "play.config", &request).unwrap();
    let room = json!({"id":id});
    let waiting = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(waiting["official"], false);
    assert_eq!(waiting["config"]["ranked"], false);
    let change = json!({"id":id,"config":{"title":"別名","first":0},"keepPreset":true});
    write(&mut db, "alice", "play.config", &change).unwrap();
    let changed = read(&db, "alice", "play.room", &room).unwrap();
    assert_eq!(changed["eventPreset"], waiting["eventPreset"]);
    assert!(!changed["eventPreset"].is_null());
    let conflict = json!({"id":id,"config":{},"buildId":build,"keepPreset":true});
    assert!(write(&mut db, "alice", "play.config", &conflict).is_err());
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":id,"name":"自作"}),
    )
    .unwrap();
    let saved = read(&db, "alice", "play.templates", &json!({})).unwrap();
    assert!(saved[0]["eventBundle"].get("wasm").is_none());
    let copy = write(
        &mut db,
        "alice",
        "play.create",
        &json!({"template":saved[0]["id"]}),
    )
    .unwrap();
    let restored = read(&db, "alice", "play.room", &copy).unwrap();
    assert_eq!(restored["official"], false);
    assert_eq!(restored["eventPreset"], waiting["eventPreset"]);
    write(&mut db, "bob", "play.join", &room).unwrap();
    write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    write(&mut db, "alice", "play.start", &room).unwrap();
    play(&mut db, &id, "alice", 0, json!({"id":"draw"})).unwrap();
    assert!(play(&mut db, &id, "alice", 1, json!({"id":"draw"})).is_err());
    write(&mut db, "bob", "play.leave", &room).unwrap();
    let history = crate::stats::read(&db, "alice", "stats.history", &json!({})).unwrap();
    assert_eq!(history[0]["id"], id);
    assert_eq!(history[0]["rank"], 1);
    assert_eq!(history[0]["preset"], "custom");
    assert_eq!(history[0]["official"], false);
    assert!(history[0]["delta"].is_null());
}

#[test]
fn bots_finish_every_preset_and_only_standard_tables_keep_a_score_sheet() {
    for preset in ["classic", "doubt"] {
        let (mut db, id) = setup();
        let room = json!({"id":id});
        // Advancing by five seconds per poll would give a worker only about
        // 24 ms of real time. Both games should finish on the bots' own moves.
        let mut config = json!({"id":id,"config":{
            "first":0, "clock":{"mode":"none","seconds":0,"increment":0}
        }});
        let custom = preset == "doubt";
        if custom {
            config["buildId"] = json!(test_build(&mut db, preset));
        } else {
            config["config"]["settings"] = json!(Settings::preset(preset));
        }
        write(&mut db, "alice", "play.config", &config).unwrap();
        let bots = if custom { 3 } else { 2 };
        for _ in 0..bots {
            write(&mut db, "alice", "play.bot", &json!({"id":id,"level":3})).unwrap();
        }
        write(&mut db, "alice", "play.start", &room).unwrap();
        write(&mut db, "alice", "play.leave", &room).unwrap();
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut at = now();
        while !db.play.rooms[&id].done() {
            assert!(std::time::Instant::now() < limit, "{preset} did not finish");
            assert!(!db.play.rooms[&id].paused, "{preset} stalled");
            at += 5_000;
            if !tick_at(&mut db, at) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        let finished = read(&db, "alice", "play.room", &room).unwrap();
        assert_eq!(finished["phase"], "finished");
        assert_eq!(finished["view"].is_null(), custom, "{preset}");
        assert_eq!(finished["score"].is_null(), custom, "{preset}");
        if custom {
            // The three bots share 39 cards. After play 52 only a proven
            // bluff can put cards back into circulation.
            let table = db.play.rooms[&id].event_game.as_ref().unwrap();
            let view = table.view(None, Default::default()).unwrap();
            let mut plays = 0;
            let mut returned = 0;
            for (i, row) in view["log"].as_array().unwrap().iter().enumerate() {
                let text = row["text"].as_str().unwrap_or_default();
                if text.starts_with("宣言(") {
                    plays += 1;
                } else if plays >= 52 && text.starts_with("ダウト") {
                    assert_eq!(text, "ダウト成功");
                    let before = table.replay(None, i).unwrap();
                    returned += before["field"].as_array().unwrap().len();
                }
            }
            assert_eq!(table.play_count(), plays);
            assert!(plays <= 52 + 39 + returned);
            assert_eq!(table.ranks()[0], 4);
        } else {
            let sheet = game(&db, &id);
            assert!(sheet.finished());
            assert_eq!(
                sheet.log.len(),
                finished["eventView"]["revision"].as_u64().unwrap() as usize
            );
        }
    }
}

#[test]
fn retired_remote_bot_requests_do_not_add_a_seat() {
    let (mut db, id) = setup();
    assert!(
        write(
            &mut db,
            "alice",
            "play.bot",
            &json!({"id":id,"level":2,"remote":true})
        )
        .is_err()
    );
    assert_eq!(db.play.rooms[&id].players.len(), 1);
}

#[test]
fn obsolete_bot_wasm_is_rejected_when_applying_a_saved_template() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (mut db, _) = setup();
    let wasm = STANDARD.encode(
        wat::parse_str(
            r#"(module (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
        )
        .unwrap(),
    );
    let template: Template = serde_json::from_value(json!({
        "id":"old", "name":"old", "config":Config::default(), "bots":[3],
        "policies":[{"custom":wasm}]
    }))
    .unwrap();
    db.play.templates.insert("alice".into(), vec![template]);
    let err = write(&mut db, "alice", "play.create", &json!({"template":"old"})).unwrap_err();
    assert!(err.contains("SDK"), "{err}");
}

#[test]
fn retired_bot_kinds_are_rejected() {
    let (mut db, id) = setup();
    for old in ["prime", "family", "general"] {
        assert!(
            write(
                &mut db,
                "alice",
                "play.bot",
                &json!({"id":id,"level":4,"policy":old})
            )
            .is_err()
        );
    }
}

#[test]
fn composite_accepts_five_distinct_official_bots_with_fixed_ratings() {
    let (mut db, id) = setup();
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":{"ranked":true,"capacity":6,"settings":Settings::preset("composite")}}),
    )
    .unwrap();
    let bots = ["intro", "easy", "normal", "hard", "expert"];
    for bot in bots {
        let mut request = json!({"id":id,"policy":{"official":bot}});
        write(&mut db, "alice", "play.bot", &request).unwrap();
        if bot == "intro" {
            request["level"] = json!(5);
            assert!(write(&mut db, "alice", "play.bot", &request).is_err());
        }
    }
    let room = read(&db, "alice", "play.room", &json!({"id":id})).unwrap();
    assert_eq!(room["botTarget"], "composite");
    for (i, bot) in bots.iter().enumerate() {
        let player = &room["players"][i + 1];
        assert_eq!(player["botKind"], "official");
        assert_eq!(player["botId"], *bot);
        assert_eq!(player["level"], i + 1);
        assert_eq!(player["botRating"], [1425, 1500, 1550, 1625, 1675][i]);
    }
}

#[test]
fn human_rating_uses_the_disclosed_fixed_bot_strength() {
    let loss = |preset, level, expected: i32| {
        let (mut db, id) = setup();
        let data = json!({"id":id});
        write(
            &mut db,
            "alice",
            "play.config",
            &json!({"id":id,"config":{"ranked":true,"settings":Settings::preset(preset)}}),
        )
        .unwrap();
        assert!(
            write(
                &mut db,
                "alice",
                "play.bot",
                &json!({"id":id,"level":level,"remote":true})
            )
            .is_err()
        );
        write(
            &mut db,
            "alice",
            "play.bot",
            &json!({"id":id,"level":level}),
        )
        .unwrap();
        let view = read(&db, "alice", "play.room", &data).unwrap();
        assert_eq!(view["players"][1]["botRating"], expected);
        write(&mut db, "alice", "play.start", &data).unwrap();
        write(&mut db, "alice", "play.leave", &data).unwrap();
        let room = &db.play.rooms[&id];
        assert_eq!(room.result[&room.players[1].uid]["delta"], 0);
        room.result["alice"]["delta"].as_i64().unwrap()
    };
    assert!(loss("standard", 1, 1425) < loss("standard", 5, 1725));
    assert!(loss("composite", 3, 1550) < loss("classic", 3, 1600));
    assert_eq!(loss("beginner", 2, 1500), loss("semiprime", 2, 1500));
}

#[test]
fn new_tables_require_build_provenance_even_for_valid_wasm() {
    let (mut db, id) = setup();
    let bundle = qk_engine::events::Bundle::builtin("doubt").unwrap();
    let old_rules = json!({"id":"oldRules","name":"rules","config":Config::default(),"bots":[],
        "eventBundle":bundle});
    let old_bot = json!({"id":"oldBot","name":"bot","config":Config::default(),"bots":[2],
        "policies":[{"custom":qk_engine::events::bot::strategy("doubt")}]});
    db.play.templates.insert(
        "alice".into(),
        serde_json::from_value(json!([old_rules, old_bot])).unwrap(),
    );
    for template in ["oldRules", "oldBot"] {
        let error = write(
            &mut db,
            "alice",
            "play.create",
            &json!({"template":template}),
        )
        .unwrap_err();
        assert!(error.contains("再ビルド"), "{error}");
    }
    assert!(
        write(
            &mut db,
            "alice",
            "play.config",
            &json!({"id":id,"config":{},"eventBundle":bundle})
        )
        .is_err()
    );
    assert!(
        write(
            &mut db,
            "alice",
            "play.solo",
            &json!({"level":2,"policy":{"custom":qk_engine::events::bot::strategy("doubt")}})
        )
        .is_err()
    );
}

#[test]
fn custom_bot_builds_survive_a_level_change_and_template_reload() {
    use crate::compiler::{Artifact, Build, Output};
    let (mut db, id) = casual_room();
    let build = db.builds.insert(
        "alice",
        Build {
            project: json!({"bot":"private bot source"}),
            artifact: Some(Artifact {
                hash: "b".repeat(64),
                output: Output::Bot(
                    qk_engine::events::bot::strategy("doubt")
                        .unwrap()
                        .to_owned(),
                ),
            }),
        },
    );
    write(
        &mut db,
        "alice",
        "play.bot",
        &json!({"id":id,"policy":{"buildId":build},"level":1}),
    )
    .unwrap();
    let revision = db.play.rooms[&id].setup_revision;
    write(
        &mut db,
        "alice",
        "play.bot",
        &json!({"id":id,"seat":1,"setupRevision":revision,"level":2}),
    )
    .unwrap();
    write(
        &mut db,
        "alice",
        "play.saveTemplate",
        &json!({"id":id,"name":"bot"}),
    )
    .unwrap();
    let stored = serde_json::to_string(&db).unwrap();
    assert!(!stored.contains("private bot source"));
    let mut db: Db = serde_json::from_str(&stored).unwrap();
    let templates = read(&db, "alice", "play.templates", &json!({})).unwrap();
    assert!(templates[0].get("bot_hashes").is_none());
    let copy = write(
        &mut db,
        "alice",
        "play.create",
        &json!({"template":templates[0]["id"]}),
    )
    .unwrap();
    let room = read(&db, "alice", "play.room", &copy).unwrap();
    assert_eq!(room["players"][1]["botKind"], "custom");
    assert_eq!(room["players"][1]["level"], 2);
}

#[test]
fn estimates_require_a_finished_visible_room_and_hide_every_private_field() {
    let (mut db, id) = setup();
    let build = test_build(&mut db, "minimal");
    let query = json!({"id":id});
    let config = json!({"id":id, "buildId":build, "config":{"first":0, "access":"private"}});
    write(&mut db, "alice", "play.config", &config).unwrap();
    let key = db.play.rooms[&id].key.clone();
    let invited = json!({"id":id,"key":key});
    write(&mut db, "bob", "play.join", &invited).unwrap();
    write(&mut db, "bob", "play.ready", &json!({"id":id,"ready":true})).unwrap();
    write(&mut db, "alice", "play.start", &query).unwrap();
    assert!(read(&db, "alice", "play.estimates", &query).is_err());
    assert!(read(&db, "eve", "play.estimates", &invited).is_err());
    write(&mut db, "bob", "play.leave", &query).unwrap();
    assert!(read(&db, "eve", "play.estimates", &query).is_err());
    let rates = read(&db, "eve", "play.estimates", &invited).unwrap();
    assert_eq!(rates, read(&db, "alice", "play.estimates", &query).unwrap());
    assert_eq!(rates.as_object().unwrap().len(), 3);
    assert!(rates["estimate"].as_str().unwrap().contains("bot対局32局"));
    assert_eq!(rates["from"], 0);
    assert_eq!(rates["history"][1], json!([100.0, 0.0]));
    assert!(read(&db, "alice", "play.review", &json!({"id":id,"index":0})).is_err());
}

#[test]
fn room_limits_follow_the_creator_and_allow_joining_and_existing_rematches() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    start(&mut db, &id, true);
    write(&mut db, "bob", "play.leave", &room).unwrap();
    let next = write(&mut db, "alice", "play.rematch", &room).unwrap();
    write(&mut db, "alice", "play.leave", &next).unwrap();
    let next_id = next["id"].as_str().unwrap();
    assert_eq!(db.play.rooms[next_id].host, "bob");
    for _ in 0..2 {
        write(&mut db, "alice", "play.create", &json!({})).unwrap();
    }
    let mut db: Db = serde_json::from_value(json!(db)).unwrap();
    assert!(
        write(&mut db, "alice", "play.create", &json!({}))
            .unwrap_err()
            .contains("待合室が3件")
    );
    assert_eq!(
        write(&mut db, "alice", "play.rematch", &room).unwrap(),
        next
    );
    let other = write(&mut db, "bob", "play.create", &json!({})).unwrap();
    write(&mut db, "alice", "play.join", &other).unwrap();
    tournament(&mut db, &["alice".into(), "bob".into()], false);
    write(&mut db, "bob", "play.leave", &next).unwrap();
    write(&mut db, "alice", "play.create", &json!({})).unwrap();
    assert!(
        write(&mut db, "alice", "play.rematch", &room)
            .unwrap_err()
            .contains("待合室が3件")
    );
}

#[test]
fn room_limits_count_paused_practice_and_release_finished_games() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    write(&mut db, "alice", "play.leave", &json!({"id":id})).unwrap();
    let data = json!({"level":1,"seat":0,"position":{
        "settings":{},"hands":[["3"],["5"]],"deck":[],"turn":0,"revolution":false
    }});
    for (uid, limit) in [("alice", 10), ("guest", 3)] {
        let mut rooms = vec![];
        for _ in 0..limit {
            rooms.push(write(&mut db, uid, "play.practice", &data).unwrap());
        }
        db.play
            .rooms
            .get_mut(rooms[0]["id"].as_str().unwrap())
            .unwrap()
            .paused = true;
        for op in ["play.create", "play.practice", "play.solo", "play.branch"] {
            assert!(
                write(&mut db, uid, op, &json!({}))
                    .unwrap_err()
                    .contains(&format!("未終了の部屋が{limit}件"))
            );
        }
        write(&mut db, uid, "play.leave", &rooms[1]).unwrap();
        write(&mut db, uid, "play.create", &json!({})).unwrap();
    }
}

#[test]
fn practice_expires_after_a_day_of_inactivity_even_after_restart() {
    let (mut db, _) = setup();
    let day = 86_400_000;
    let at = now();
    let data = json!({"level":1,"seat":0,"position":{
        "settings":{},"hands":[["3"],["5"]],"deck":["7"],"turn":0,"revolution":false
    }});
    let room = write_at(&mut db, "alice", "play.practice", &data, at).unwrap();
    let id = room["id"].as_str().unwrap();
    write_at(
        &mut db,
        "alice",
        "play.action",
        &json!({"id":id,"index":0,"action":{"id":"draw"}}),
        at + 100,
    )
    .unwrap();
    let mut db: Db = serde_json::from_value(json!(db)).unwrap();
    db.online.insert("alice".into());
    let end = at + 100 + day;
    assert!(!tick_at(&mut db, end - 1));
    let pass = json!({"id":id,"index":1,"action":{"id":"pass"}});
    assert!(write_at(&mut db, "alice", "play.action", &pass, end).is_err());
    assert!(tick_at(&mut db, end));
    assert!(!db.play.rooms.contains_key(id));
    assert_eq!(
        db.read("alice", "stats.history", &json!({})).unwrap(),
        json!([])
    );
}

#[test]
fn idle_cleanup_ignores_chat_and_resume_and_clears_the_turn_notice() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    let room = json!({"id":id});
    let at = db.play.rooms[&id].timer.since;
    let end = at + turns::WEEK_MS;
    for n in 1..=4 {
        assert!(tick_at(&mut db, at + n * 60_000));
    }
    assert!(db.play.rooms[&id].paused);
    write_at(
        &mut db,
        "alice",
        "play.chat",
        &json!({"id":id,"body":"hello"}),
        end - 2,
    )
    .unwrap();
    assert!(!tick_at(&mut db, end - 1));
    assert!(write_at(&mut db, "alice", "play.resume", &room, end).is_err());
    write_at(&mut db, "alice", "play.resume", &room, end - 1).unwrap();
    assert_ne!(
        db.read("alice", "notices.list", &json!({})).unwrap(),
        json!([])
    );
    assert!(tick_at(&mut db, end));
    assert!(!db.play.rooms.contains_key(&id));
    assert_eq!(
        db.read("alice", "notices.list", &json!({})).unwrap(),
        json!([])
    );
}

#[test]
fn idle_ranked_turn_forfeits_once_and_continues_with_remaining_players() {
    let (mut db, id) = setup();
    let room = json!({"id":id});
    let config = json!({"first":0,"ranked":true,"clock":{"mode":"none","seconds":0,"increment":0}});
    write(
        &mut db,
        "alice",
        "play.config",
        &json!({"id":id,"config":config}),
    )
    .unwrap();
    for uid in ["bob", "eve"] {
        write(&mut db, uid, "play.join", &room).unwrap();
    }
    for uid in ["bob", "eve"] {
        write(&mut db, uid, "play.ready", &json!({"id":id,"ready":true})).unwrap();
    }
    write(&mut db, "alice", "play.start", &room).unwrap();
    let end = db.play.rooms[&id].timer.since + turns::WEEK_MS;
    assert!(tick_at(&mut db, end - 1));
    assert!(db.play.rooms[&id].paused);
    assert!(tick_at(&mut db, end));
    assert_eq!(game(&db, &id).left, [0]);
    assert!(!db.play.rooms[&id].paused);
    assert!(!tick_at(&mut db, end + 1));
    assert!(tick_at(&mut db, end + turns::WEEK_MS));
    assert!(db.play.rooms[&id].done());
    assert!(!tick_at(&mut db, end + 2 * turns::WEEK_MS));
    let history = db.read("alice", "stats.history", &json!({})).unwrap();
    assert_eq!(history.as_array().unwrap().len(), 1);
    assert_eq!(history[0]["left"], true);
    assert_eq!(history[0]["ranked"], true);
}

#[test]
fn idle_cleanup_exempts_tournaments_and_correspondence() {
    let (mut db, id) = setup();
    start(&mut db, &id, false);
    let room = db.play.rooms.get_mut(&id).unwrap();
    room.paused = true;
    room.tournament = true;
    let end = room.timer.since + turns::WEEK_MS;
    assert!(!tick_at(&mut db, end));
    let room = db.play.rooms.get_mut(&id).unwrap();
    room.tournament = false;
    room.config.clock.mode = Mode::Correspondence;
    assert!(!tick_at(&mut db, end));
}

#[test]
fn idle_cleanup_discards_stalled_ranked_bots_without_inventing_a_result() {
    let (mut db, _) = setup();
    let room = write(&mut db, "alice", "play.solo", &json!({"level":1,"seats":3})).unwrap();
    let id = room["id"].as_str().unwrap();
    let at = db.play.rooms[id].timer.since;
    write_at(&mut db, "alice", "play.leave", &room, at).unwrap();
    db.play.rooms.get_mut(id).unwrap().paused = true;
    db.online.insert("alice".into());
    assert!(!tick_at(&mut db, at + turns::WEEK_MS - 1));
    assert!(tick_at(&mut db, at + turns::WEEK_MS));
    assert!(!db.play.rooms.contains_key(id));
    assert_eq!(
        db.read("alice", "stats.history", &json!({})).unwrap(),
        json!([])
    );
}

#[test]
fn tournament_pins_private_custom_rules_across_restart_and_multiple_games() {
    let (mut db, _) = setup();
    let build = test_build(&mut db, "doubt");
    let data = json!({"name":"大会","preset":"standard","buildId":build,"mode":"league","target":2,"start":now(),"config":{"ranked":true,"access":"private"}});
    assert!(crate::events::write(&mut db, "bob", "events.create", &data).is_err());
    let key = crate::events::write(&mut db, "alice", "events.create", &data).unwrap();
    let details = crate::events::read(&db, "alice", "events.get", &key).unwrap();
    assert!(!details["customName"].is_null());
    assert_eq!(details["config"]["ranked"], false);
    assert!(!details.to_string().contains("wasm"));
    for uid in ["alice", "bob"] {
        crate::events::write(
            &mut db,
            uid,
            "events.enter",
            &json!({"id":key["id"],"enter":true}),
        )
        .unwrap();
        crate::events::write(
            &mut db,
            uid,
            "events.check",
            &json!({"id":key["id"],"checked":true}),
        )
        .unwrap();
    }
    let mut db: Db = serde_json::from_value(serde_json::to_value(db).unwrap()).unwrap();
    crate::events::write(&mut db, "alice", "events.advance", &key).unwrap();
    for i in 0..2 {
        let event = crate::events::read(&db, "bob", "events.get", &key).unwrap();
        let room = json!({"id":event["tables"][0]["room"],"ready":true});
        assert_eq!(event["tables"][0]["games"].as_array().unwrap().len(), i);
        let waiting = read(&db, "alice", "play.room", &room).unwrap();
        assert_eq!(waiting["eventPreset"], details["eventPreset"]);
        assert!(read(&db, "eve", "play.room", &room).is_err());
        assert!(
            write(
                &mut db,
                "alice",
                "play.config",
                &json!({"id":room["id"],"config":{}})
            )
            .is_err()
        );
        for uid in ["alice", "bob"] {
            write(&mut db, uid, "play.ready", &room).unwrap();
        }
        write(&mut db, "alice", "play.leave", &room).unwrap();
    }
    let final_result = crate::events::read(&db, "bob", "events.get", &key).unwrap();
    assert_eq!(final_result["status"], "ended");
    assert_eq!(final_result["standings"][0]["user"]["id"], "bob");
}

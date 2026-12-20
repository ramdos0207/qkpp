use super::*;
use std::collections::HashSet;
fn event(n: usize, mode: &str) -> Event {
    Event {
        id: id(),
        name: "test".into(),
        owner: "a".into(),
        about: String::new(),
        start: 100,
        mode: mode.into(),
        onsite: true,
        venue: String::new(),
        rounds: 4,
        preset: "standard".into(),
        spectator_hands: false,
        club: String::new(),
        team_size: 1,
        teams: vec![],
        entries: vec![],
        checked: vec![],
        players: (0..n).map(|i| i.to_string()).collect(),
        tables: vec![],
        round: 0,
        ended: false,
        cancelled: false,
    }
}
#[test]
fn league_meets_once() {
    for n in 2..=20 {
        let mut e = event(n, "league");
        let mut opponents = HashSet::new();
        for r in 0..((n - 1) | 1) {
            e.round = r;
            for mut pair in e.pairs() {
                pair.sort();
                assert!(opponents.insert(pair));
            }
        }
        assert_eq!(opponents.len(), n * (n - 1) / 2);
    }
}
#[test]
fn knockout_has_power_of_two_round_two() {
    for n in 2..=20 {
        let pairs = event(n, "knockout").pairs();
        assert!(pairs.len().is_power_of_two());
        assert_eq!(pairs.iter().flatten().count(), n);
    }
}
#[test]
fn organizer_leaves_during_registration_or_play() {
    let mut db = Db::default();
    db.users.insert(
        "1".into(),
        crate::User {
            id: "1".into(),
            name: "次の主催者".into(),
            handle: "next".into(),
            ..Default::default()
        },
    );
    let mut current = event(2, "league");
    current.owner = "0".into();
    current.entries = current.players.clone();
    let mut planned = current.clone();
    planned.players.clear();
    current.round = 1;
    db.events.list = vec![current, planned];
    withdraw(&mut db, "0");
    assert_eq!(db.events.list[0].owner, "1");
    assert_eq!(db.events.list[0].entries.len(), 2);
    assert!(db.events.list[1].cancelled);
    assert_eq!(db.events.list[1].entries, vec!["1"]);
}

fn person(db: &mut Db, user: &str) {
    db.users.insert(
        user.into(),
        crate::User {
            id: user.into(),
            name: user.into(),
            handle: user.into(),
            ..Default::default()
        },
    );
}

#[test]
fn guest_must_register_before_entering_an_event() {
    for onsite in [false, true] {
        let (mut db, event) = setup(1, 0, "league", onsite);
        let data = json!({"id":event, "enter":true});
        db.users.insert(
            "guest".into(),
            crate::User {
                id: "guest".into(),
                ..Default::default()
            },
        );
        assert!(write(&mut db, "guest", "events.enter", &data).is_err());
        person(&mut db, "guest");
        crate::learning::transfer(&mut db, "guest");
        assert!(db.events.list[0].entries.is_empty());
        write(&mut db, "guest", "events.enter", &data).unwrap();
        assert_eq!(db.events.list[0].entries, ["guest"]);
    }
}

fn setup(team_size: usize, clubs: usize, mode: &str, onsite: bool) -> (Db, String) {
    let mut db = Db::default();
    person(&mut db, "host");
    let event = write(
        &mut db,
        "host",
        "events.create",
        &json!({
            "name":"クラブ交流大会","teamSize":team_size,"mode":mode,"start":now(),"rounds":4,
            "preset":"standard","onsite":onsite,
        }),
    )
    .unwrap();
    for team in 0..clubs {
        let members: Vec<_> = (0..team_size).map(|pos| format!("c{team}u{pos}")).collect();
        for p in &members {
            person(&mut db, p)
        }
        let club = crate::social::write(
            &mut db,
            &members[0],
            "clubs.save",
            &json!({"name":format!("クラブ{team}")}),
        )
        .unwrap();
        for p in &members[1..] {
            crate::social::write(&mut db, p, "clubs.join", &club).unwrap();
        }
        write(
            &mut db,
            &members[0],
            "events.lineup",
            &json!({
                "id":event["id"],"club":club["id"],"members":members,
            }),
        )
        .unwrap();
    }
    (db, event["id"].as_str().unwrap().into())
}

fn check_in(db: &mut Db, id: &str) {
    for p in db.events.list[0].entries.clone() {
        write(db, &p, "events.check", &json!({"id":id,"checked":true})).unwrap();
    }
}

#[test]
fn roster_checks_manager_duplicate_entries_withdrawal_and_check_in() {
    let (mut db, id) = setup(3, 2, "league", false);
    let a = db.events.list[0].teams[0].clone();
    let b = db.events.list[0].teams[1].clone();
    let command =
        json!({"id":id,"club":a.club,"members":["c0u1","c0u0","c0u2"],"version":a.version});
    for user in ["host", "c0u1", "c1u0"] {
        assert!(write(&mut db, user, "events.lineup", &command).is_err());
    }
    assert!(
        write(
            &mut db,
            "c0u0",
            "events.enter",
            &json!({"id":id,"enter":true})
        )
        .is_err()
    );
    assert!(
        write(
            &mut db,
            "host",
            "events.check",
            &json!({"id":id,"uid":"c0u0","checked":true})
        )
        .is_err()
    );
    assert!(
        write(
            &mut db,
            "host",
            "events.check",
            &json!({"id":id,"club":a.club,"checked":true})
        )
        .is_err()
    );
    crate::social::write(&mut db, "c1u2", "clubs.join", &json!({"id":a.club})).unwrap();
    for members in [
        vec!["c0u0", "c0u1"],
        vec!["c0u0", "c0u0", "c0u2"],
        vec!["c0u0", "c1u1", "c0u2"],
        vec!["c0u0", "c1u2", "c0u2"],
    ] {
        assert!(
            write(
                &mut db,
                "c0u0",
                "events.lineup",
                &json!({"id":id,"club":a.club,"members":members,"version":a.version})
            )
            .is_err()
        );
    }
    check_in(&mut db, &id);
    write(&mut db, "c0u0", "events.lineup", &command).unwrap();
    // First two changed roles. The third player keeps the original check-in.
    let details = read(&db, "host", "events.get", &json!({"id":id})).unwrap();
    assert_eq!(details["checked"], 4);
    assert_eq!(details["qualified"], 1);
    assert!(write(&mut db, "c0u0", "events.lineup", &command).is_err());
    assert!(write(&mut db, "host", "events.advance", &json!({"id":id})).is_err());
    write(
        &mut db,
        "c1u1",
        "events.enter",
        &json!({"id":id,"enter":false}),
    )
    .unwrap();
    let t = db.events.list[0].team(&b.club).unwrap();
    assert_eq!(t.members[1], "");
    assert_ne!(t.version, b.version);
    let version = t.version.clone();
    write(
        &mut db,
        "c1u0",
        "events.lineup",
        &json!({"id":id,"club":b.club,"members":[],"version":version}),
    )
    .unwrap();
    assert_eq!(db.events.list[0].teams.len(), 1);
    assert_eq!(db.events.list[0].entries.len(), 3);
}

#[test]
fn check_membership_again_at_start_and_freeze_the_draw() {
    let (mut db, id) = setup(3, 3, "league", true);
    let first = db.events.list[0].teams[0].clone();
    for team in db.events.list[0].teams.clone() {
        write(
            &mut db,
            "host",
            "events.check",
            &json!({"id":id,"club":team.club,"checked":true}),
        )
        .unwrap();
    }
    crate::social::write(&mut db, "c0u2", "clubs.leave", &json!({"id":first.club})).unwrap();
    write(&mut db, "host", "events.advance", &json!({"id":id})).unwrap();
    let e = &db.events.list[0];
    assert_eq!(e.players.len(), 2);
    assert_eq!(e.tables.len(), 3);
    assert!(!e.players.contains(&first.club));
    assert!(
        write(
            &mut db,
            "host",
            "events.check",
            &json!({"id":id,"checked":false})
        )
        .is_err()
    );
    assert!(
        write(
            &mut db,
            "c1u0",
            "events.enter",
            &json!({"id":id,"enter":false})
        )
        .is_err()
    );
}

#[test]
fn onsite_majority_waits_for_last_board_and_recovers_after_restart() {
    let (mut db, id) = setup(3, 2, "league", true);
    check_in(&mut db, &id);
    write(&mut db, "host", "events.advance", &json!({"id":id})).unwrap();
    let tables = db.events.list[0].tables.clone();
    assert_eq!(
        tables.iter().map(|t| t.role.as_str()).collect::<Vec<_>>(),
        ["先鋒", "中堅", "大将"]
    );
    for (i, table) in tables.iter().enumerate() {
        assert_eq!(table.table, i + 1);
        for p in &table.players {
            assert!(p.ends_with(&format!("u{i}")));
        }
        assert!(table.room.is_empty());
    }
    let submit = |i: usize, side: usize| json!({"eventId":id,"tableId":tables[i].id,"winner":tables[i].players[side]});
    assert!(write(&mut db, "c0u0", "events.result", &submit(0, 0)).is_err());
    write(&mut db, "host", "events.result", &submit(0, 1)).unwrap();
    assert!(write(&mut db, "host", "events.result", &submit(0, 0)).is_err());
    let mut correction = submit(0, 0);
    correction["previous"] = json!(tables[0].players[1]);
    write(&mut db, "host", "events.result", &correction).unwrap();
    write(&mut db, "host", "events.result", &submit(1, 0)).unwrap();
    let mut db: Db = serde_json::from_value(serde_json::to_value(&db).unwrap()).unwrap();
    let detail = read(&db, "host", "events.get", &json!({"id":id})).unwrap();
    assert_eq!(detail["fixtures"][0]["wins"], json!([2, 0]));
    assert_eq!(detail["fixtures"][0]["winner"], tables[0].clubs[0]);
    assert_eq!(detail["status"], "playing");
    assert_eq!(detail["canAdvance"], false);
    assert!(write(&mut db, "host", "events.advance", &json!({"id":id})).is_err());
    write(&mut db, "host", "events.result", &submit(2, 1)).unwrap();
    let detail = read(&db, "host", "events.get", &json!({"id":id})).unwrap();
    assert_eq!(detail["status"], "ended");
    assert_eq!(detail["teamStandings"][0]["club"], tables[0].clubs[0]);
    assert_eq!(detail["teamStandings"][0]["boardWins"], 2);
    assert_eq!(detail["teamStandings"][0]["boardLosses"], 1);
    assert_eq!(detail["teamStandings"][0]["wins"], 1);
    assert_eq!(detail["standings"].as_array().unwrap().len(), 6);
    assert!(write(&mut db, "host", "events.result", &correction).is_err());
}

#[test]
fn team_progression_handles_byes_and_fixed_board_order() {
    for mode in ["league", "swiss", "knockout"] {
        let (mut db, id) = setup(5, 5, mode, true);
        check_in(&mut db, &id);
        let mut pairs = HashSet::new();
        let mut byes = HashSet::new();
        let mut boards = 0;
        while !db.events.list[0].ended {
            write(&mut db, "host", "events.advance", &json!({"id":id})).unwrap();
            let e = &mut db.events.list[0];
            assert!(e.round <= 5);
            let mut active = HashSet::new();
            let current: Vec<_> = e
                .tables
                .iter()
                .filter(|t| t.round == e.round)
                .cloned()
                .collect();
            for chunk in current.chunks(5) {
                let mut pair = chunk[0].clubs.clone();
                pair.sort();
                if pair.len() == 1 {
                    assert!(byes.insert(pair[0].clone()));
                    continue;
                }
                if mode != "swiss" {
                    assert!(pairs.insert(pair));
                }
                for (pos, t) in chunk.iter().enumerate() {
                    for p in &t.players {
                        assert!(active.insert(p.clone()));
                        assert!(p.ends_with(&format!("u{pos}")));
                    }
                    boards += 1;
                    e.result(&t.id, &t.players[usize::from(pos < 2)], "")
                        .unwrap();
                }
            }
        }
        let e = &db.events.list[0];
        let count = e
            .individual_scores()
            .iter()
            .map(|(_, s)| s.wins)
            .sum::<usize>();
        assert_eq!(count, boards);
        if mode == "knockout" {
            assert_eq!(pairs.len(), 4);
            assert_eq!(e.ranked()[0].0, e.tables.last().unwrap().clubs[0]);
        }
        if mode == "league" {
            assert_eq!(pairs.len(), 10);
        }
        if mode == "swiss" {
            assert_eq!(byes.len(), 4);
        }
    }
}

#[test]
fn online_boards_report_results_and_prevent_forfeit_after_start() {
    let (mut db, id) = setup(3, 2, "knockout", false);
    check_in(&mut db, &id);
    write(&mut db, "host", "events.advance", &json!({"id":id})).unwrap();
    let tables = db.events.list[0].tables.clone();
    let rooms: HashSet<_> = tables.iter().map(|t| t.room.clone()).collect();
    assert_eq!(rooms.len(), 3);
    let first = &tables[0];
    write(
        &mut db,
        "host",
        "events.notify",
        &json!({"id":id,"tableId":first.id}),
    )
    .unwrap();
    for (i, t) in tables.iter().enumerate() {
        let fields = json!({"id":t.room});
        let command = json!({"eventId":id,"tableId":t.id,"winner":t.players[0]});
        if i == 2 {
            write(&mut db, "host", "events.forfeit", &command).unwrap();
            assert!(play::read(&db, "host", "play.room", &fields).is_err());
            continue;
        }
        for player in &t.players {
            play::write(
                &mut db,
                player,
                "play.ready",
                &json!({"id":t.room,"ready":true}),
            )
            .unwrap();
        }
        let live = play::read(&db, "host", "play.room", &fields).unwrap();
        assert_eq!(live["phase"], "playing");
        assert!(live["config"]["title"].as_str().unwrap().contains(&t.role));
        assert!(write(&mut db, "host", "events.forfeit", &command).is_err());
        assert!(write(&mut db, "host", "events.result", &command).is_err());
        play::write(&mut db, &t.players[1], "play.leave", &fields).unwrap();
        assert_eq!(db.events.list[0].tables[i].winner, t.players[0]);
    }
    let e = &db.events.list[0];
    assert_eq!(e.status(), "ended");
    assert_eq!(e.ranked()[0].0, first.clubs[0]);
}

#[test]
fn singles_round_trip_with_an_explicit_team_size() {
    let mut record = serde_json::to_value(event(4, "league")).unwrap();
    let loaded: Event = serde_json::from_value(record.clone()).unwrap();
    record.as_object_mut().unwrap().remove("team_size");
    assert!(serde_json::from_value::<Event>(record).is_err());
    assert_eq!(loaded.team_size, 1);
    assert_eq!(loaded.pairs().len(), 2);
}

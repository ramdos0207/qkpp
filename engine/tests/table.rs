//! Standard tables are driven only by the event engine. Their score sheet is
//! rebuilt from committed frames, and the Wasm bot works for any preset.
use qk_engine::{
    events::{bot::Policy, Bundle, Input, Table},
    Field, Game, Settings,
};

fn names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("席{i}")).collect()
}

fn standard(preset: &str, seed: u64) -> (Settings, Table) {
    let settings = Settings::preset(preset);
    let bundle = Bundle::configured(&settings).unwrap();
    (
        settings,
        Table::new(bundle, names(2), seed, Some(0)).unwrap(),
    )
}

/// Let bots play `limit` operations without relying on timeouts.
fn bots(t: &mut Table, limit: usize) {
    for n in 0..limit {
        if t.finished() {
            return;
        }
        let seat = t.turn();
        match t.sandbox().bot_turn(seat, 3, n as u64, &Policy::Auto) {
            Ok((input, _)) => t.act(seat, t.revision(), input, 0).unwrap(),
            Err(e) => panic!("unexpected timeout at {n}: {e}"),
        }
    }
}

fn own_cards(t: &Table, seat: usize, index: usize) -> Vec<String> {
    let view = if index == t.revision() {
        t.view(Some(seat), Default::default()).unwrap()
    } else {
        t.replay(Some(seat), index).unwrap()
    };
    let mut cards: Vec<String> = view["hands"][seat]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["card"].as_str().unwrap().to_owned())
        .collect();
    cards.sort();
    cards
}

#[test]
fn the_score_sheet_matches_every_committed_frame() {
    for preset in ["standard", "classic"] {
        let (settings, mut t) = standard(preset, 7);
        bots(&mut t, 24);
        if !t.finished() {
            t.leave(1).unwrap();
        }
        assert!(t.finished());
        let g = t.record(settings).unwrap();
        assert!(g.finished());
        assert_eq!(g.log.len(), t.revision());
        let mut rank = g.rank.clone();
        rank.sort();
        assert_eq!(rank, [0, 1]);
        // Replaying the score sheet from its opening reproduces each frame.
        for index in (0..t.revision()).step_by(5) {
            let at = g.branch(index).unwrap();
            for (seat, hand) in at.hands.iter().enumerate() {
                let mut hand = hand.clone();
                hand.sort();
                assert_eq!(hand, own_cards(&t, seat, index), "{preset} {index}");
            }
        }
    }
}

#[test]
fn a_branch_continues_the_same_deal_from_an_earlier_frame() {
    let (settings, mut t) = standard("standard", 11);
    bots(&mut t, 12);
    if !t.finished() {
        t.leave(0).unwrap();
    }
    let index = 4;
    let mut b = t.branch(index).unwrap();
    assert_eq!(b.revision(), index);
    assert!(!b.finished());
    assert_eq!(b.record(settings.clone()).unwrap().log.len(), index);
    for seat in 0..2 {
        assert_eq!(own_cards(&b, seat, index), own_cards(&t, seat, index));
    }
    assert!(t.branch(t.revision()).is_err());
    bots(&mut b, 4);
    assert_eq!(b.record(settings).unwrap().log.len(), b.revision());
}

#[test]
fn a_practice_position_keeps_its_field_and_declared_jokers() {
    let settings = Settings::preset("standard");
    let field = Field {
        seat: 1,
        cards: vec!["X".into(), "3s".into()],
        jokers: vec![1],
        value: String::new(),
        stair: false,
    };
    let g = Game::position(
        settings.clone(),
        vec![vec!["Kh".into(), "7d".into()], vec!["2c".into()]],
        vec![],
        Some(field),
        0,
        false,
    )
    .unwrap();
    let t = Table::practice(&g, names(2)).unwrap();
    let rebuilt = t.record(settings).unwrap();
    assert_eq!(rebuilt.field.as_ref().unwrap().value, "13");
    assert_eq!(rebuilt.field.as_ref().unwrap().jokers, [1]);
    assert_eq!(rebuilt.hands, g.hands);
}

#[test]
fn the_wasm_bot_finishes_standard_and_custom_presets() {
    let (_, mut classic) = standard("classic", 3);
    bots(&mut classic, 400);
    assert!(classic.finished());
    let doubt = Bundle::builtin("doubt").unwrap();
    let mut t = Table::new(doubt, names(2), 5, Some(0)).unwrap();
    bots(&mut t, 300);
    assert!(t.finished());
    // A bot only acts on its own turn.
    let (_, fresh) = standard("standard", 3);
    assert!(fresh.sandbox().bot_turn(1, 3, 0, &Policy::Auto).is_err());
}

#[test]
fn doubt_replay_keeps_the_claim_after_collecting_a_bluff() {
    let mut t = Table::new(Bundle::builtin("doubt").unwrap(), names(2), 5, Some(0)).unwrap();
    let view = t.view(Some(0), Input::default()).unwrap();
    let bluff = view["hands"][0]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| !c["card"].as_str().unwrap().starts_with('A'))
        .unwrap();
    let play = serde_json::json!({"id":"play","cards":{"cards":[bluff["id"]]}});
    t.act(0, 0, serde_json::from_value(play).unwrap(), 0)
        .unwrap();
    let hidden = t.view(None, Input::default()).unwrap();
    let mut shown = t.spectator_with_hands().unwrap();
    for hand in shown["hands"].as_array().unwrap() {
        for card in hand.as_array().unwrap() {
            assert_ne!(card["card"], "?");
            assert!(card["id"].is_null());
        }
    }
    // The bluff, notation, displays and all other zones remain identical.
    assert_eq!(shown["field"][0]["cards"][0], "?");
    shown["hands"] = hidden["hands"].clone();
    assert_eq!(shown, hidden);
    assert_eq!(t.view(None, Input::default()).unwrap(), hidden);
    t.act(
        1,
        1,
        Input {
            id: "doubt".into(),
            ..Default::default()
        },
        0,
    )
    .unwrap();
    t.timeup(0).unwrap();
    t.leave(0).unwrap();
    assert_eq!(t.replay(None, 1).unwrap()["field"][0]["cards"][0], "?");
    let open = t.replay(None, 2).unwrap();
    assert_eq!(open["field"][0]["cards"][0], bluff["card"]);
    assert_eq!(open["displays"][0]["value"], "A");
    let next = t.replay(None, 3).unwrap();
    assert_eq!(next["turn"], 1);
    assert_eq!(next["displays"][0]["value"], "2");
    let mut branch = t.branch(2).unwrap();
    branch.timeup(0).unwrap();
    assert_eq!(
        branch.view(None, Input::default()).unwrap()["displays"],
        next["displays"]
    );
}

#[test]
fn doubt_bots_finish_after_the_human_leaves_without_timeouts() {
    let mut t = Table::new(Bundle::builtin("doubt").unwrap(), names(3), 2, Some(0)).unwrap();
    t.leave(0).unwrap();
    for seed in 0..200 {
        if t.finished() {
            break;
        }
        let seat = t.turn();
        let (input, _) = t
            .bot_turn_in_room(seat, 3, seed, &Policy::Auto, true)
            .unwrap();
        if t.play_count() >= 52 {
            assert_ne!(input.id, "doubt");
        }
        t.act(seat, t.revision(), input, 0).unwrap();
    }
    assert!(t.finished());
    assert_eq!(t.ranks()[0], 3);
    assert!(t.play_count() >= 52);
    // In a mixed room, a bot can still challenge this last card.
    let mut check = t.branch(t.revision() - 1).unwrap();
    assert_eq!(
        check
            .bot_turn(check.turn(), 3, 0, &Policy::Auto)
            .unwrap()
            .0
            .id,
        "doubt"
    );
}

#[test]
fn only_the_introductory_bot_lets_a_certain_bluff_pass_after_52_plays() {
    let mut t = Table::new(Bundle::builtin("doubt").unwrap(), names(2), 4, Some(0)).unwrap();
    for step in 0..114 {
        let seat = t.turn();
        let (input, _) = t
            .bot_turn_in_room(seat, 3, 4 * 1051 + step, &Policy::Auto, true)
            .unwrap();
        t.act(seat, t.revision(), input, 0).unwrap();
    }
    let seat = t.turn();
    assert!(t.play_count() >= 52);
    let view = t.view(Some(seat), Input::default()).unwrap();
    assert!(view["displays"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "claim" && d["value"] == "4"));
    assert!(view["hands"][1 - seat].as_array().unwrap().len() > 1);
    assert_eq!(
        own_cards(&t, seat, t.revision())
            .iter()
            .filter(|s| s.starts_with('4'))
            .count(),
        4
    );
    for bots_only in [true, false] {
        for level in 1..=5 {
            let (input, _) = t
                .bot_turn_in_room(seat, level, 57, &Policy::Auto, bots_only)
                .unwrap();
            assert_eq!(input.id, if level == 1 { "pass" } else { "doubt" });
        }
    }
}

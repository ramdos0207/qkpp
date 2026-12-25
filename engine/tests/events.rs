use base64::{engine::general_purpose::STANDARD, Engine as _};
use qk_engine::events::{bot::Policy, Bundle, Input, Table};
use serde_json::json;

// Minimal Wasm fixture using the same length-prefixed UTF-16 ABI as sdk.as.
// No Node installation or generated rule files are needed for cargo test.
fn table() -> Table {
    table_with_second_rank(2)
}

#[test]
fn settings_pin_the_packaged_rules_for_saved_positions() {
    use qk_engine::Settings;
    for id in Settings::preset_ids() {
        let settings = Settings::preset(id);
        let mut data = json!(settings);
        assert_eq!(data["presetVersion"], "v1");
        let saved: Settings = serde_json::from_value(data.clone()).unwrap();
        assert!(Bundle::configured(&saved).unwrap() == Bundle::builtin(id).unwrap());
        data["presetVersion"] = json!("v2");
        assert!(serde_json::from_value::<Settings>(data).is_err());
    }
}

#[test]
fn saved_tables_require_a_known_format_and_one_rule_sdk_marker() {
    let mut data = json!(table());
    assert_eq!(data["format"], "QK++/table/1");
    data["format"] = json!("QK++/table/2");
    assert!(serde_json::from_value::<Table>(data.clone()).is_err());
    data.as_object_mut().unwrap().remove("format");
    assert!(serde_json::from_value::<Table>(data).is_err());

    let saved = json!(table());
    for marker in [
        "",
        r#"(@custom "qk.bot.sdk" "\01")"#,
        r#"(@custom "qk.rule.sdk" "\02")"#,
        r#"(@custom "qk.rule.sdk" "\01\00")"#,
        r#"(@custom "qk.rule.sdk" "\01") (@custom "qk.rule.sdk" "\01")"#,
    ] {
        let mut data = saved.clone();
        data["bundle"]["wasm"] = STANDARD
            .encode(wat::parse_str(format!("(module {marker})")).unwrap())
            .into();
        let bundle: Bundle = serde_json::from_value(data["bundle"].clone()).unwrap();
        assert!(bundle.validate().unwrap_err().contains("SDK"));
        let mut restored: Table = serde_json::from_value(data).unwrap();
        assert!(restored.restore().unwrap_err().contains("SDK"));
    }
}

fn table_with_second_rank(rank: usize) -> Table {
    table_with_play(rank, "", "")
}

fn table_with_play(rank: usize, data: &str, after_move: &str) -> Table {
    let wasm = wat::parse_str(format!(
        r#"(module (@custom "qk.rule.sdk" "\01")
        (import "events" "call" (func $call (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "\08\00\00\00c\00a\00r\00d\00")
        (data (i32.const 16) "\08\00\00\00m\00o\00v\00e\00")
        (data (i32.const 32) "\0c\00\00\00a\00c\00c\00e\00p\00t\00")
        (data (i32.const 48) "\0c\00\00\00f\00i\00n\00i\00s\00h\00")
        {data}
        (func $move (param $from i32) (param $to i32)
            i32.const 20
            i32.const 4 local.get $from i32.const 0 i32.const 0 call $call
            local.get $to i32.const 0 call $call drop)
        (func (export "onStart_0") (param i32) (result i32)
            i32.const -1 i32.const -3 call $move
            i32.const -1 i32.const 0 call $move
            i32.const -1 i32.const 1 call $move
            i32.const 0)
        (func (export "onPlay_0") (param i32) (result i32)
            local.get 0 i32.const -3 call $move
            {after_move}
            i32.const 36 i32.const 68 i32.const 0 i32.const 0 call $call)
        (func (export "onResolve_0") (param i32) (result i32)
            local.get 0 if
                i32.const 52 i32.const 0 i32.const 1 i32.const 0 call $call drop
                i32.const 52 i32.const 1 i32.const {rank} i32.const 0 call $call drop
            end
            i32.const 0))"#,
    ))
    .unwrap();
    let bundle = Bundle {
        preset: json!({
            "name":"test", "rules":[{"id":"game","rule":"test","version":"1"}],
            "events":{"onStart":["game"],"onPlay":["game"],"onResolve":["game"]},
            "actions":[{"id":"play","type":"button"}]
        }),
        wasm: STANDARD.encode(wasm),
        on_play_slots: vec![],
    };
    Table::new(bundle, vec!["A".into(), "B".into()], 57, Some(0)).unwrap()
}

fn play_with_calls(op: &str, x: &str, y: &str, repeats: usize) -> Result<(), String> {
    fn string(s: &str) -> String {
        let bytes = s.encode_utf16().flat_map(u16::to_le_bytes);
        ((s.encode_utf16().count() * 2) as u32)
            .to_le_bytes()
            .into_iter()
            .chain(bytes)
            .map(|b| format!("\\{b:02x}"))
            .collect()
    }
    let data = format!(
        r#"(data (i32.const 128) "{}")
           (data (i32.const 256) "{}")
           (data (i32.const 1536) "{}")"#,
        string(op),
        string(x),
        string(y)
    );
    let b = if op == "pow" {
        y.parse().unwrap()
    } else {
        1540
    };
    let calls = format!(
        "i32.const {repeats} local.set 0
         loop
            i32.const 132 i32.const 260 i32.const {b} i32.const 0 call $call drop
            local.get 0 i32.const 1 i32.sub local.tee 0 br_if 0
         end"
    );
    let mut table = table_with_play(2, &data, &calls);
    let view = table.view(Some(0), Input::default()).unwrap();
    let card = &view["hands"][0][0]["id"];
    let input = serde_json::from_value(json!({"id":"play","cards":{"cards":[card]}})).unwrap();
    let before = json!(table);
    let result = table.act(0, 0, input, 0);
    if let Err(err) = &result {
        assert!(err.contains("処理量"), "{err}");
        assert_eq!(json!(table), before);
    }
    result
}

#[test]
fn gcd_charges_each_remainder_and_exhaustion_rolls_back_the_move() {
    use num_bigint::BigUint;
    let (mut a, mut b) = (BigUint::from(1u32), BigUint::from(1u32));
    for _ in 0..2001 {
        (a, b) = (&a + &b, a);
    }
    let (a, b) = (a.to_string(), b.to_string());
    assert_eq!(a.len(), b.len());
    // Equal operands take just one remainder. Consecutive Fibonacci numbers
    // of the same size fit once, but repeated division exhausts the callback.
    play_with_calls("gcd", &a, &a, 40).unwrap();
    play_with_calls("gcd", &a, &b, 1).unwrap();
    let error = play_with_calls("gcd", &a, &b, 40).unwrap_err();
    assert!(
        error.contains("game.onPlay") && error.contains("300万fuel"),
        "{error}"
    );
}

#[test]
fn rule_fuel_distinguishes_a_callback_from_the_whole_operation() {
    for (count, limit) in [(1, "300万fuel"), (32, "1600万fuel")] {
        let mut bundle = json!(table())["bundle"].clone();
        bundle["preset"]["events"]["onStart"] = json!(vec!["game"; count]);
        let callbacks = (0..count)
            .map(|i| {
                let iterations = if count == 1 { 10_000_000 } else { 500_000 };
                format!(
                    r#"(func (export "onStart_{i}") (param i32) (result i32)
                i32.const {iterations} local.set 0
                loop local.get 0 i32.const 1 i32.sub local.tee 0 br_if 0 end
                i32.const 0)"#
                )
            })
            .collect::<String>();
        let wasm = wat::parse_str(format!(
            r#"(module (@custom "qk.rule.sdk" "\01") {callbacks})"#
        ))
        .unwrap();
        bundle["wasm"] = json!(STANDARD.encode(wasm));
        let err = Table::new(
            serde_json::from_value(bundle).unwrap(),
            vec!["A".into(), "B".into()],
            57,
            Some(0),
        )
        .err()
        .unwrap();
        assert!(err.contains("game.onStart") && err.contains(limit), "{err}");
    }
}

#[test]
fn trial_fuel_follows_replay_eviction_and_new_branches() {
    let mut trial = qk_engine::Trial::default();
    let bundle = Bundle::builtin("standard").unwrap();
    trial
        .execute(json!({"op":"events.start","bundle":bundle}))
        .unwrap();
    let mut moves = vec![];
    for _ in 0..66 {
        let mut view = trial.execute(json!({"op":"events.timeout"})).unwrap();
        moves.push(view["fuel"].take());
    }
    for i in (1..65).rev() {
        let view = trial.execute(json!({"op":"events.undo"})).unwrap();
        assert_eq!(view["fuel"], moves[i]);
    }
    assert!(trial.execute(json!({"op":"events.undo"})).is_err());
    let view = trial.execute(json!({"op":"events.redo"})).unwrap();
    assert_eq!(view["fuel"], moves[2]);
    let branch = trial
        .execute(json!({"op":"events.bot","revision":3,"batch":true}))
        .unwrap();
    assert!(branch.get("fuel").is_none());
    let view = trial.execute(json!({"op":"events.view"})).unwrap();
    assert_eq!(view["undo"], false);
    assert_eq!(view["redo"], false);
    assert!(view["fuel"]["bot"]["used"].as_u64().unwrap() > 0);
}

#[test]
fn arithmetic_fuel_scales_with_prime_size_and_power_growth() {
    // Below the separate limit of 128 primality checks in either case.
    play_with_calls("prime", "17", "", 10).unwrap();
    let large = "9".repeat(250);
    play_with_calls("prime", &large, "", 1).unwrap();
    assert!(play_with_calls("prime", &large, "", 10).is_err());
    play_with_calls("pow", "2", "0", 1000).unwrap();
    play_with_calls("pow", "2", "1000", 1).unwrap();
    assert!(play_with_calls("pow", "2", "1000", 1000).is_err());
}

#[test]
fn long_strings_and_deck_shuffles_cost_more_than_simple_calls() {
    play_with_calls("emit", "x", "", 6000).unwrap();
    assert!(play_with_calls("emit", &"x".repeat(512), "", 6000).is_err());
    play_with_calls("shuffle", "", "", 1).unwrap();
    assert!(play_with_calls("shuffle", "", "", 6000).is_err());
}

#[test]
fn estimates_follow_the_rules_ranking_including_shared_first_place() {
    let mut table = table_with_second_rank(1);
    for seat in 0..2 {
        let view = table.view(Some(seat), Input::default()).unwrap();
        let card = &view["hands"][seat][0]["id"];
        let input = serde_json::from_value(json!({"id":"play","cards":{"cards":[card]}})).unwrap();
        table.act(seat, seat, input, 0).unwrap();
    }
    assert_eq!(table.ranks(), &[1, 1]);
    let rates = table.win_estimates(&Policy::Auto, 3).unwrap();
    assert!(!rates.estimate.contains("概算"));
    assert_eq!(rates.history[2], [50., 50.]);
}

#[test]
fn seeded_moves_and_saved_snapshots_agree_after_restart() {
    let mut a = table();
    let mut b = table();
    let mut views = vec![];
    for seat in 0..2 {
        let view = a.view(Some(seat), Input::default()).unwrap();
        assert_eq!(view, b.view(Some(seat), Input::default()).unwrap());
        assert_eq!(view["field"].as_array().unwrap().len(), seat + 1);
        assert!(view["field"][0]["seat"].is_null());
        assert!(a.replay(None, 0).is_err());
        views.push(view.clone());
        let card = &view["hands"][seat][0]["id"];
        let input: Input =
            serde_json::from_value(json!({"id":"play","cards":{"cards":[card]}})).unwrap();
        for game in [&mut a, &mut b] {
            assert!(game.act(1 - seat, seat, input.clone(), 0).is_err());
            game.act(seat, seat, input.clone(), 42).unwrap();
        }
        b = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        b.restore().unwrap();
    }
    assert_eq!(b.ranks(), &[1, 2]);
    for (i, mut view) in views.into_iter().enumerate() {
        view["actions"] = json!([]);
        assert_eq!(b.replay(Some(i), i).unwrap(), view);
        assert_eq!(b.replay(None, i).unwrap()["hands"][i][0]["card"], "?");
    }
    assert!(b.replay(None, 3).is_err());
    // These saved rules wait until both players have played. Rebuilding a
    // variation under today's rules would end the game on the first play.
    let record = b.record(qk_engine::Settings::default()).unwrap();
    let mut prior = record.branch(1).unwrap();
    assert!(prior.hands[0].is_empty());
    assert!(!prior.finished());
    prior.act(1, record.log[1].action.clone()).unwrap();
    assert_eq!(prior.rank, record.rank);
}

#[test]
fn packaged_games_project_the_committed_events_and_restart() {
    use qk_engine::{Action, Settings};
    for id in ["standard", "beginner", "composite", "semiprime", "classic"] {
        let settings = Settings::preset(id);
        let mut table = Table::new(
            Bundle::configured(&settings).unwrap(),
            (0..4).map(|i| i.to_string()).collect(),
            57,
            Some(0),
        )
        .unwrap();
        let mut board = table.record(settings.clone()).unwrap();
        let actor = table.turn();
        let action = if id == "classic" {
            assert!(board.hands[actor].contains(&"3d".to_string()));
            Action::Play {
                cards: vec!["3d".into()],
                factors: vec![],
                jokers: vec![],
            }
        } else {
            assert_eq!(board.hands[actor].len(), 11);
            Action::Draw
        };
        let input = table.action_input(actor, action).unwrap();
        table.act(actor, 0, input, 0).unwrap();
        board = table.record(settings.clone()).unwrap();
        assert_eq!(board.turn, table.turn());
        if id == "classic" {
            assert_eq!(board.field.as_ref().unwrap().cards, ["3d"]);
        } else {
            assert_eq!(board.hands[actor].len(), 12);
            assert!(board.drew);
            assert!(table
                .act(
                    actor,
                    1,
                    table.action_input(actor, Action::Draw).unwrap(),
                    0
                )
                .is_err());
        }
        for seat in 0..3 {
            table.leave(seat).unwrap();
            board = table.record(settings.clone()).unwrap();
        }
        assert_eq!(board.rank, vec![3, 2, 1, 0]);
        assert_eq!(table.ranks(), [4, 3, 2, 1]);
        table.rematch(58, None).unwrap();
        assert_eq!(table.revision(), 0);
    }
}

#[test]
fn standard_keys_keep_distinct_jokers_and_commit_the_same_cut_and_foul_as_the_log() {
    use qk_engine::{Action, Settings};
    let mut settings = Settings::preset("standard");
    settings.deck = "12*X".into();
    settings.jokers = 12;
    settings.hand_size = 4;
    let mut table = Table::new(
        Bundle::configured(&settings).unwrap(),
        vec!["A".into(), "B".into()],
        57,
        Some(0),
    )
    .unwrap();
    let mut board = table.record(settings.clone()).unwrap();
    for (index, jokers) in [vec![5, 7], vec![9, 9]].into_iter().enumerate() {
        let action = Action::Play {
            cards: vec!["X".into(), "X".into()],
            jokers,
            factors: vec![],
        };
        let input = table.action_input(0, action).unwrap();
        assert_eq!(input.declarations.len(), 2);
        table.act(0, index, input, 0).unwrap();
        board = table.record(settings.clone()).unwrap();
        assert_eq!(board.turn, table.turn());
        assert_eq!(board.hands[0].len(), 2 + index * 2);
    }
    assert_eq!(board.log[0].value, "57");
    assert!(board.log[0].clear);
    assert_eq!(board.log[1].value, "99");
    assert!(board.log[1].penalty);
    assert_eq!(board.log[1].drawn.len(), 2);
    assert_eq!(board.turn, 1);
    table.leave(1).unwrap();
    assert_eq!(
        table.declarations().collect::<Vec<_>>(),
        [(0, 1, "57".into(), "XX".into())]
    );
}

#[test]
fn official_single_card_plays_agree_with_the_hand_composer_and_analysis() {
    use qk_engine::{Action, Settings};
    for id in ["standard", "beginner", "composite", "semiprime", "classic"] {
        let settings = Settings::preset(id);
        let start = Table::new(
            Bundle::configured(&settings).unwrap(),
            vec!["A".into(), "B".into(), "C".into()],
            1729,
            Some(0),
        )
        .unwrap();
        let seat = start.turn();
        let opening = start.record(settings.clone()).unwrap();
        for card in &opening.hands[seat] {
            let mut table = start.clone();
            let mut board;
            let mut analysis = opening.clone();
            for action in [
                Action::Play {
                    cards: vec![card.clone()],
                    jokers: vec![],
                    factors: vec![],
                },
                Action::Pass,
                Action::Pass,
            ] {
                let turn = table.turn();
                let input = table.action_input(turn, action.clone()).unwrap();
                table.act(turn, table.revision(), input, 0).unwrap();
                board = table.record(settings.clone()).unwrap();
                analysis.act(turn, action).unwrap();
                assert_eq!(board.turn, analysis.turn, "{id} {card}");
                assert_eq!(board.field, analysis.field, "{id} {card}");
                assert_eq!(board.hands, analysis.hands, "{id} {card}");
                assert_eq!(board.discard, analysis.discard, "{id} {card}");
                assert_eq!(
                    board.log.last().unwrap().penalty,
                    analysis.log.last().unwrap().penalty,
                    "{id} {card}"
                );
            }
        }
    }
}

#[test]
fn disabled_on_play_rules_stay_disabled_across_reload() {
    use qk_engine::{Action, Game, Settings};
    let settings = Settings {
        cut57: false,
        ..Settings::default()
    };
    let game = Game::position(
        settings.clone(),
        vec![
            vec!["5s".into(), "7s".into(), "3s".into()],
            vec!["2s".into()],
        ],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let table = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
    let mut restored: Table = serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
    restored.restore().unwrap();
    restored
        .play_action(
            0,
            Action::Play {
                cards: vec!["5s".into(), "7s".into()],
                jokers: vec![],
                factors: vec![],
            },
        )
        .unwrap();
    let record = restored.record(settings).unwrap();
    assert!(record.log[0].penalty);
}

#[test]
fn third_solo_joker_disqualifies_even_on_the_last_card_in_all_numbers_games() {
    use qk_engine::{Action, Game, Settings};
    let joker = Action::Play {
        cards: vec!["X".into()],
        jokers: vec![],
        factors: vec![],
    };
    for preset in ["standard", "beginner", "composite", "semiprime"] {
        let settings = Settings::preset(preset);
        let mut game = Game::position(
            settings.clone(),
            vec![vec!["X".into(); 3], vec!["2".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        let mut table = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
        for count in 1..=2 {
            table.play_action(0, joker.clone()).unwrap();
            game.act(0, joker.clone()).unwrap();
            let view = table.view(Some(0), Input::default()).unwrap();
            assert_eq!(view["turn"], 0);
            assert_eq!(
                view["displays"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|d| d["id"] == "jokerWarning"),
                count == 2
            );
            assert_eq!(game.view(Some(0), 0).single_jokers, count);
            assert!(!table.finished());
        }
        let mut saved: Table =
            serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
        saved.restore().unwrap();
        for level in 1..=5 {
            let (suggestion, _) = saved
                .sandbox()
                .bot_turn(0, level, 57, &Policy::Auto)
                .unwrap();
            assert_ne!(suggestion.id, "play", "{preset} level {level}");
        }
        saved.play_action(0, joker.clone()).unwrap();
        game.act(0, joker.clone()).unwrap();
        let result = saved.view(None, Input::default()).unwrap();
        assert_eq!(result["ranks"], json!([2, 1]), "{preset}");
        assert_eq!(result["players"][0]["left"], false);
        assert_eq!(result["log"][2]["text"], "X");
        assert!(result["displays"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == "jokerOut" && d["seat"] == 0));
        assert!(saved.left().is_empty());
        for g in [game, saved.record(settings).unwrap()] {
            assert_eq!(g.rank, [1, 0]);
            assert!(g.left.is_empty());
            assert!(g.log[2].disqualified && g.log[2].clear && !g.log[2].out && !g.log[2].penalty);
            assert_eq!(g.discard, vec!["X"; 3]);
            assert!(g.hands[0].is_empty());
            let mut branch = g.branch(2).unwrap();
            branch.act(0, joker.clone()).unwrap();
            assert_eq!(branch.rank, [1, 0]);
        }
        let mut branch = saved.branch(2).unwrap();
        branch.play_action(0, Action::Pass).unwrap();
        branch.play_action(1, Action::Pass).unwrap();
        branch.play_action(0, joker.clone()).unwrap();
        assert_eq!(
            branch.view(None, Input::default()).unwrap()["ranks"],
            json!([1, 2])
        );
    }
}

#[test]
fn exponent_towers_keep_card_order_declarations_and_replay() {
    use qk_engine::{Action, Game, Settings};
    for (lhs, exponents, jokers, text, valid) in [
        ("256", "23", vec![], "256=2^2^3", true),
        ("256", "XX", vec![2, 3], "256=2^X^X|X=2|X=3", true),
        ("65536", "222", vec![], "65536=2^2^2^2", true),
        ("64", "23", vec![], "64=2^2^3", false),
        ("4", "2A", vec![], "4=2^2^A", false),
        ("4", "2KK", vec![], "4=2^2^K^K", false),
    ] {
        let settings = Settings::default();
        let cards = |s: &str| s.chars().map(|c| c.to_string()).collect::<Vec<_>>();
        let rhs = cards(&format!("2{exponents}"));
        let game = Game::position(
            settings.clone(),
            vec![cards(&format!("{lhs}2{exponents}9")), cards("KJ")],
            cards("A23456789"),
            None,
            0,
            false,
        )
        .unwrap();
        let mut table = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
        let action: Action = serde_json::from_value(json!({
            "type": "play", "cards": cards(lhs), "jokers": jokers,
            "factors": [{"cards": ["2"], "exponent": [rhs[1]],
                "tower": rhs[2..].chunks(1).collect::<Vec<_>>()}],
        }))
        .unwrap();
        assert_eq!(action.notation(), text);
        let mut input = table.action_input(0, action.clone()).unwrap();
        let first = input.cards.remove("factors.0.exponent").unwrap();
        assert!(table.act(0, 0, input.clone(), 0).is_err());
        input.cards.insert("factors.0.exponent".into(), first);
        table.act(0, 0, input, 0).unwrap();
        let mut saved: Table =
            serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
        saved.restore().unwrap();
        let board = saved.record(settings).unwrap();
        assert_eq!(board.log[0].action, action);
        assert_eq!(board.log[0].penalty, !valid, "{text}");
        if valid {
            assert_eq!(board.field.unwrap().cards, cards(lhs));
            assert_eq!(board.hands[0], ["9"]);
            assert_eq!(board.discard, rhs);
            assert_eq!(
                board.log[0].declared_factors(10),
                [("2".into(), "2".into())]
            );
            assert_eq!(
                saved.view(None, Input::default()).unwrap()["log"][0]["text"],
                text
            );
        } else {
            assert!(board.field.is_none());
            assert_eq!(board.log[0].drawn.len(), lhs.len() + rhs.len());
        }
    }
}

#[test]
fn turn_summary_tracks_fields_through_draws_cuts_fouls_and_passes() {
    use qk_engine::{Action, Game, Settings};
    let cards = |names: &[&str]| names.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    let game = Game::position(
        Settings::default(),
        vec![
            cards(&["5s", "7s", "X", "4s", "2s", "3s", "Jh", "Qh", "Kh", "6h"]),
            cards(&["2c", "3c", "5c", "7c", "Jc", "9d"]),
        ],
        cards(&["9h", "8h", "Td"]),
        None,
        0,
        false,
    )
    .unwrap();
    let mut table = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
    let play = |names: &[&str]| Action::Play {
        cards: cards(names),
        factors: vec![],
        jokers: vec![],
    };
    for (seat, action) in [
        (0, play(&["5s", "7s"])),
        (0, play(&["X"])),
        (0, play(&["4s"])),
        (1, Action::Draw),
        (1, play(&["2c", "3c"])),
        (0, play(&["3s", "Jh"])), // 311
        (1, Action::Pass),
        (0, play(&["2s"])),
        (1, Action::Pass),
        (0, play(&["Qh", "Kh"])),
        (1, Action::Timeout),
        (0, Action::Pass),
        (1, play(&["5c"])),
        (0, Action::Leave),
    ] {
        table.play_action(seat, action).unwrap();
    }
    let saved: Table = serde_json::from_value(json!(table)).unwrap();
    assert_eq!(
        json!(saved.turn_summary(3)),
        json!({
            "turns": 12,
            "fields": [{"cards":2,"turns":2},{"cards":1,"turns":1},{"cards":2,"turns":1}],
            "moreFields": true
        })
    );
    assert!(!saved.turn_summary(4).more_fields);
}

#[test]
fn a_bad_equation_is_logged_without_revealing_returned_cards_or_penalty_draws() {
    use qk_engine::{Action, Factor, Game, Settings};
    let cards = |names: &[&str]| names.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    let game = Game::position(
        Settings::default(),
        vec![cards(&["4s", "2h", "2c", "3c", "9s"]), cards(&["Kd", "Jh"])],
        cards(&["2d", "Kh", "X"]),
        None,
        0,
        false,
    )
    .unwrap();
    let mut t = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
    let equation = |exponent: &str| Action::Play {
        cards: cards(&["4s"]),
        jokers: vec![],
        factors: vec![Factor {
            cards: cards(&["2h"]),
            exponent: cards(&[exponent]),
            ..Default::default()
        }],
    };
    t.play_action(0, equation("3c")).unwrap();
    let shown = |v: &serde_json::Value| {
        v["hands"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["card"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let masked = cards(&["?"; 8]);
    for viewer in [Some(1), None] {
        let v = t.view(viewer, Input::default()).unwrap();
        assert_eq!(v["log"][0]["text"], "4=2^3,P(???)");
        assert_eq!(shown(&v), masked);
        assert!(v["hands"][0]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["id"].is_null()));
    }
    assert_eq!(
        t.view(Some(0), Input::default()).unwrap()["log"][0]["text"],
        "4=2^3,P(2KX)"
    );
    let g = t.record(Settings::default()).unwrap();
    assert_eq!(g.bot_position().hands[0], masked);
    let review = g.review(1);
    assert_eq!(review.visible_seats, [1]);
    assert!(review.visible_hands.is_none());
    t.play_action(1, Action::Pass).unwrap();
    t.play_action(
        0,
        Action::Play {
            cards: cards(&["2c"]),
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert_eq!(
        shown(&t.view(None, Input::default()).unwrap()),
        cards(&["?"; 7])
    );
    t.play_action(1, Action::Pass).unwrap();
    t.play_action(0, equation("2d")).unwrap();
    assert_eq!(
        json!(t.turn_summary(3).fields),
        json!([
            {"cards":1,"turns":1}, {"cards":1,"turns":1}
        ])
    );
    assert_eq!(
        shown(&t.view(None, Input::default()).unwrap()),
        cards(&["?"; 4])
    );
    t.leave(1).unwrap();
    assert_eq!(shown(&t.replay(None, 0).unwrap()), cards(&["?"; 5]));
    assert_eq!(shown(&t.replay(None, 1).unwrap()), masked);
    let branch = t.branch(1).unwrap();
    assert_eq!(
        shown(&branch.view(Some(1), Input::default()).unwrap()),
        masked
    );
}

#[test]
fn numeric_cards_keep_their_identity_across_copies_and_replays() {
    let mut bundle = Bundle::builtin("standard").unwrap();
    let mut cards = json!({"593": 2});
    for rank in "A23456789TJQK".chars() {
        for suit in "shdc".chars() {
            cards[format!("{rank}{suit}")] = json!(0);
        }
    }
    bundle.preset["deck"] = json!({"copies": 2, "jokers": 0, "cards": cards});
    bundle.preset["params"]["handSize"] = json!(2);
    let start = |bundle| Table::new(bundle, vec!["A".into(), "B".into()], 57, Some(0));
    for (key, count) in [
        ("0593", 1),
        ("2147483648", 1),
        ("-1", 1),
        ("593", 17),
        ("593", -1),
    ] {
        let mut invalid = bundle.clone();
        invalid.preset["deck"]["cards"][key] = json!(count);
        assert!(start(invalid).is_err());
    }

    let mut single = bundle.clone();
    single.preset["params"]["handSize"] = json!(1);
    let mut bot = start(single).unwrap();
    let (choice, _) = bot.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
    bot.act(0, 0, choice, 0).unwrap();
    assert_eq!(bot.ranks(), &[1, 2]);

    let mut table = start(bundle.clone()).unwrap();
    let view = table.view(Some(0), Input::default()).unwrap();
    let hand = &view["hands"][0];
    assert_eq!(hand[0]["card"], "593");
    assert_ne!(hand[0]["id"], hand[1]["id"]);
    assert_eq!(view["hands"][1][0]["card"], "?");
    let play: Input =
        serde_json::from_value(json!({"id":"play","cards":{"cards":[hand[1]["id"]]}})).unwrap();
    table.act(0, 0, play.clone(), 0).unwrap();
    let mut restored: Table = serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
    restored.restore().unwrap();
    let mut repeated = start(bundle).unwrap();
    repeated.act(0, 0, play, 0).unwrap();
    let after = restored.view(Some(0), Input::default()).unwrap();
    assert_eq!(after, repeated.view(Some(0), Input::default()).unwrap());
    assert_eq!(after["field"][0]["cards"], json!(["593"]));
    assert_eq!(after["hands"][0][0]["id"], hand[0]["id"]);
    restored.leave(1).unwrap();
    assert_eq!(
        restored.replay(None, 0).unwrap()["hands"][0][0]["card"],
        "?"
    );
}

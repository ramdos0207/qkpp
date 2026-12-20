use base64::{engine::general_purpose::STANDARD, Engine};
use qk_engine::{
    events::{
        bot::{profiles, strategy, Policy},
        Bundle, Table,
    },
    Game, Settings,
};

#[test]
fn each_preset_shares_one_program_across_all_five_levels() {
    assert!(profiles().iter().map(|p| p.level).eq(1..=5));
    for id in [
        "standard",
        "beginner",
        "composite",
        "semiprime",
        "classic",
        "doubt",
        "minimal",
    ] {
        let policy = Policy::Custom(strategy(id).unwrap().to_owned());
        policy.validate().unwrap();
        let mut table = Table::new(
            Bundle::builtin(id).unwrap(),
            vec!["A".into(), "B".into()],
            11,
            Some(0),
        )
        .unwrap();
        for profile in profiles() {
            let level = profile.level;
            let auto = table.bot_turn(0, level, 57, &Policy::Auto).unwrap();
            let custom = table.bot_turn(0, level, 57, &policy).unwrap();
            assert_eq!(
                serde_json::to_value(auto).unwrap(),
                serde_json::to_value(custom).unwrap(),
                "{id} level {level}"
            );
        }
        assert!(table.bot_turn(0, 0, 57, &policy).is_err());
        assert!(table.bot_turn(0, 6, 57, &policy).is_err());
    }
    assert_eq!(strategy("standard"), strategy("beginner"));
    assert!(strategy("unknown").is_none());
}

// Fix the deal and turn seed so changes to each strategy are reproducible.
#[test]
fn the_five_levels_keep_their_openings_and_delays() {
    let settings = Settings::preset("standard");
    let mut table = Table::new(
        Bundle::configured(&settings).unwrap(),
        vec!["1".into(), "2".into()],
        11,
        Some(0),
    )
    .unwrap();
    for (level, wait, main, rows) in [
        (1, 683, vec![10], 0),
        (2, 1165, vec![16, 10, 40, 39], 0),
        (3, 1648, vec![16, 39], 1),
        (4, 1167, vec![], 0),
        (5, 1167, vec![], 0),
    ] {
        let (input, delay) = table.bot_turn(0, level, 11 * 1051, &Policy::Auto).unwrap();
        if main.is_empty() {
            assert_eq!(input.id, "draw");
        } else {
            assert_eq!(input.id, "play");
            assert_eq!(input.cards["cards"], main);
        }
        assert_eq!(input.rows.get("factors").copied().unwrap_or(0), rows);
        assert_eq!(delay, wait);
        table.sandbox().act(0, table.revision(), input, 0).unwrap();
    }
}

#[test]
fn introductory_bots_finish_seeded_games_of_each_preset() {
    for (id, deal, levels) in [
        ("standard", 0, [1, 1]),
        ("beginner", 0, [1, 1]),
        ("semiprime", 0, [1, 1]),
        ("composite", 0, [1, 1]),
        // This deal used to cycle through the deck after playing small products.
        ("composite", 15, [2, 1]),
        ("classic", 0, [1, 1]),
        ("doubt", 0, [1, 1]),
        ("minimal", 0, [1, 1]),
    ] {
        let mut t = Table::new(
            Bundle::builtin(id).unwrap(),
            vec!["A".into(), "B".into()],
            deal,
            Some(0),
        )
        .unwrap();
        while !t.finished() && t.revision() < 512 {
            let seat = t.turn();
            let seed = deal * 1051 + t.revision() as u64;
            let action = t
                .bot_turn_in_room(seat, levels[seat], seed, &Policy::Auto, true)
                .unwrap()
                .0;
            if id == "minimal" {
                assert_eq!(action.cards["cards"].len(), 1);
            } else if id != "doubt" && action.id == "play" {
                assert!(action.cards["cards"].len() <= 4, "{id} deal {deal}");
            }
            t.act(seat, t.revision(), action, 0).unwrap();
        }
        assert!(t.finished(), "{id} deal {deal}");
    }
}

#[test]
fn learners_split_a_five_card_straight_even_when_it_would_win() {
    let game = Game::position(
        Settings::preset("classic"),
        vec![
            ["3s", "4s", "5s", "6s", "7s"].map(String::from).to_vec(),
            vec!["Ks".into()],
        ],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let mut table = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
    for level in 1..=3 {
        let (input, _) = table.bot_turn(0, level, 57, &Policy::Auto).unwrap();
        assert_eq!(input.id, "play");
        assert_eq!(input.cards["cards"].len() == 5, level == 3);
        table.sandbox().act(0, 0, input, 0).unwrap();
    }
}

#[test]
fn bots_take_the_best_remaining_place_after_the_winner_is_out() {
    for (id, first) in [("classic", "3d"), ("semiprime", "4d")] {
        let game = Game::position(
            Settings::preset(id),
            vec![
                vec![first.into()],
                vec!["6s".into()],
                vec!["7h".into(), "9h".into()],
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        let mut t = Table::practice(&game, vec!["a".into(), "b".into(), "c".into()]).unwrap();
        let (opening, _) = t.bot_turn(0, 5, 11, &Policy::Auto).unwrap();
        t.act(0, 0, opening, 0).unwrap();
        assert!(!t.active(0));
        for level in 1..=5 {
            let (input, _) = t.bot_turn(1, level, 57, &Policy::Auto).unwrap();
            assert_eq!(input.id, "play", "{id} level {level}");
            let mut finished = t.sandbox();
            finished.act(1, 1, input, 0).unwrap();
            assert_eq!(finished.ranks(), &[1, 2, 3]);
        }
    }
}

#[test]
fn many_wildcard_matches_still_fit_the_automatic_turn_budget() {
    let mut hand = vec!["X".to_owned(), "X".to_owned()];
    for suit in "sh".chars() {
        hand.extend("A23456789TJQK".chars().map(|rank| format!("{rank}{suit}")));
    }
    let game = Game::position(
        Settings::default(),
        vec![hand, vec!["Ac".into(), "3d".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let mut table = Table::practice(&game, vec!["a".into(), "b".into()]).unwrap();
    let (input, _) = table.bot_turn(0, 5, 57, &Policy::Auto).unwrap();
    assert_eq!(input.id, "play");
    table.act(0, table.revision(), input, 0).unwrap();
}

fn edited(other: &str, stock: &str) -> Table {
    let g = Game::position(
        Settings::default(),
        vec![
            vec!["4s".into(), "7h".into()],
            vec![other.into(), "Ac".into()],
        ],
        vec![stock.into()],
        None,
        0,
        false,
    )
    .unwrap();
    Table::practice(&g, vec!["A".into(), "B".into()]).unwrap()
}

#[test]
fn each_policy_is_independent_of_the_real_hidden_cards() {
    let mut a = edited("Qs", "X");
    let mut b = edited("7c", "4c");
    let visible = a.view(Some(0), Default::default()).unwrap();
    assert_eq!(visible, b.view(Some(0), Default::default()).unwrap());
    for policy in [
        Policy::Auto,
        custom(r#"(module (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#),
    ] {
        let decide = |t: &mut Table| {
            let action = t.bot_turn(0, 3, 57, &policy).unwrap();
            serde_json::to_value(action).unwrap()
        };
        assert_eq!(decide(&mut a), decide(&mut b));
        assert_eq!(a.view(Some(0), Default::default()).unwrap(), visible);
    }
}

fn custom(wat: &str) -> Policy {
    let versioned = wat.replacen("(module", r#"(module (@custom "qk.bot.sdk" "\02")"#, 1);
    Policy::Custom(STANDARD.encode(wat::parse_str(versioned).unwrap()))
}

#[test]
fn obsolete_or_ambiguous_sdks_fail_before_play_but_do_not_block_replays() {
    let mut t = edited("Ks", "Qd");
    let mut saved = serde_json::to_value(&t).unwrap();
    let mut finished = t.sandbox();
    finished.leave(1).unwrap();
    let expected = finished.replay(Some(0), 0).unwrap();
    for marker in [
        "",
        r#"(@custom "qk.bot.sdk" "\01")"#,
        r#"(@custom "qk.bot.sdk" "\02") (@custom "qk.bot.sdk" "\02")"#,
    ] {
        let wat = format!(
            r#"(module {marker} (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#
        );
        let wasm = STANDARD.encode(wat::parse_str(wat).unwrap());
        let policy = Policy::Custom(wasm.clone());
        assert!(policy.validate().unwrap_err().contains("SDK"));
        assert!(t.bot_turn(0, 3, 57, &policy).is_err());
        saved["bundle"]["botWasm"] = wasm.clone().into();
        let mut restored: Table = serde_json::from_value(saved.clone()).unwrap();
        restored.restore().unwrap();
        assert!(restored.bot_turn(0, 3, 57, &Policy::Auto).is_err());

        let mut record = serde_json::to_value(&finished).unwrap();
        record["bundle"]["botWasm"] = wasm.into();
        let mut restored: Table = serde_json::from_value(record).unwrap();
        restored.restore().unwrap();
        assert_eq!(restored.replay(Some(0), 0).unwrap(), expected);
        assert!(restored.rematch(22, None).unwrap_err().contains("SDK"));
        let mut branch = restored.branch(0).unwrap();
        branch.use_builtin_bot("standard").unwrap();
        branch.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
        restored.use_builtin_bot("standard").unwrap();
        restored.rematch(22, Some(0)).unwrap();
        restored.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
    }
}

#[test]
fn user_code_only_gets_the_bot_abi_and_limited_resources() {
    for module in [
        r#"(module (func (export "choose")))"#,
        r#"(module (func (export "generate") (param i32))
            (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
        r#"(module (memory 17) (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
        r#"(module (import "env" "card" (func)) (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
    ] {
        assert!(custom(module).validate().is_err());
    }
    let mut t = edited("Qs", "X");
    for body in [
        "i32.const 999",
        "(loop br 0) unreachable",
        "i32.const 17 memory.grow",
    ] {
        let policy = custom(&format!(
            r#"(module (memory 1)
            (func (export "choose") (param i32 i32) (result i32) {body}))"#
        ));
        policy.validate().unwrap();
        assert!(t.bot_turn(0, 1, 57, &policy).is_err());
        assert_eq!(t.revision(), 0);
    }
    assert!(t.bot_turn(0, 2, 42, &Policy::Auto).is_ok());
}

#[test]
fn retired_bot_queries_are_rejected_even_during_generation() {
    let mut table = edited("Qs", "X");
    for key in [26, 28, 29] {
        let policy = custom(&format!(
            r#"(module
            (import "bot" "query" (func $query (param i32 i32 i32) (result i32)))
            (func (export "generate") (param i32 i32)
                i32.const 27 i32.const 0 i32.const 0 call $query drop
                i32.const {key} i32.const 0 i32.const 0 call $query drop)
            (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#
        ));
        policy.validate().unwrap();
        // Key 29 still starts the book after key 27 has generated form candidates.
        assert_eq!(
            table.bot_turn(0, 3, 57, &policy).is_ok(),
            key == 29,
            "{key}"
        );
    }
}

#[test]
fn only_automatic_seats_use_a_presets_strategy_after_restore() {
    let mut bundle = Bundle::builtin("standard").unwrap();
    let Policy::Custom(wasm) = custom(
        r#"(module
        (import "bot" "query" (func $query (param i32 i32 i32) (result i32)))
        (func (export "choose") (param i32 i32) (result i32)
            i32.const 14 i32.const 4217 i32.const 0 call $query drop
            i32.const 0))"#,
    ) else {
        unreachable!()
    };
    bundle.bot_wasm = Some(wasm);
    let original = Table::new(bundle, vec!["A".into(), "B".into()], 57, Some(0)).unwrap();
    let mut t: Table = serde_json::from_value(serde_json::to_value(original).unwrap()).unwrap();
    assert!(t.uses_custom_bot(&Policy::Auto));
    let (input, delay) = t.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
    assert_eq!(delay, 4217);
    let other =
        custom(r#"(module (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#);
    assert_eq!(t.bot_turn(0, 3, 57, &other).unwrap().1, 750);
    t.act(0, 0, input, 0).unwrap();
}

#[test]
fn an_independent_strategy_plays_identically_on_a_renamed_copy() {
    for id in [
        "standard",
        "beginner",
        "composite",
        "semiprime",
        "classic",
        "doubt",
        "minimal",
    ] {
        let mut bundle = Bundle::builtin(id).unwrap();
        assert!(bundle.preset.get("bot").is_none(), "{id}");
        assert!(bundle.bot_wasm.is_none(), "{id}");
        let new_table = |b| Table::new(b, vec!["A".into(), "B".into()], 11, Some(0)).unwrap();
        let mut original = new_table(bundle.clone());
        bundle.preset["name"] = "コピー".into();
        let mut copy = new_table(bundle);
        copy.use_builtin_bot(id).unwrap();
        assert!(!copy.uses_custom_bot(&Policy::Auto));
        for seed in 0..8 {
            if original.finished() {
                break;
            }
            let seat = original.turn();
            let a = original
                .bot_turn(seat, 3, seed, &Policy::Auto)
                .unwrap_or_else(|err| panic!("{id} {seed}: {err}"));
            let b = copy.bot_turn(seat, 3, seed, &Policy::Auto).unwrap();
            assert_eq!(
                serde_json::to_value(&a).unwrap(),
                serde_json::to_value(&b).unwrap(),
                "{id} {seed}"
            );
            original.act(seat, original.revision(), a.0, 0).unwrap();
            copy.act(seat, copy.revision(), b.0, 0).unwrap();
        }
    }
}

#[test]
fn preset_strategies_find_finishes_from_the_seat_view_alone() {
    for (id, hand) in [
        ("standard", vec!["4s", "7h"]),
        ("beginner", vec!["4s", "7h"]),
        ("composite", vec!["9c", "3h", "3d"]), // 9 = 3 * 3
        ("semiprime", vec!["Qs", "Ah"]),       // QA = 121 = 11 * 11
        ("classic", vec!["3s", "4s", "5s"]),
    ] {
        let game = Game::position(
            Settings::preset(id),
            vec![
                hand.into_iter().map(String::from).collect(),
                vec!["Ks".into()],
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        let mut t = Table::practice(&game, vec!["A".into(), "B".into()]).unwrap();
        let (input, _) = t.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
        assert_eq!(input.id, "play", "{id}");
        if id == "composite" {
            assert_eq!(input.rows["factors"], 2);
        }
        t.act(0, 0, input, 0).unwrap();
        assert_eq!(t.ranks(), &[1, 2], "{id}");
    }
}

#[test]
fn missing_strategy_uses_form_candidates() {
    let mut bundle = Bundle::builtin("minimal").unwrap();
    bundle.bot_wasm = None;
    bundle.preset["name"] = "unrelated".into();
    assert!(serde_json::to_value(&bundle)
        .unwrap()
        .get("botWasm")
        .is_none());
    let mut t = Table::new(bundle, vec!["A".into(), "B".into()], 57, Some(0)).unwrap();
    assert!(!t.has_bot());
    let (input, _) = t.bot_turn(0, 3, 57, &Policy::Auto).unwrap();
    t.act(0, 0, input, 0).unwrap();
}

fn checking() -> Table {
    let mut t = Table::new(
        Bundle::builtin("doubt").unwrap(),
        vec!["A".into(), "B".into()],
        57,
        Some(0),
    )
    .unwrap();
    t.timeup(0).unwrap();
    t
}

#[test]
fn timed_custom_turn_can_resume_generation_choice_and_many_samples() {
    use std::time::{Duration, Instant};
    let p = custom(
        r#"(module
        (import "bot" "query" (func $query (param i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "\1a\00\00\00{\00\22\00i\00d\00\22\00:\00\22\00p\00a\00s\00s\00\22\00}\00")
        (global $n (mut i32) (i32.const 0))
        (func $busy
          (loop $spin
            global.get $n i32.const 1 i32.add global.set $n
            global.get $n i32.const 600000 i32.lt_u br_if $spin))
        (func (export "generate") (param i32 i32)
          call $busy
          i32.const 22 i32.const 4 i32.const 15 call $query drop)
        (func (export "choose") (param i32 i32) (result i32)
          global.get $n i32.const 600000 i32.ne if unreachable end
          i32.const 0 global.set $n call $busy
          i32.const 24 i32.const 0 i32.const 0 call $query i32.eqz if unreachable end
          i32.const 8 i32.const 0 i32.const 0 call $query global.set $n
          (loop $sample
            ;; Start a successful sampleWith and leave its evaluation scope.
            i32.const 23 i32.const 0 i32.const 0 call $query i32.const 1 i32.ne if unreachable end
            i32.const 56 i32.const 0 i32.const 0 call $query drop
            global.get $n i32.const 1 i32.sub global.set $n
            global.get $n br_if $sample)
          i32.const 0))"#,
    );
    p.validate().unwrap();
    let mut t = checking();
    assert!(t.bot_turn(1, 1, 12, &p).is_err());
    let mut turn = t
        .start_custom_bot(1, 12, &p, false, Instant::now() + Duration::from_secs(10))
        .unwrap();
    for i in 0..200 {
        if let Some((input, _)) = turn.step().unwrap_or_else(|e| panic!("slice {i}: {e}")) {
            assert!(i > 15);
            assert_eq!(input.id, "pass");
            assert_eq!(t.revision(), 1);
            t.act(1, 1, input, 0).unwrap();
            return;
        }
    }
    panic!("the suspended function did not make progress")
}

#[test]
fn deadline_uses_the_saved_input_after_the_candidate_is_removed_or_replaced() {
    use std::time::{Duration, Instant};
    let mut table = checking();
    for replacement in ["", "i32.const 27 i32.const 0 i32.const 0 call $query drop"] {
        let policy = custom(&format!(
            r#"(module
            (import "bot" "query" (func $query (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "\1a\00\00\00{{\00\22\00i\00d\00\22\00:\00\22\00p\00a\00s\00s\00\22\00}}\00")
            (func (export "generate") (param i32 i32)
                i32.const 22 i32.const 4 i32.const 0 call $query drop
                i32.const 25 i32.const 0 i32.const 0 call $query drop
                i32.const 43 i32.const 0 i32.const 0 call $query drop
                {replacement})
            (func (export "choose") (param i32 i32) (result i32) (loop br 0) unreachable))"#
        ));
        let deadline = Instant::now() + Duration::from_millis(100);
        let mut turn = table
            .start_custom_bot(1, 12, &policy, false, deadline)
            .unwrap();
        assert!(turn.step().unwrap().is_none());
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        assert_eq!(turn.step().unwrap().unwrap().0.id, "pass");
    }
}

#[test]
fn timed_custom_turn_returns_saved_candidate_only_on_deadline() {
    use std::time::{Duration, Instant};
    let mut t = checking();
    for (body, saved) in [
        (
            "i32.const 25 i32.const 0 i32.const 0 call $query drop (loop br 0) unreachable",
            true,
        ),
        ("(loop br 0) unreachable", false),
    ] {
        let p = custom(&format!(
            r#"(module
            (import "bot" "query" (func $query (param i32 i32 i32) (result i32)))
            (func (export "choose") (param i32 i32) (result i32) {body}))"#
        ));
        let deadline = Instant::now() + Duration::from_millis(100);
        let mut turn = t.start_custom_bot(1, 12, &p, false, deadline).unwrap();
        assert!(turn.step().unwrap().is_none());
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        if saved {
            assert_eq!(turn.step().unwrap().unwrap().0.id, "doubt");
        } else {
            assert!(turn.step().is_err());
        }
        assert_eq!(t.revision(), 1);
    }
}

#[test]
fn custom_estimates_use_the_selected_bot_and_only_public_facts() {
    let mut bundle = Bundle::builtin("minimal").unwrap();
    bundle.preset["name"] = "独自の卓".into();
    bundle.preset["params"]["handSize"] = 3.into();
    let deal = |seed| {
        Table::new(
            bundle.clone(),
            vec!["A".into(), "B".into(), "C".into()],
            seed,
            Some(1),
        )
        .unwrap()
    };
    let mut t = deal(57);
    assert!(!t.has_bot());
    let policy = Policy::Custom(strategy("minimal").unwrap().into());
    let original = serde_json::to_value(&t).unwrap();
    let initial = t.win_estimates(&policy, 3).unwrap();
    assert_eq!(original, serde_json::to_value(&t).unwrap());
    assert_eq!(initial.from, 0);
    assert_eq!(
        initial.history,
        deal(1234).win_estimates(&policy, 3).unwrap().history
    );
    // This strategy always takes first place immediately at level 3.
    assert!(initial.estimate.contains("bot対局32局"));
    assert!(initial.history[0][1] > 80.);
    assert_eq!(initial.history[0][0], initial.history[0][2]);
    assert_ne!(
        initial.history,
        t.win_estimates(&policy, 1).unwrap().history
    );
    assert!(t.win_estimates(&policy, 0).is_err());

    // A strategy that cannot act must never be credited with a win.
    let bad =
        custom(r#"(module (func (export "choose") (param i32 i32) (result i32) i32.const -1))"#);
    let fallback = t.win_estimates(&bad, 3).unwrap();
    assert!(fallback.estimate.contains("概算"));
    assert_ne!(fallback.history, initial.history);
    t.leave(2).unwrap();
    let input = t.bot_turn(1, 3, 1, &policy).unwrap().0;
    t.act(1, 1, input, 0).unwrap();
    let mut saved = serde_json::to_value(&t).unwrap();
    let restored: Table = serde_json::from_value(saved.clone()).unwrap();
    let full = restored.win_estimates(&policy, 3).unwrap();
    assert_eq!(full.history[0], initial.history[0]);
    assert_eq!(full.history[1][2], 0.);
    assert_eq!(full.history[2], vec![0., 100., 0.]);
    for rates in &full.history {
        assert!((rates.iter().sum::<f32>() - 100.).abs() < 0.001);
    }
    saved["replay"].as_array_mut().unwrap().remove(0);
    let shortened: Table = serde_json::from_value(saved).unwrap();
    let tail = shortened.win_estimates(&policy, 3).unwrap();
    assert_eq!(tail.from, 1);
    assert_eq!(tail.history, full.history[1..]);
}

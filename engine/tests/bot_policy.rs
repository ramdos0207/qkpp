use base64::{engine::general_purpose::STANDARD, Engine};
use qk_engine::{
    events::{bot::Policy, Bundle, Table},
    Game, Settings,
};

// Same opening, turn seed and timing as before the three strategies were unified.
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
        (1, 1417, vec![42], 3),
        (2, 1964, vec![19, 39, 25], 0),
        (3, 1288, vec![16, 39], 1),
        (4, 3532, vec![25, 19, 21, 16, 10, 41, 40, 13, 37, 42, 39], 0),
        (5, 3532, vec![37, 39, 40, 21, 13, 41, 10, 42, 19, 16, 25], 0),
    ] {
        let (input, delay) = table
            .bot_turn(0, level, 11 * 1051, &Policy::Auto, Some(&settings))
            .unwrap();
        assert_eq!(input.id, "play");
        assert_eq!(input.cards["cards"], main);
        assert_eq!(input.rows.get("factors").copied().unwrap_or(0), rows);
        assert_eq!(delay, wait);
        table.sandbox().act(0, table.revision(), input, 0).unwrap();
    }
}

#[test]
fn many_wildcard_matches_still_fit_the_automatic_turn_budget() {
    let settings = Settings::default();
    let mut hand = vec!["X".to_owned(), "X".to_owned()];
    for suit in "sh".chars() {
        hand.extend("A23456789TJQK".chars().map(|rank| format!("{rank}{suit}")));
    }
    let game = Game::position(
        settings.clone(),
        vec![hand, vec!["Ac".into(), "3d".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let mut table = Table::practice(&game, vec!["a".into(), "b".into()]).unwrap();
    let (input, _) = table
        .bot_turn(0, 5, 57, &Policy::Auto, Some(&settings))
        .unwrap();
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
            let action = t
                .bot_turn(0, 3, 57, &policy, Some(&Settings::default()))
                .unwrap();
            serde_json::to_value(action).unwrap()
        };
        assert_eq!(decide(&mut a), decide(&mut b));
        assert_eq!(a.view(Some(0), Default::default()).unwrap(), visible);
    }
}

fn custom(wat: &str) -> Policy {
    Policy::Custom(STANDARD.encode(wat::parse_str(wat).unwrap()))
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
        assert!(t.bot_turn(0, 1, 57, &policy, None).is_err());
        assert_eq!(t.revision(), 0);
    }
    assert!(t.bot_input(0, 2, 42).is_ok());
}

#[test]
fn only_automatic_seats_use_a_presets_strategy_after_restore() {
    let mut bundle = Bundle::builtin("minimal").unwrap();
    assert!(serde_json::to_value(&bundle)
        .unwrap()
        .get("botWasm")
        .is_none());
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
    let (input, delay) = t.bot_turn(0, 3, 57, &Policy::Auto, None).unwrap();
    assert_eq!(delay, 4217);
    let other =
        custom(r#"(module (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#);
    assert_eq!(t.bot_turn(0, 3, 57, &other, None).unwrap().1, 750);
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
            i32.const 23 i32.const 0 i32.const 0 call $query i32.eqz if unreachable end
            global.get $n i32.const 1 i32.sub global.set $n
            global.get $n br_if $sample)
          i32.const 0))"#,
    );
    p.validate().unwrap();
    let mut t = checking();
    assert!(t.bot_turn(1, 1, 12, &p, None).is_err());
    let mut turn = t
        .start_custom_bot(
            1,
            12,
            &p,
            None,
            false,
            Instant::now() + Duration::from_secs(10),
        )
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
        let mut turn = t
            .start_custom_bot(1, 12, &p, None, false, deadline)
            .unwrap();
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

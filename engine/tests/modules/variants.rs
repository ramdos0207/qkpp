use super::*;

fn variant_table(s: Settings, hand: &str, field: &str) -> Game {
    let cards = |v: &str| v.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    Game::position(
        s,
        vec![cards(hand), cards("4s 5h 8s 9h")],
        vec![],
        (!field.is_empty()).then(|| qk_engine::Field {
            seat: 1,
            cards: cards(field),
            value: String::new(),
            jokers: vec![],
            stair: false,
        }),
        0,
        false,
    )
    .unwrap()
}

#[test]
fn custom_bot_considers_the_whole_hand_book_or_not() {
    let mut s = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32)
            i32.const 0 i32.const 0 call $get
            i32.const 16 i32.const 0 call $get
            i32.eq)
    "#,
    );
    s.deck = "5*4,5*6,4*8".into();
    let mut g = variant_table(s, "4 4 6 6 8 8 4 6", "");
    let decision = g.bot_position().bot(1).0;
    g.act(0, decision).unwrap();
    assert_eq!(g.rank, [0, 1]);
    assert!(g.review_at_level(0, 1).candidates[0]
        .reason
        .contains("上がれます"));

    let g = variant_table(
        Settings {
            base: 14,
            ..Settings::default()
        },
        "4 X",
        "",
    );
    let win = g.review_at_level(0, 1).candidates;
    assert_eq!(win[0].value, "57");
    assert_eq!(win[0].text, "4X|X=A");
}

#[test]
fn raw_bots_follow_public_sequence_and_width_settings_without_declaring_x() {
    let mut s = Settings {
        system_rules: Some(vec![]),
        modules: vec![bundled("指定した並びで場流し")],
        ..Settings::default()
    };
    s.lists.insert("cutSequence".into(), "8,9,X,2,4".into());
    let mut g = variant_table(s, "4 2 9 8 X", "");
    let chosen = g.bot_position().bot(5).0;
    assert_eq!(chosen.notation(), "89X24");
    g.act(0, chosen).unwrap();
    assert!(g.log[0].clear && g.finished());

    let mut s = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32)
            i32.const 0 i32.const 0 call $get i32.const 5 i32.eq
            if (result i32) i32.const 1 else i32.const 128 end)
    "#,
    );
    s.system_rules = Some(vec![]);
    let mut g = variant_table(s, "X 2 A 4 5 6 7 Q K", "");
    let action = g.bot_position().bot(5).0;
    g.act(0, action).unwrap();
    assert_eq!(g.hands[0].len(), 4);
}

#[test]
fn variant_replies_reorder_duplicates_to_follow_the_suit_sequence() {
    let mut s = Settings {
        modules: vec![bundled("スートをそろえて返す")],
        ..Settings::default()
    };
    s.params.insert("suitMatch".into(), 1);
    let mut g = variant_table(s, "Qh Qs Kh Kd", "As 3d");
    let a = g.bot_position().bot(5).0;
    assert_eq!(
        a,
        Action::Play {
            cards: vec!["Qs".into(), "Kd".into()],
            jokers: vec![],
            factors: vec![]
        }
    );
    g.act(0, a).unwrap();
    assert!(g.review(0).candidates[0].reason.contains("スート"));
}

#[test]
fn a_new_stair_rule_and_a_classic_cut_both_shape_the_plan() {
    use qk_engine::SystemRule::*;
    let mut s = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32)
            i32.const 0 i32.const 0 call $get i32.const 3 i32.eq
            i32.const 1 i32.const 0 call $get i32.const 6 i32.eq i32.and
            i32.const 1 i32.const 1 call $get i32.const 7 i32.eq i32.and
            i32.const 1 i32.const 2 call $get i32.const 8 i32.eq i32.and
            if (result i32) i32.const 1245185 else i32.const 0 end)
    "#,
    );
    s.system_rules = Some(vec![ClassicGroups, Stairs]);
    s.modules[0].replaces = Some(Stairs);
    let mut g = variant_table(s, "As 8h 7d 6c Ks", "");
    let a = g.bot_position().bot(5).0;
    assert_eq!(a.notation(), "678");
    g.act(0, a).unwrap();
    assert!(g.field.as_ref().unwrap().stair);
    let g = variant_table(Settings::preset("classic"), "4h 4s 4d 4c 8h", "");
    assert_eq!(g.bot_position().bot(5).0, play("8h"));
    let c = &g.review(0).candidates[0];
    assert_eq!(
        c.line.iter().map(Action::notation).collect::<Vec<_>>(),
        ["8", "4444"]
    );
}

#[test]
fn large_repeated_decks_allow_the_full_group_and_exact_width() {
    let settings = Settings {
        deck: "48*5,48*6".into(),
        ..Settings::preset("classic")
    };
    let hand = "6s ".repeat(44);
    for (field, expected) in [(String::new(), 44), ("5h ".repeat(41), 41)] {
        let mut g = variant_table(settings.clone(), &hand, &field);
        let chosen = g.bot_position().bot(5).0;
        assert_eq!(chosen.notation().len(), expected);
        g.act(0, chosen).unwrap();
        assert_eq!(g.hands[0].len(), 44 - expected);
    }
}

fn paired_rule(first_only: bool) -> Settings {
    let condition = if first_only {
        "i32.const 21 i32.const 0 call $get i32.or"
    } else {
        ""
    };
    let mut s = configuration(&format!(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32)
            i32.const 0 i32.const 0 call $get i32.const 2 i32.gt_u
            {condition}
            if (result i32) i32.const 128 else i32.const 0 end)
    "#
    ));
    s.system_rules = Some(vec![
        qk_engine::SystemRule::JokerCut,
        qk_engine::SystemRule::Discard,
    ]);
    s
}

#[test]
fn a_guest_pair_must_still_be_legal_when_the_second_turn_arrives() {
    let mut g = variant_table(paired_rule(false), "X 8 9", "");
    let c = &g.review(0).candidates[0];
    assert_eq!(
        c.line.iter().map(Action::notation).collect::<Vec<_>>(),
        ["X", "89"]
    );
    assert!(c.reason.contains("手番を渡さず"));
    let x = g.bot_position().bot(5).0;
    assert_eq!(x, play("X"));
    g.act(0, x).unwrap();
    let rest = g.bot_position().bot(5).0;
    assert!(matches!(rest.notation().as_str(), "89" | "98"));
    g.act(0, rest).unwrap();
    assert_eq!(g.rank, [0, 1]);

    let g = variant_table(paired_rule(true), "X 8 9", "");
    assert!(g.review(0).candidates.iter().all(|c| c.line.is_empty()));
}

#[test]
fn replay_lines_follow_enabled_parts_and_the_selected_base() {
    let s = Settings {
        base: 14,
        ..Settings::default()
    };
    let r = variant_table(s, "4 A 2", "").review_at_level(0, 1);
    let cut = r.candidates.iter().find(|c| c.text == "4A").unwrap();
    assert_eq!(
        cut.line,
        [
            Action::Play {
                cards: vec!["4".into(), "A".into()],
                jokers: vec![],
                factors: vec![]
            },
            play("2")
        ]
    );
    let s = Settings {
        system_rules: Some(vec![]),
        ..Settings::default()
    };
    let r = variant_table(s, "X 7", "").review_at_level(0, 1);
    let x = r.candidates.iter().find(|c| c.text == "X").unwrap();
    assert_eq!(x.line, [play("X"), Action::Pass, play("7")]);
    assert!(x.reason.contains("全員がパスすれば"));
}

#[test]
fn small_products_and_base_conversions_use_declared_joker_values() {
    for (settings, hand) in [
        (Settings::preset("semiprime"), "3 X"),
        (
            Settings {
                base: 14,
                system_rules: Some(vec![qk_engine::SystemRule::NumberKind]),
                ..Settings::default()
            },
            "A X",
        ),
    ] {
        let mut g = variant_table(settings, hand, "");
        let c = &g.review_at_level(0, 1).candidates[0];
        assert!(c.text.contains("|X="), "{c:?}");
        g.act(0, g.bot_position().bot(1).0).unwrap();
        assert!(!g.log[0].penalty);
        assert_eq!(g.rank, [0, 1]);
    }
    let g = variant_table(
        Settings {
            base: 8,
            ..Settings::default()
        },
        "8 2 3",
        "",
    );
    assert!(g.candidates().iter().any(|a| a.notation() == "8=2^3"));
}

#[test]
fn number_order_without_kind_compares_concatenated_digits_and_zero() {
    use qk_engine::SystemRule::*;
    let settings = Settings {
        system_rules: Some(vec![SameCount, NumberOrder]),
        ..Settings::default()
    };
    let mut g = variant_table(settings.clone(), "Q K 9", "9 Q K");
    let reply = g.bot_position().bot(5).0;
    assert_eq!(reply.notation(), "9KQ");
    g.act(0, reply).unwrap();
    assert_eq!(g.rank, [0, 1]);
    let mut g = Game::position(
        settings,
        vec![vec!["A".into(), "X".into()], vec!["Ks".into()]],
        vec![],
        Some(qk_engine::Field {
            seat: 1,
            cards: vec!["A".into(), "A".into()],
            value: String::new(),
            jokers: vec![],
            stair: false,
        }),
        0,
        true,
    )
    .unwrap();
    let reply = g.bot_position().bot(5).0;
    assert_eq!(reply.notation(), "AX|X=0");
    g.act(0, reply).unwrap();
    assert_eq!(g.rank, [0, 1]);
}

#[test]
fn a_suit_lock_can_use_x_or_a_second_physical_copy_in_an_equation() {
    let locked = |preset: &str| {
        let mut s = Settings::preset(preset);
        s.modules = vec![bundled("スートをそろえて返す")];
        s.params.insert("suitMatch".into(), 1);
        s
    };
    let mut g = variant_table(locked("classic"), "5s 5h X 6h", "3s 3d");
    let a = g.bot_position().bot(5).0;
    assert_eq!(a.notation(), "5X");
    g.act(0, a).unwrap();

    let mut g = variant_table(locked("standard"), "Qh Kh Kd X", "As 3d");
    let expected = Action::Play {
        cards: vec!["X".into(), "Kd".into()],
        jokers: vec![12],
        factors: vec![],
    };
    assert!(g.candidates().contains(&expected), "{:?}", g.candidates());
    g.act(0, expected).unwrap();
    assert_eq!(g.log[0].value, "1213");

    let mut g = variant_table(locked("standard"), "4h 4s 2h 2d", "2s");
    let a = g
        .candidates()
        .into_iter()
        .find(|a| a.notation() == "4=2^2")
        .unwrap();
    g.act(0, a).unwrap();
    assert_eq!(g.hands[0], ["4h"]);
    assert_eq!(g.field.as_ref().unwrap().cards, ["4s"]);
}

#[test]
fn rule_examples_keep_reverse_order_replies_and_configured_multiples() {
    let s = Settings {
        modules: vec![bundled("小さい数で返す")],
        ..Settings::default()
    };
    let mut g = variant_table(s, "A 3 4 5 6 7 8 9 T J Q K", "2 3");
    assert!(g.candidates().iter().any(|a| a.notation() == "A9"));
    let reply = g.bot_position().bot(5).0;
    g.act(0, reply).unwrap();
    assert!(g.log[0].value.parse::<u32>().unwrap() < 23);
    assert!(!g.log[0].penalty);

    let s = Settings {
        modules: vec![bundled("倍数で特殊役"), bundled("素数の桁数制限")],
        ..Settings::default()
    };
    let mut g = variant_table(s, "X 4 4", "");
    let reply = g.bot_position().bot(1).0;
    assert!(reply.notation().ends_with("|X=4"));
    g.act(0, reply).unwrap();
    assert_eq!(g.log[0].value, "444");
    assert!(g.log[0].clear && g.finished());
}

#[test]
fn gifts_and_discards_protect_classic_cuts_and_semiprime_singles() {
    use qk_engine::SystemRule::*;
    let mut s = Settings {
        system_rules: Some(vec![ClassicGroups, ClassicOrder, SameCount, Cut8, Give]),
        ..Settings::preset("classic")
    };
    let g = variant_table(s.clone(), "8h 3c", "2h");
    assert_eq!(g.bot_position().bot(5).0, give("3c"));
    s.system_rules.as_mut().unwrap().push(Discard);
    let mut g = variant_table(s, "8h X", "2h");
    let spare = g.bot_position().bot(5).0;
    assert_eq!(spare, discard("8h"));
    g.act(0, spare).unwrap();
    let last = g.bot_position().bot(5).0;
    assert_eq!(last, play("X"));
    g.act(0, last).unwrap();
    assert_eq!(g.rank, [0, 1]);

    let s = Settings {
        modules: setting(32).modules,
        ..Settings::preset("semiprime")
    };
    let g = variant_table(s, "4 7", "9");
    assert_eq!(g.bot_position().bot(5).0, give("7"));
}

#[test]
fn a_special_target_can_split_between_multi_digit_cards_in_binary() {
    let s = Settings {
        base: 2,
        ..Settings::default()
    };
    let mut g = variant_table(s, "3 X", "");
    let a = g
        .candidates()
        .into_iter()
        .find(|a| a.notation() == "3X|X=9")
        .unwrap();
    g.act(0, a).unwrap();
    assert_eq!(g.log[0].value, "57");
    assert!(g.log[0].clear && g.finished());
}

#[test]
fn the_eighth_named_suggestion_gets_a_turn_even_with_many_ordinary_plays() {
    let mut s = configuration(
        r#"
        (import "qk" "get" (func $g (param i32 i32)(result i32)))
        (func (export "suggest") (result i32) (local $i i32)
            i32.const 27 i32.const 0 call $g local.tee $i i32.const 7 i32.eq
            if (result i32) i32.const 0x42813 else i32.const 0x12345 local.get $i i32.add end)
        (func (export "rule") (result i32)
            i32.const 0 i32.const 0 call $g i32.const 5 i32.eq
            i32.const 1 i32.const 0 call $g i32.const 4 i32.eq i32.and
            i32.const 1 i32.const 1 call $g i32.const 2 i32.eq i32.and
            i32.const 1 i32.const 2 call $g i32.const 8 i32.eq i32.and
            if (result i32) i32.const 1 else i32.const 128 end)
    "#,
    );
    s.system_rules = Some(vec![]);
    let mut g = variant_table(s, "A 2 3 4 5 6 7 8 9 T J Q K", "");
    let a = g.bot_position().bot(1).0;
    assert_eq!(a.notation(), "428A3");
    g.act(0, a).unwrap();
}

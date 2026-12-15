use base64::{engine::general_purpose::STANDARD, Engine as _};
use qk_engine::{Action, Game, Module, Settings};
use sha2::{Digest, Sha256};

fn configuration(source: &str) -> Settings {
    let bytes = wat::parse_str(format!("(module {source})")).unwrap();
    let module = Module {
        replaces: None,
        name: "試験".into(),
        wasm: STANDARD.encode(&bytes),
        hash: format!("{:x}", Sha256::digest(bytes)),
        params: vec![],
    };
    Settings {
        modules: vec![module],
        ..Settings::default()
    }
}
fn setting(code: i32) -> Settings {
    configuration(&format!(
        r#"
        (func (export "rule") (result i32) i32.const 0)
        (func (export "setup") (result i32) i32.const {code})
    "#
    ))
}
fn pos(settings: Settings) -> Game {
    Game::position(
        settings,
        vec![vec!["4".into(), "3".into()], vec!["J".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap()
}
fn play(c: &str) -> Action {
    Action::Play {
        cards: vec![c.into()],
        jokers: vec![],
        factors: vec![],
    }
}

#[test]
fn hash_host_calls_and_resource_boundaries() {
    let mut s = setting(0);
    s.modules[0].hash = "wrong".into();
    assert!(s.validate().is_err());
    for module in [
        r#"(import "env" "log" (func)) (func (export "rule") (result i32) i32.const 1)"#,
        r#"(memory 3) (func (export "rule") (result i32) i32.const 1)"#,
        r#"(func (export "rule") (result i64) i64.const 1)"#,
        r#"(func (export "rule") (result i32) i32.const 1) (func $start) (start $start)"#,
    ] {
        assert!(configuration(module).validate().is_err(), "{module}");
    }
    for module in [
        r#"(func (export "rule") (result i32) (loop br 0) unreachable)"#,
        r#"(func (export "rule") (result i32) unreachable)"#,
        r#"(func (export "rule") (result i32) i32.const 3)"#,
    ] {
        let mut g = pos(configuration(module));
        assert!(g.act(0, play("3")).is_err());
        assert!(g.log.is_empty());
        assert_eq!(g.turn, 0);
        assert_eq!(g.hands[0], vec!["4", "3"]);
    }
}

#[test]
fn custom_restriction_and_clean_state() {
    let mut g = pos(configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (global $count (mut i32) (i32.const 0))
      (func (export "rule") (result i32)
          global.get $count i32.const 1 i32.add global.set $count
          i32.const 8 i32.const 0 call $get i32.const 4 i32.eq
          if (result i32) i32.const 128 else global.get $count end)
    "#,
    ));
    assert!(g.act(0, play("4")).is_err());
    g.act(0, play("3")).unwrap();
    assert!(!g.log[0].penalty);
    assert!(!g.settings.official());
}

#[test]
fn custom_opening_and_team() {
    let cfg = setting(1 | 2 | 4 | 8 | 16 | (2 << 8) | (2 << 16));
    assert!(Game::new(cfg.clone(), 3, None).is_err());
    let mut g = Game::new(cfg, 4, Some(0)).unwrap();
    assert_eq!(g.turn, 2);
    assert!(g.team());
    assert!(g.view(None, 0).reverse);
    assert!(g.act(2, Action::Draw).is_err());
    assert_eq!(g.hands[2].len(), 13);
    assert!(!g.hands[2].contains(&"X".into()));
    g.act(2, Action::Pass).unwrap();
    assert_eq!(g.turn, 1);
    g.act(0, Action::Leave).unwrap();
    assert_eq!(g.rank, vec![1, 3, 2, 0]);
    assert_eq!(g.win_history().last().unwrap(), &vec![0., 100., 0., 100.]);
    let mut h = Game::position(
        setting(4),
        vec![vec!["3".into()]; 4],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    h.act(0, play("3")).unwrap();
    assert_eq!(h.rank, vec![0, 2, 1, 3]);
}

#[test]
fn suggested_moves_must_still_belong_to_the_bot() {
    let g = pos(configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "rule") (result i32) i32.const 1)
      (func (export "suggest") (result i32)
        i32.const 27 i32.const 0 call $get i32.eqz
        if (result i32) i32.const 0x34 else i32.const 0x89 end)
    "#,
    ));
    let actions = g.candidates();
    assert!(actions.iter().any(|a| a.notation() == "34"));
    assert!(actions.iter().all(|a| a.notation() != "89"));
}
#[test]
fn narrow_custom_limits_do_not_hide_bots_single_replies() {
    let s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 0 i32.const 0 call $get i32.const 1 i32.gt_s
        if (result i32) i32.const 128 else i32.const 0 end)
    "#,
    );
    let g = Game::position(
        s,
        vec![
            "A23456789JQK".chars().map(|c| c.to_string()).collect(),
            vec!["8".into()],
        ],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let a = g.bot(5).0;
    assert!(matches!(a,Action::Play{cards,..} if cards.len()==1));
}
#[test]
fn suppressing_x_clear_allows_a_three_joker_limit() {
    let s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 24 i32.const 0 call $get i32.const 2 i32.ge_s
        if (result i32) i32.const 128 else i32.const 16384 end)
    "#,
    );
    let mut g = Game::position(
        s,
        vec![vec!["X".into(); 3], vec!["X".into(); 3]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("X")).unwrap();
    g.act(1, play("X")).unwrap();
    assert!(g.field.is_some());
    assert!(g.act(0, play("X")).is_err());
}

fn give(c: &str) -> Action {
    Action::Give {
        cards: vec![c.into()],
    }
}

fn discard(c: &str) -> Action {
    Action::Discard {
        cards: vec![c.into()],
    }
}

#[test]
fn optional_operations_are_authorized_at_most_once_and_replayed() {
    let mut official = pos(Settings::default());
    assert!(official.act(0, give("4")).is_err());
    assert!(official.act(0, discard("4")).is_err());

    let mut game = Game::position(
        setting(32 | 64 | 2),
        vec![
            vec!["3".into(), "4".into()],
            vec!["2".into()],
            vec!["Q".into()],
        ],
        vec!["7".into()],
        None,
        0,
        false,
    )
    .unwrap();
    assert!(game.view(Some(0), 0).can_discard);
    assert_eq!(game.view(Some(0), 0).give_to, Some(2));
    assert!(game.act(0, give("Q")).is_err());
    assert!(game
        .act(
            0,
            Action::Give {
                cards: vec!["3".into(), "4".into()]
            }
        )
        .is_err());
    assert!(game.act(0, Action::Discard { cards: vec![] }).is_err());
    assert!(game.act(1, give("2")).is_err());
    assert!(game.log.is_empty());

    game.act(0, Action::Draw).unwrap();
    game.act(0, give("4")).unwrap();
    assert_eq!(game.turn, 0);
    assert_eq!(game.hands[2], vec!["Q", "4"]);
    assert_eq!(game.hands[0], vec!["3", "7"]);
    assert!(game.act(0, discard("3")).is_err());
    assert!(game.act(0, Action::Draw).is_err());
    assert_eq!(game.view(Some(0), 0).give_to, None);
    assert!(!game.bot_position().view(None, 0).can_discard);
    assert!(game.drew);
    game.act(0, Action::Pass).unwrap();
    assert_eq!(game.turn, 2);
    game.act(2, discard("Q")).unwrap();
    assert_eq!(game.hands[2], vec!["4"]);
    assert_eq!(game.remaining(), 1);
    assert_eq!(game.turn, 2);
    game.act(2, Action::Draw).unwrap();
    assert_eq!(game.hands[2], vec!["4", "Q"]);
    let g = game.review(5).view;
    assert_eq!(g.hands, game.hands);
    assert_eq!(g.give_to, None);
    assert!(g.drew);
    assert!(game
        .score_sheet(&[])
        .contains("席1:D(7)G(4)\n席1:%\n席3:S(Q)"));
    assert_eq!(game.view(None, 0).log[0].text, "D(?)");
    assert_eq!(game.view(None, 0).log[1].text, "G(4)");
    game.act(2, Action::Pass).unwrap();
    assert!(game.act(1, give("2")).is_err());
}

#[test]
fn optional_operations_are_available_to_bot_without_forfeiting_an_immediate_win() {
    let mut g = Game::position(
        setting(32),
        vec![vec!["4".into(), "4".into()], vec!["2".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let a = g.bot_position().bot(5).0;
    assert_eq!(a, give("4"));
    g.act(0, a).unwrap();
    assert_eq!(g.bot_position().bot(5).0, Action::Pass);
    let g = pos(setting(64));
    assert!(matches!(g.bot_position().bot(5).0, Action::Play { cards, .. } if cards.len()==2));
}

#[test]
fn open_hands_requires_explicit_unrated_room_option() {
    let mut settings = Settings {
        open_hands: true,
        ..Settings::default()
    };
    assert!(!settings.official());
    let game = pos(settings.clone());
    assert_eq!(game.view(None, 0).hands, game.hands);
    assert_eq!(game.view(Some(1), 0).hands, game.hands);
    settings.open_hands = false;
    settings.modules = configuration(
        r#"
        (func (export "rule") (result i32) i32.const 1)
        (func (export "policy") (result i32) i32.const 2)
    "#,
    )
    .modules;
    let game = pos(settings);
    assert_eq!(game.view(None, 0).hands, vec![vec!["?", "?"], vec!["?"]]);
    assert_eq!(game.view(Some(1), 0).hands, vec![vec!["?", "?"], vec!["J"]]);
}

fn list_param(key: &str, list: &str) -> qk_engine::Param {
    serde_json::from_value(serde_json::json!({
        "key":key, "kind":"list", "default":0, "description":"使う札", "list":list
    }))
    .unwrap()
}

#[test]
fn list_parameters_preserve_multiplicity_order_and_shared_values() {
    let mut s = configuration(
        r#"
      (import "qk" "param" (func $param (param i32) (result i32)))
      (import "qk" "card" (func $card (param i32 i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 0 call $param i32.const 4 i32.eq
        i32.const 0 i32.const 0 call $card i32.const 14 i32.eq i32.and
        i32.const 0 i32.const 1 call $card i32.const 6 i32.eq i32.and
        i32.const 0 i32.const 2 call $card i32.const 6 i32.eq i32.and
        i32.const 0 i32.const 3 call $card i32.const 1 i32.eq i32.and
        i32.const 0 i32.const 4 call $card i32.eqz i32.and
        if (result i32) i32.const 256 else i32.const 128 end)
    "#,
    );
    s.modules[0].params.push(list_param("pattern", "X,2*6,A"));
    let mut second = s.modules[0].clone();
    second.params[0].list = "2,3".into();
    s.modules.push(second);
    let mut g = pos(s.clone());
    g.act(0, play("3")).unwrap();
    assert!(g.log[0].clear);
    s.lists.insert("pattern".into(), "X,A,6,6".into());
    let mut g = pos(s.clone());
    assert!(g.act(0, play("3")).is_err());
    for invalid in [
        "", "X,,3", "0*T", "3*2*2", "217*J", "216*A,2", "2*😀", "A,1",
    ] {
        s.lists.insert("pattern".into(), invalid.into());
        assert!(s.validate().is_err());
    }
    s.lists.clear();
    s.modules[1].params[0].kind = "integer".into();
    s.modules[1].params[0].list.clear();
    assert!(s.validate().is_err());
}

#[test]
fn deck_key_shares_the_effective_deck_with_the_deal() {
    let mut s = configuration(
        r#"
      (import "qk" "param" (func $param (param i32) (result i32)))
      (import "qk" "card" (func $card (param i32 i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 0 call $param i32.const 54 i32.eq
        i32.const 0 i32.const 53 call $card i32.const 14 i32.eq i32.and
        if (result i32) i32.const 0 else i32.const 128 end)
    "#,
    );
    s.modules[0].params.push(list_param("deck", "A"));
    pos(s.clone()).act(0, play("3")).unwrap();
    s.jokers = 1;
    assert!(pos(s.clone()).act(0, play("3")).is_err());
    s.deck.push_str(",2*X");
    pos(s.clone()).act(0, play("3")).unwrap();
    s.lists.insert("deck".into(), "4*A".into());
    assert!(s.validate().is_err());
}

#[test]
fn rematch_rules_receive_the_last_result_without_mutable_guest_state() {
    let s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "setup") (result i32)
        i32.const 29 i32.const 0 call $get i32.eqz
        if (result i32) i32.const 0
        else
           i32.const 29 i32.const 0 call $get i32.const 1 i32.sub
           i32.const 16 i32.shl i32.const 528 i32.or
        end)
      (func (export "rule") (result i32)
        i32.const 30 i32.const 6 i32.const 0 call $get call $get i32.const 1 i32.eq
        if (result i32) i32.const 128 else i32.const 0 end)
    "#,
    );
    let g = Game::new_round(s.clone(), 3, Some(0), &[]).unwrap();
    assert_eq!(g.turn, 0);
    assert_eq!(g.hands[2].len(), 11);
    let mut g = Game::new_round(s.clone(), 3, Some(0), &[2, 0, 1]).unwrap();
    assert_eq!(g.turn, 2);
    assert_eq!(g.hands[2].len(), 13);
    let a = play(&g.hands[2][0]);
    assert!(g.act(2, a).is_err());
    assert!(g.bot_position().candidates().is_empty());
    g.act(2, Action::Pass).unwrap();
    assert_eq!(g.turn, 0);
    let a = play(&g.hands[0][0]);
    g.act(0, a).unwrap();
    for order in [vec![1, 0], vec![0, 0, 2], vec![0, 2, 3]] {
        assert!(Game::new_round(s.clone(), 3, None, &order).is_err());
    }
}

#[test]
fn classic_rematch_exchanges_cards_and_recalculates_the_lead() {
    let mut g = Game::position(
        Settings::preset("classic"),
        [
            ["3d", "4s", "5s"],
            ["5c", "6s", "7c"],
            ["3c", "8s", "9s"],
            ["X", "2h", "Ac"],
        ]
        .map(|s| s.map(String::from).to_vec())
        .to_vec(),
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.exchange(&[0, 1, 2, 3]).unwrap();
    assert_eq!(g.hands[0], vec!["5s", "2h", "X"]);
    assert_eq!(g.hands[3], vec!["Ac", "3d", "4s"]);
    assert_eq!(g.hands[1], vec!["6s", "7c", "9s"]);
    assert_eq!(g.hands[2], vec!["3c", "8s", "5c"]);
    assert_eq!(g.turn, 3);
    assert_eq!(g.review(0).view.hands, g.hands);
}

#[test]
fn every_bundled_rule_validates_and_runs_on_the_authoritative_server() {
    let examples: Vec<Module> =
        serde_json::from_str(include_str!("../../frontend/src/rules/builtins.json")).unwrap();
    assert!(examples.len() >= 13);
    for module in examples {
        let name = module.name.clone();
        let s = Settings {
            modules: vec![module],
            ..Settings::default()
        };
        let g = Game::new_round(s.clone(), 4, None, &[1, 2, 3, 0])
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut p = Game::position(
            s,
            vec![vec!["A".into(), "A".into(), "3".into(), "2".into()]; 4],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        match name.as_str() {
            "1枚渡す・捨てる" => {
                assert!(p.view(Some(0), 0).can_discard);
                p.act(0, give("A")).unwrap();
            }
            "指定した並びで場流し" => {
                let a = Action::Play {
                    cards: p.hands[0][..3].to_vec(),
                    jokers: vec![],
                    factors: vec![],
                };
                p.act(0, a).unwrap();
                assert!(p.log[0].clear);
            }
            "前局の勝者にハンデ" => assert_eq!(g.hands[1].len(), 13),
            "ドローなし" => assert!(g.no_draw()),
            "2対2のチーム戦" => assert!(g.team()),
            _ => p
                .act(0, play("3"))
                .unwrap_or_else(|e| panic!("{name}: {e}")),
        }
    }
}

fn bundled(name: &str) -> Module {
    let examples: Vec<Module> =
        serde_json::from_str(include_str!("../../frontend/src/rules/builtins.json")).unwrap();
    examples.into_iter().find(|m| m.name == name).unwrap()
}

#[test]
fn privacy_rules_can_only_reduce_disclosure_and_preserve_review_perspective() {
    let mut s = Settings {
        modules: vec![bundled("2対2で味方の手札だけ公開")],
        ..Settings::default()
    };
    let g = Game::new(s.clone(), 4, Some(1)).unwrap();
    assert_eq!(g.review(0).visible_seats, vec![1]);
    assert!(g.view(Some(1), 0).hands[3].iter().all(|c| c == "?"));
    s.open_hands = true;
    let mut g = Game::new(s.clone(), 4, Some(1)).unwrap();
    assert_eq!(g.review(0).visible_seats, vec![1, 3]);
    assert_eq!(g.review(0).view.hands, g.hands);
    for i in 0..4 {
        let v = g.view(Some(i), 0);
        assert_eq!(v.hands[i], g.hands[i]);
        assert_eq!(v.hands[(i + 2) % 4], g.hands[(i + 2) % 4]);
        assert!(v.hands[(i + 1) % 4].iter().all(|c| c == "?"));
        assert!(v.hands[(i + 3) % 4].iter().all(|c| c == "?"));
    }
    assert!(g.view(None, 0).hands.iter().flatten().all(|c| c == "?"));
    g.act(1, Action::Pass).unwrap();
    assert_eq!(g.review(1).visible_seats, vec![0, 2]);
    g.act(3, Action::Leave).unwrap();
    assert_eq!(g.view(None, 0).hands, g.hands);
    s.modules = vec![bundled("観戦者には手札を伏せる")];
    let g = pos(s);
    assert_eq!(g.view(Some(0), 0).hands, g.hands);
    assert!(g.view(None, 0).hands.iter().flatten().all(|c| c == "?"));
}

#[test]
fn optional_hooks_fail_closed_and_never_expose_peer_cards() {
    for body in ["unreachable", "i32.const 128", "(loop br 0) unreachable"] {
        let mut s = configuration(&format!(
            r#"
            (func (export "rule")(result i32) i32.const 0)
            (func (export "setup")(result i32) i32.const 96)
            (func (export "conceal")(result i32) {body})
            (func (export "forbid")(result i32) {body})
        "#
        ));
        s.open_hands = true;
        let mut g = Game::new(s, 2, Some(1)).unwrap();
        assert_eq!(g.view(Some(1), 0).hands[1], g.hands[1]);
        assert!(g.view(Some(1), 0).hands[0].iter().all(|c| c == "?"));
        assert!(!g.view(Some(1), 0).can_discard);
        assert_eq!(g.view(Some(1), 0).give_to, None);
        assert!(g.no_draw());
        assert!(g.act(1, Action::Draw).is_err());
        g.act(1, Action::Pass).unwrap();
    }
}

#[test]
fn conditional_operation_controls_use_public_counts_and_turn_state() {
    let mut s = Settings {
        modules: vec![bundled("残り枚数でドロー制限"), bundled("1枚渡す・捨てる")],
        ..Settings::default()
    };
    s.modules.extend(
        configuration(
            r#"
      (import "qk" "get" (func $get (param i32 i32)(result i32)))
      (func (export "rule")(result i32) i32.const 0)
      (func (export "forbid")(result i32)
        i32.const 6 i32.const 0 call $get
        if (result i32) i32.const 32 else i32.const 64 end)
    "#,
        )
        .modules,
    );
    let mut g = Game::new(s, 2, Some(0)).unwrap();
    assert!(g.no_draw());
    assert!(g.act(0, Action::Draw).is_err());
    assert_eq!(g.view(None, 0).give_to, Some(1));
    assert!(!g.view(None, 0).can_discard);
    let c = g.hands[0][0].clone();
    assert!(g.act(0, discard(&c)).is_err());
    g.act(0, give(&c)).unwrap();
    assert!(!g.no_draw());
    g.act(0, Action::Draw).unwrap();
    g.act(0, Action::Pass).unwrap();
    assert!(g.view(None, 0).can_discard);
    assert_eq!(g.view(None, 0).give_to, None);
    assert!(g.act(1, give(&c)).is_err());
    g.act(1, discard(&c)).unwrap();
    assert!(g.no_draw());
}

#[test]
fn public_client_and_review_use_the_same_operations_and_joker_count() {
    let mut settings = setting(32 | 64);
    settings.modules.push(bundled("連続ジョーカー制限"));
    let mut g = Game::position(
        settings.clone(),
        // A lone X clears immediately. All four operations use seat 0,
        // so it needs one more card to remain active for the final check.
        vec![vec!["X".into(); 5], vec!["X".into(); 4]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    for action in [give("X"), play("X"), discard("X"), play("X")] {
        let view = g.view(Some(g.turn), 0);
        let reconstructed = Game::from_public(settings.clone(), view.clone(), &[]).unwrap();
        assert_eq!(reconstructed.view(Some(g.turn), 0).give_to, view.give_to);
        assert_eq!(
            reconstructed.view(Some(g.turn), 0).can_discard,
            view.can_discard
        );
        assert_eq!(reconstructed.candidates(), g.candidates());
        g.act(g.turn, action).unwrap();
    }
    assert_eq!(g.turn, 0);
    assert!(g.field.is_none());
    assert_eq!(g.view(Some(g.turn), 0).single_jokers, 2);
    let reconstructed = Game::from_public(settings, g.view(Some(g.turn), 0), &[]).unwrap();
    assert_eq!(reconstructed.candidates(), g.candidates());
    assert!(!reconstructed.candidates().contains(&play("X")));
}

#[test]
fn branches_keep_opening_setup_and_exact_extra_operation_history() {
    let mut g = Game::new_round(setting(32 | 64), 3, Some(0), &[2, 1, 0]).unwrap();
    let c = g.hands[0][0].clone();
    g.act(0, give(&c)).unwrap();
    let before = serde_json::to_value(&g).unwrap();
    g.act(0, Action::Draw).unwrap();
    g.act(0, Action::Leave).unwrap();
    g.act(1, Action::Leave).unwrap();
    let h = g.branch(1).unwrap();
    assert_eq!(serde_json::to_value(&h).unwrap(), before);
    assert!(!h.view(None, 0).can_discard);
    assert_eq!(h.view(None, 0).give_to, None);
}

#[test]
fn adjacent_prime_queries_cover_ten_digits_with_a_fixed_budget() {
    // 3456789311 and 3456789313 are both prime and do not fit an i32.
    let cards = "34567893J"
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>();
    let s = Settings {
        modules: vec![bundled("双子素数縛り")],
        ..Settings::default()
    };
    let mut game = Game::position(
        s,
        vec![cards.clone(), vec!["A".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    game.act(
        0,
        Action::Play {
            cards,
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert_eq!(game.rank, [0, 1]);
    assert_eq!(game.log[0].value, "3456789311");

    let mut game = pos(configuration(
        r#"
      (import "qk" "primeOffset" (func $p (param i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 2 call $p drop i32.const -2 call $p drop i32.const 4 call $p)
    "#,
    ));
    assert!(game.act(0, play("3")).is_err());
    assert!(game.log.is_empty());
}

#[test]
fn suit_rule_reads_only_the_table_and_can_select_a_specific_copy_for_bots() {
    let s = Settings {
        modules: vec![bundled("同じ数字かスートで返す")],
        ..Settings::default()
    };
    let mut g = Game::position(
        s,
        vec![
            vec!["2h".into(), "2s".into(), "4h".into()],
            vec!["5s".into(), "A".into()],
        ],
        vec![],
        None,
        1,
        false,
    )
    .unwrap();
    g.act(1, play("5s")).unwrap();
    assert!(g.act(0, play("2h")).is_err());
    let bot = Game::from_public(g.settings.clone(), g.view(Some(0), 0), &[]).unwrap();
    assert_eq!(bot.candidates(), vec![play("2s")]);
    let (a, _) = bot.bot(5);
    assert_eq!(a, play("2s"));
    g.act(0, a).unwrap();
    assert_eq!(g.hands[0], ["2h", "4h"]);
}

#[test]
fn malformed_physical_suggestions_do_not_duplicate_cards() {
    let g = pos(configuration(
        r#"
      (func (export "rule") (result i32) i32.const 1)
      (func (export "suggestIndices") (result i32) i32.const 257)
    "#,
    ));
    for action in g.candidates() {
        let mut copy = g.clone();
        copy.act(0, action).unwrap();
    }
}

#[test]
fn custom_penalties_compose_and_replay_without_reexecuting_guest_code() {
    let add = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "rule") (result i32) i32.const 0)
      (func (export "penalty") (result i32) i32.const 47 i32.const 0 call $get i32.const 3 i32.add)
    "#,
    );
    let mut s = Settings::default();
    s.modules.extend(add.modules);
    s.modules.push(bundled("誤宣言で半分引く"));
    let mut g = Game::position(
        s,
        vec![vec!["4".into()], vec!["2".into()]],
        vec!["7".into(), "8".into(), "J".into()],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("4")).unwrap();
    assert!(g.log[0].penalty);
    assert_eq!(g.log[0].drawn, ["7", "8"]);
    let hands = g.hands.clone();
    g.act(1, play("2")).unwrap();
    assert!(g.finished());
    assert_eq!(g.review(1).view.hands, hands);
    assert_eq!(g.branch(1).unwrap().hands, hands);
    assert_eq!(g.review(1).deck, ["J"]);
}

#[test]
fn invalid_penalties_fail_before_mutation_and_correct_plays_skip_the_hook() {
    for body in [
        "i32.const 55",
        "i32.const -2",
        "unreachable",
        "(loop br 0) unreachable",
    ] {
        let mut g = pos(configuration(&format!(
            r#"
          (func (export "rule") (result i32) i32.const 0)
          (func (export "penalty") (result i32) {body})
        "#
        )));
        assert!(g.act(0, play("4")).is_err());
        assert!(g.log.is_empty());
        g.act(0, play("3")).unwrap();
        assert_eq!(g.hands[0], ["4"]);
    }
}

#[test]
fn factor_operands_have_separate_ranks_and_suits_for_rule_authors() {
    // 24 = 3 * 2^3, including the two cards in factor index 1.
    let s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "rule") (result i32)
        i32.const 40 i32.const 0 call $get i32.const 2 i32.eq
        i32.const 41 i32.const 1 call $get i32.const 1 i32.eq i32.and
        i32.const 42 i32.const 1 call $get i32.const 1 i32.eq i32.and
        i32.const 43 i32.const 65536 call $get i32.const 2 i32.eq i32.and
        i32.const 44 i32.const 65536 call $get i32.const 3 i32.eq i32.and
        i32.const 45 i32.const 65536 call $get i32.const 4 i32.eq i32.and
        i32.const 46 i32.const 65536 call $get i32.const 3 i32.eq i32.and
        if (result i32) i32.const 0 else i32.const 128 end)
    "#,
    );
    let hand = ["2s", "4s", "3h", "2c", "3d"].map(str::to_string);
    let mut g = Game::position(
        s,
        vec![hand.to_vec(), vec!["4".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    assert!(g.act(0, play("2s")).is_err());
    g.act(
        0,
        Action::Play {
            cards: hand[..2].to_vec(),
            jokers: vec![],
            factors: vec![
                qk_engine::Factor {
                    cards: vec!["3h".into()],
                    exponent: vec![],
                },
                qk_engine::Factor {
                    cards: vec!["2c".into()],
                    exponent: vec!["3d".into()],
                },
            ],
        },
    )
    .unwrap();
    assert_eq!(g.rank, [0, 1]);
}

#[test]
fn a_position_starting_on_x_has_the_same_streak_in_game_bot_and_replay() {
    let settings = Settings {
        modules: vec![bundled("連続ジョーカー制限")],
        ..Settings::default()
    };
    let mut g = Game::position(
        settings.clone(),
        vec![vec!["X".into(), "X".into(), "4".into()], vec!["K".into()]],
        vec![],
        Some(qk_engine::Field {
            seat: 1,
            cards: vec!["X".into()],
            jokers: vec![],
            value: "X".into(),
            stair: false,
        }),
        0,
        false,
    )
    .unwrap();
    assert_eq!(g.review(0).view.single_jokers, 1);
    g.act(0, play("X")).unwrap();
    assert!(g.log[0].clear);
    assert_eq!(g.review(1).view.single_jokers, 2);
    let bot = Game::from_public(settings, g.view(Some(0), 0), &[]).unwrap();
    assert!(!bot.candidates().contains(&play("X")));
    assert!(!g.review(1).candidates.iter().any(|c| c.action == play("X")));
    assert!(g.act(0, play("X")).is_err());
}

#[test]
fn named_rules_can_add_and_remove_a_winning_cut() {
    for (cards, change, cut) in [("3", 256, true), ("57", 16384, false)] {
        let s = configuration(&format!(
            r#"(func (export "rule") (result i32) i32.const {change})"#
        ));
        let hand = cards.chars().map(|c| c.to_string()).collect::<Vec<_>>();
        let mut g = Game::position(
            s,
            vec![hand.clone(), vec!["4".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        g.act(
            0,
            Action::Play {
                cards: hand,
                jokers: vec![],
                factors: vec![],
            },
        )
        .unwrap();
        assert_eq!(g.log[0].clear, cut);
        assert_eq!(g.review(1).view.field.is_none(), cut);
    }
}

#[test]
fn bot_prefers_an_immediate_custom_win_over_extra_operations() {
    let s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32) (result i32)))
      (func (export "setup") (result i32) i32.const 64)
      (func (export "rule") (result i32)
        i32.const 0 i32.const 0 call $get i32.const 1 i32.eq
        if (result i32) i32.const 8193 else i32.const 128 end)
    "#,
    );
    let mut g = pos(s);
    let (action, _) = g.bot(5);
    assert!(matches!(action, Action::Play { .. }));
    g.act(0, action).unwrap();
    assert_eq!(g.rank, [0, 1]);
    assert_eq!(g.hands[0].len(), 1);
}

#[test]
fn blank_table_and_recombined_deals_drive_human_bot_and_replay_identically() {
    use qk_engine::SystemRule::*;
    let blank = Settings {
        system_rules: Some(vec![]),
        ..Settings::default()
    };
    assert!(!blank.official() && blank.is_raw());
    let mut game = Game::position(
        blank,
        vec![vec!["X".into(), "4".into(), "X".into()], vec!["J".into()]],
        vec!["2".into()],
        None,
        0,
        false,
    )
    .unwrap();
    assert!(game.no_draw());
    let (action, _) = game.bot(1);
    assert!(matches!(&action,Action::Play{cards,jokers,..} if cards.len()==3 && jokers.is_empty()));
    game.act(0, action).unwrap();
    assert_eq!(game.rank, [0, 1]);
    assert_eq!(game.review(1).view.rank, [0, 1]);

    let mut hybrid = Settings::preset("classic");
    hybrid.hand_size = 5;
    hybrid.system_rules = Some(vec![ClassicGroups, Draw, SameCount, Stairs, Cut8]);
    let mut game = Game::new(hybrid, 2, Some(1)).unwrap();
    assert_eq!(game.hands[0].len(), 5);
    game.act(1, Action::Draw).unwrap();
    assert_eq!(game.hands[1].len(), 6);

    let limited = Settings {
        system_rules: Some(vec![NumberKind, NumberOrder]),
        ..Settings::default()
    };
    let mut game = Game::position(
        limited,
        vec![vec!["X".into(), "4".into()], vec!["X".into(), "8".into()]],
        vec!["2".into()],
        None,
        0,
        false,
    )
    .unwrap();
    game.act(0, play("X")).unwrap();
    assert!(game.act(1, play("X")).is_err());
    assert!(game.field.is_some());
    game.act(1, Action::Pass).unwrap();
    game.act(0, play("4")).unwrap();
    assert!(game.log.last().unwrap().penalty);
    assert!(game.log.last().unwrap().drawn.is_empty());
}

#[test]
fn replacing_one_rule_does_not_skip_the_others() {
    use qk_engine::SystemRule::*;
    let mut s = configuration(
        r#"
      (import "qk" "get" (func $get (param i32 i32)(result i32)))
      (func (export "rule") (result i32)
       i32.const 8 i32.const 0 call $get i32.const 4 i32.eq
       if (result i32) i32.const 257 else i32.const 0 end)
    "#,
    );
    s.modules[0].replaces = Some(Cut57);
    let mut game = pos(s.clone());
    game.act(0, play("4")).unwrap();
    assert!(game.log[0].clear && !game.log[0].penalty);
    let mut game = Game::position(
        s.clone(),
        vec![vec!["5".into(), "7".into()], vec!["X".into()]],
        vec!["2".into()],
        None,
        0,
        false,
    )
    .unwrap();
    game.act(
        0,
        Action::Play {
            cards: game.hands[0].clone(),
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert!(game.log[0].penalty && !game.log[0].clear);
    s.modules.push(s.modules[0].clone());
    assert!(s.validate().is_err());
    let mut rejected = configuration(
        r#"
      (func (export "policy") (result i32) i32.const -1)
      (func (export "rule") (result i32) i32.const 0)
    "#,
    );
    rejected.system_rules = Some(vec![DealAll]);
    rejected.modules[0].replaces = Some(DealAll);
    assert!(Game::new(rejected, 2, None).is_err());
}

#[test]
fn first_finish_and_replaced_endings_work_on_old_and_new_presets() {
    use qk_engine::SystemRule::FirstWin;
    let table = |s| {
        Game::position(
            s,
            vec![
                vec!["2".into()],
                vec!["3".into()],
                vec!["4".into(), "5".into()],
                vec!["6".into()],
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap()
    };
    for (legacy, ids) in [
        (true, None),
        (true, Some(vec![])),
        (false, Some(vec![FirstWin])),
    ] {
        let mut g = table(Settings {
            first_win: legacy,
            system_rules: ids,
            ..Settings::default()
        });
        g.act(0, play("2")).unwrap();
        assert_eq!(g.rank, [0, 1, 3, 2]);
        let mut wire = serde_json::to_value(&g).unwrap();
        // Archived firstWin games have no private policy-result bit.
        wire["effects"][0] = serde_json::json!(1);
        let restored: Game = serde_json::from_value(wire).unwrap();
        assert_eq!(restored.review(1).view.rank, g.rank);
    }
    let mut s = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32) i32.const 0)
        (func (export "policy") (result i32)
          i32.const 28 i32.const 1 call $get i32.const 2 i32.ge_s)
    "#,
    );
    s.first_win = true;
    s.modules[0].replaces = Some(FirstWin);
    let mut g = table(s);
    g.act(0, play("2")).unwrap();
    assert_eq!(g.rank, [0]);
    g.act(1, play("3")).unwrap();
    assert_eq!(g.rank, [0, 1, 3, 2]);
    assert_eq!(g.review(1).view.rank, [0]);
    assert_eq!(g.review(2).view.rank, g.rank);
    let mut branch = g.branch(1).unwrap();
    branch.act(1, Action::Pass).unwrap();
    assert!(!branch.finished());
}

fn replace_policy(settings: &mut Settings, rule: qk_engine::SystemRule, body: &str) {
    let mut m = configuration(&format!(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "policy") (result i32) {body})
        (func (export "rule") (result i32) i32.const 0)
    "#
    ))
    .modules
    .remove(0);
    m.replaces = Some(rule);
    settings.modules.push(m);
}

#[test]
fn give_and_discard_choose_the_actual_recipient_and_share_one_turn_limit() {
    use qk_engine::SystemRule::{Discard, Draw, Give};
    let table = |s: Settings| {
        Game::position(
            s,
            vec![
                vec!["2".into(), "4".into()],
                vec!["3".into()],
                vec!["5".into()],
                vec!["7".into()],
            ],
            vec!["Q".into()],
            None,
            0,
            false,
        )
        .unwrap()
    };
    let mut s = Settings {
        system_rules: Some(vec![Give, Discard, Draw]),
        ..Settings::default()
    };
    let mut g = table(s.clone());
    assert_eq!(g.view(None, 0).give_to, Some(1));
    g.act(0, discard("2")).unwrap();
    g.act(0, Action::Draw).unwrap();
    assert!(g.act(0, give("4")).is_err());

    // Even when setup also grants both actions, replacements still apply.
    s.modules.push(bundled("1枚渡す・捨てる"));
    replace_policy(&mut s, Give, "i32.const 28 i32.const 1 call $get");
    replace_policy(&mut s, Discard, "i32.const 17 i32.const 0 call $get");
    let mut g = table(s.clone());
    assert_eq!(g.view(None, 0).give_to, Some(3));
    assert!(!g.view(None, 0).can_discard);
    g.act(0, Action::Draw).unwrap();
    assert!(g.view(None, 0).can_discard);
    let bot = Game::from_public(s, g.view(Some(0), 0), &[]).unwrap();
    assert_eq!(bot.view(Some(0), 0).give_to, Some(3));
    g.act(0, give("4")).unwrap();
    assert_eq!(g.hands[3], ["7", "4"]);
    assert_eq!(g.log[1].give_to, Some(3));
    assert_eq!(g.review(2).view.hands, g.hands);
    assert!(g.act(0, discard("2")).is_err());
    assert!(g.score_sheet(&[]).contains("D(Q)G(4)"));
}

#[test]
fn a_gift_must_target_a_different_live_seat() {
    use qk_engine::SystemRule::Give;
    for invalid in ["i32.const 0", "i32.const 1", "i32.const 9", "unreachable"] {
        let mut s = Settings {
            system_rules: Some(vec![Give]),
            ..Settings::default()
        };
        replace_policy(&mut s, Give, invalid);
        let mut g = pos(s);
        assert_eq!(g.view(Some(0), 0).give_to, None);
        assert!(g.act(0, give("4")).is_err());
        assert!(g.log.is_empty());
        g.act(0, Action::Pass).unwrap();
        assert_eq!(g.view(Some(1), 0).give_to, None);
    }
}

#[test]
fn exchange_order_changes_only_the_scoring_of_exchanged_ranks() {
    use qk_engine::SystemRule::{Exchange, ExchangeOrder};
    let make = |enabled: bool, body: Option<&str>| {
        let mut s = Settings {
            system_rules: Some(if enabled {
                vec![Exchange, ExchangeOrder]
            } else {
                vec![Exchange]
            }),
            ..Settings::default()
        };
        if let Some(code) = body {
            replace_policy(&mut s, ExchangeOrder, code);
        }
        Game::position(
            s,
            vec![
                ["A", "2", "3", "4", "5"].map(String::from).to_vec(),
                ["6", "7", "9", "T", "J"].map(String::from).to_vec(),
            ],
            vec![],
            None,
            0,
            false,
        )
        .unwrap()
    };
    let mut standard = make(false, None);
    standard.exchange(&[0, 1]).unwrap();
    assert_eq!(standard.hands[0], ["5", "A", "2", "T", "J"]);

    let mut numeric = make(true, None);
    numeric.exchange(&[0, 1]).unwrap();
    assert_eq!(numeric.hands[0], ["3", "4", "5", "T", "J"]);
    let mut reverse = make(
        true,
        Some("i32.const 14 i32.const 28 i32.const 0 call $get i32.sub"),
    );
    reverse.exchange(&[0, 1]).unwrap();
    assert_eq!(reverse.hands[0], ["3", "2", "A", "7", "6"]);
    assert_eq!(reverse.review(0).view.hands, reverse.hands);

    let mut invalid = make(true, Some("i32.const 256"));
    let original = invalid.hands.clone();
    assert!(invalid.exchange(&[0, 1]).is_err());
    assert_eq!(original, invalid.hands);
}

#[path = "modules/variants.rs"]
mod variants;

#[path = "modules/history.rs"]
mod history;

#[path = "modules/draw_for.rs"]
mod draw_for;

#[test]
fn lead_can_go_to_a_passed_seat_and_replay_uses_the_recorded_answer() {
    let mut settings = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32) (result i32)))
        (func (export "rule") (result i32) i32.const 0)
        (func (export "lead") (result i32) i32.const 28 i32.const 1 call $get)
    "#,
    );
    settings.lock_pass = true;
    let mut g = Game::position(
        settings,
        vec![
            vec!["2".into(), "Q".into()],
            vec!["X".into(), "4".into()],
            vec!["3".into()],
        ],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("2")).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(2, Action::Pass).unwrap();
    assert_eq!(g.turn, 1);
    assert_eq!(g.log[2].lead_to, Some(1));
    assert!(g.field.is_none() && g.passed.is_empty());
    g.act(1, play("X")).unwrap();
    assert_eq!(g.turn, 2);
    assert_eq!(g.log[3].lead_to, Some(2));
    assert_eq!(g.view(None, 1).turn, 1);

    // A historical record with no lead override uses the field owner.
    g.log[2].lead_to = None;
    assert_eq!(g.view(None, 1).turn, 0);
}

#[test]
fn invalid_leads_and_finished_seats_do_not_block_a_clear() {
    for answer in ["i32.const 1", "i32.const 45", "unreachable"] {
        let s = configuration(&format!(
            r#"
            (func (export "rule") (result i32) i32.const 0)
            (func (export "lead") (result i32) {answer})
        "#
        ));
        let mut g = Game::position(
            s,
            vec![vec!["X".into()], vec!["7".into()], vec!["J".into()]],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        g.act(0, play("X")).unwrap();
        assert_eq!(g.turn, 1);
        assert_eq!(g.log[0].lead_to, None);
    }
}

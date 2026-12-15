use super::*;

fn cards(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}

fn draw_table(modules: Vec<Module>, deck: &str) -> Game {
    Game::position(
        Settings {
            modules,
            ..Settings::default()
        },
        vec![cards("2s 4h 5s X"), cards("Qh Kh"), cards("3s 8c")],
        cards(deck),
        None,
        0,
        false,
    )
    .unwrap()
}

fn fixed_effect(code: &str) -> Module {
    let mut module = configuration(&format!(
        r#"
        (func (export "rule") (result i32) i32.const 0)
        (func (export "drawFor") (result i32) {code})
    "#
    ))
    .modules
    .remove(0);
    module.name = format!("枚数設定 {}", code.split_whitespace().last().unwrap());
    module
}

#[test]
fn only_the_recipient_sees_the_extra_cards_and_may_still_draw() {
    let mut g = draw_table(vec![bundled("次の人が2枚引く")], "Ad 7d 9s");
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.turn, 1);
    assert_eq!(g.hands[1], cards("Qh Kh Ad 7d"));
    assert_eq!(g.log[0].draw_to, Some(1));
    assert_eq!(g.log[0].draw_requested, Some(2));
    assert_eq!(g.log[0].draw_count, Some(2));
    assert!(g.log[0].drawn.is_empty());
    assert_eq!(g.log[0].text, "2");
    let lagged = g.view(None, 1);
    assert!(lagged.log.is_empty());
    assert_eq!(lagged.hands[1].len(), 2);
    for seat in [None, Some(0), Some(2)] {
        let public = g.view(seat, 0);
        assert_eq!(public.hands[1], cards("? ? ? ?"));
        let json = serde_json::to_string(&public).unwrap();
        assert!(!json.contains("Ad") && !json.contains("7d") && !json.contains("9s"));
    }
    let public = g.view(Some(1), 0);
    assert_eq!(public.hands[1], cards("Qh Kh Ad 7d"));
    let actor = Game::from_public(g.settings.clone(), public, &[]).unwrap();
    assert_eq!(actor.hands[1], g.hands[1]);
    let mut invalid = g.view(Some(1), 0);
    invalid.log[0].draw_count = Some(3);
    assert!(Game::from_public(g.settings.clone(), invalid, &[]).is_err());
    g.act(1, Action::Draw).unwrap();
    assert_eq!(g.hands[1].last().unwrap(), "9s");
    let replay = g.review(1);
    assert_eq!(replay.view.hands[1], cards("Qh Kh Ad 7d"));
    assert_eq!(replay.deck, cards("9s"));
}

#[test]
fn empty_deck_never_draws_the_current_play_and_replay_uses_the_resolved_count() {
    let mut s = Settings {
        modules: vec![bundled("次の人が2枚引く")],
        ..Settings::default()
    };
    s.params.insert("drawTrigger".into(), 8192 | 2);
    let mut g = Game::position(
        s,
        vec![cards("X 2s 7h"), cards("5h")],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("X")).unwrap();
    assert_eq!(g.log[0].draw_to, Some(1));
    assert_eq!(g.log[0].draw_requested, Some(2));
    assert_eq!(g.log[0].draw_count, None);
    assert!(g.log[0].clear);
    assert_eq!(g.hands[1], cards("5h"));
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.log[1].draw_count, Some(1));
    assert_eq!(g.hands[1], cards("5h X"));
    let at_two = serde_json::to_value(&g).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(0, play("7h")).unwrap();
    assert!(g.finished());
    assert_eq!(serde_json::to_value(g.branch(2).unwrap()).unwrap(), at_two);
    // A changed or unavailable module must not run again to reconstruct
    // the extra cards for a past move.
    g.settings.modules[0] = fixed_effect("unreachable");
    assert_eq!(g.branch(2).unwrap().hands[1], cards("5h X"));
}

#[test]
fn malformed_draws_fail_before_mutation_and_fouls_never_run_the_hook() {
    for code in [
        "i32.const 257",
        "i32.const 517",
        "i32.const 1025",
        "i32.const -2",
        "unreachable",
    ] {
        let mut g = draw_table(vec![fixed_effect(code)], "5d 6c Qs");
        let before = serde_json::to_value(&g).unwrap();
        assert!(g.act(0, play("2s")).is_err());
        assert_eq!(serde_json::to_value(&g).unwrap(), before);
        g.act(0, play("4h")).unwrap();
        assert!(g.log[0].penalty);
        assert_eq!(g.log[0].draw_to, None);
        assert_eq!(g.log[0].drawn, cards("5d"));
        assert_eq!(g.hands[1], cards("Qh Kh"));
    }
}

#[test]
fn later_rules_can_keep_replace_or_cancel_and_inactive_seats_are_skipped() {
    let draw = || bundled("次の人が2枚引く");
    let mut g = draw_table(vec![draw(), fixed_effect("i32.const 0")], "3d 4s Kd");
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.log[0].draw_to, Some(1));
    let mut g = draw_table(vec![draw(), fixed_effect("i32.const 769")], "3d 4s Kd");
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.log[0].draw_to, Some(2));
    assert_eq!(g.hands[1], cards("Qh Kh"));
    assert_eq!(g.hands[2], cards("3s 8c 3d"));
    let mut g = draw_table(vec![draw(), fixed_effect("i32.const -1")], "3d 4s Kd");
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.log[0].draw_to, None);
    assert_eq!(g.remaining(), 3);
    let mut g = draw_table(vec![draw(), fixed_effect("i32.const 513")], "3d 4s Kd");
    g.act(1, Action::Leave).unwrap();
    g.act(0, play("2s")).unwrap();
    assert_eq!(g.log[1].draw_to, Some(2));
    assert_eq!(g.hands[2], cards("3s 8c 3d 4s"));
}

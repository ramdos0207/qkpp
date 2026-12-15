use super::*;
use qk_engine::SystemRule;

fn with_history(name: &str, a: &str, b: &str) -> Game {
    let s = Settings {
        modules: vec![bundled(name)],
        system_rules: Some(vec![SystemRule::Draw, SystemRule::SameCount]),
        ..Settings::default()
    };
    let cards = |s: &str| s.split_whitespace().map(str::to_owned).collect();
    Game::position(s, vec![cards(a), cards(b)], cards("As"), None, 0, false).unwrap()
}

#[test]
fn a_suit_lock_survives_a_draw_but_does_not_cross_a_new_trick() {
    let mut g = with_history("同じマークで縛り", "2s 4h 5s 6c", "3s 8h 9d");
    g.act(0, play("2s")).unwrap();
    g.act(1, play("3s")).unwrap();
    g.act(0, Action::Draw).unwrap();
    assert!(g.act(0, play("4h")).is_err());
    let public = Game::from_public(g.settings.clone(), g.view(Some(0), 0), &[]).unwrap();
    let suggestions = public.candidates();
    assert_eq!(suggestions, g.bot_position().candidates());
    assert!(suggestions.contains(&play("5s")));
    assert!(!suggestions.contains(&play("4h")));
    g.act(0, Action::Pass).unwrap();
    assert!(g.log.last().unwrap().clear);
    g.act(1, play("8h")).unwrap();
    g.act(0, play("4h")).unwrap();
    assert!(g.act(1, play("9d")).is_err());
    let frame = g.review(3);
    assert!(frame.candidates.iter().any(|c| c.action == play("5s")));
    assert!(frame.candidates.iter().all(|c| c.action != play("4h")));
}

#[test]
fn the_restriction_is_consumed_by_a_successful_play_only() {
    let mut g = with_history("一手だけ札を禁止", "Js Ks Ac", "Qd 7h");
    g.act(0, play("Js")).unwrap();
    assert!(g.act(1, play("Qd")).is_err());
    g.act(1, Action::Draw).unwrap();
    assert!(g.act(1, play("Qd")).is_err());
    g.act(1, play("7h")).unwrap();
    g.act(0, play("Ks")).unwrap();

    let mut g = with_history("一手だけ札を禁止", "Js Ks Ac", "Qd 7h");
    g.act(0, play("Js")).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(0, play("Ks")).unwrap();
}

#[test]
fn a_failed_declaration_can_clear_but_never_enters_the_card_history() {
    let mut g = Game::position(
        Settings {
            modules: vec![bundled("前の場の札を封じる")],
            ..Settings::default()
        },
        vec![
            vec!["5s".into(), "5h".into(), "7c".into()],
            vec!["6d".into(), "3s".into()],
        ],
        vec!["Ah".into()],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("5s")).unwrap();
    g.act(1, play("6d")).unwrap();
    assert!(g.log[1].penalty && g.log[1].clear);
    assert!(g.act(0, play("5h")).is_err());
    g.act(0, play("7c")).unwrap();
}

#[test]
fn history_holds_eight_accepted_plays_and_counts_immediate_cuts() {
    let mut s = configuration(
        r#"
        (import "qk" "get" (func $get (param i32 i32)(result i32)))
        (func (export "rule") (result i32)
            i32.const 1 i32.const 0 call $get i32.const 14 i32.eq
            if (result i32) i32.const 0 else
              i32.const 48 i32.const 7 call $get i32.const 1 i32.eq
              i32.const 49 i32.const 7 call $get i32.const 1 i32.eq i32.and
              i32.const 50 i32.const 7 call $get i32.const 8 i32.eq i32.and
              i32.const 51 i32.const 458752 call $get i32.const 14 i32.eq i32.and
              i32.const 52 i32.const 458752 call $get i32.eqz i32.and
              i32.const 53 i32.const 7 call $get i32.const 1 i32.eq i32.and
              i32.const 48 i32.const 8 call $get i32.eqz i32.and
              i32.const 51 i32.const -1 call $get i32.eqz i32.and
              if (result i32) i32.const 0 else i32.const 128 end
            end)
    "#,
    );
    s.system_rules = Some(vec![SystemRule::JokerCut]);
    let mut hand = vec!["X".into(); 9];
    hand.push("5s".into());
    let mut g = Game::position(s, vec![hand, vec!["Ks".into()]], vec![], None, 0, true).unwrap();
    for _ in 0..9 {
        g.act(0, play("X")).unwrap();
    }
    assert_eq!(g.bot_position().bot(5).0, play("5s"));
    g.act(0, play("5s")).unwrap();
    assert_eq!(g.rank, [0, 1]);
}

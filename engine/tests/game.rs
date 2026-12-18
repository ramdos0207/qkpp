use qk_engine::{Action, Factor, Game, Settings};

fn list(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}
fn pos(hands: &[&str], deck: &str) -> Game {
    Game::position(
        Settings::default(),
        hands.iter().map(|s| list(s)).collect(),
        list(deck),
        None,
        0,
        false,
    )
    .unwrap()
}
fn play(s: &str) -> Action {
    Action::Play {
        cards: list(s),
        jokers: vec![],
        factors: vec![],
    }
}
fn play_x(s: &str, xs: &[u8]) -> Action {
    Action::Play {
        cards: list(s),
        jokers: xs.to_vec(),
        factors: vec![],
    }
}

#[test]
fn public_log_never_exposes_draw_and_delayed_view_is_consistent() {
    let mut g = pos(&["74", "2"], "KJQ65");
    g.act(0, Action::Draw).unwrap();
    assert!(g.act(0, Action::Draw).is_err());
    assert_eq!(g.view(Some(0), 0).log[0].text, "D(K)");
    assert_eq!(g.view(None, 0).log[0].text, "D(?)");
    g.act(0, play("4")).unwrap();
    let v = g.view(Some(1), 0);
    assert_eq!(v.log[1].text, "4,P(?)");
    assert_eq!(v.log[1].drawn, vec!["?"]);
    assert_eq!(v.hands[0], list("????"));
    assert_eq!(g.bot_position().hands[0], list("????"));
    let mut v = v;
    v.hands[0] = g.hands[0].clone();
    assert_eq!(
        Game::from_public(g.settings.clone(), v, &[]).unwrap().hands[0],
        list("????")
    );
    let v = g.view(None, 2);
    assert_eq!(v.hands[0].len(), 2);
    assert_eq!(v.remaining, 5);
    assert_eq!(v.turn, 0);
    g.act(1, play("2")).unwrap();
    assert_eq!(g.rank, vec![1, 0]);
    assert_eq!(g.view(None, 2).hands[0], list("74KJ"));
    assert_eq!(
        g.score_sheet(&["a".into(), "b".into()]),
        "a:(74)\nb:(2)\na:D(K)4,P(J)\nb:2#"
    );
}

#[test]
fn repeated_pass_timeout_and_ranked_exit() {
    let mut g = pos(&["223", "33", "55", "7"], "");
    g.act(0, play("2")).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(2, play("5")).unwrap();
    g.act(3, Action::Leave).unwrap();
    g.act(0, Action::Timeout).unwrap();
    assert!(g.field.is_some());
    g.act(1, Action::Pass).unwrap();
    assert_eq!(g.turn, 2);
    assert!(g.field.is_none());
    g.act(2, play("5")).unwrap();
    assert_eq!(g.rank, vec![2]);
    g.act(0, Action::Pass).unwrap();
    g.act(1, Action::Pass).unwrap();
    assert_eq!(g.turn, 0);
    g.act(0, play("23")).unwrap();
    assert_eq!(g.rank, vec![2, 0, 1, 3]);
}

#[test]
fn declaration_and_recycling() {
    let mut g = pos(&["6327", "523"], "");
    g.act(
        0,
        Action::Play {
            cards: list("6"),
            jokers: vec![],
            factors: vec![
                Factor {
                    cards: list("2"),
                    ..Default::default()
                },
                Factor {
                    cards: list("3"),
                    ..Default::default()
                },
            ],
        },
    )
    .unwrap();
    assert_eq!(g.hands[0], list("7"));
    assert_eq!(g.log[0].text, "6=2*3");
    g.act(1, Action::Draw).unwrap();
    assert_eq!(g.log[1].drawn, list("2"));
    let before = serde_json::to_string(&g).unwrap();
    assert!(g.act(1, play("5")).is_err());
    assert!(g.act(1, play("23")).is_err());
    assert_eq!(serde_json::to_string(&g).unwrap(), before);
    g.act(1, Action::Pass).unwrap();
    assert_eq!(
        g.deck.iter().chain(&g.discard).cloned().collect::<Vec<_>>(),
        list("36")
    );
    g.act(0, Action::Draw).unwrap();
    g.act(0, play("37")).unwrap();
    assert!(g.finished());
}

#[test]
fn exponent_and_false_formula() {
    let mut g = pos(&["8A349", "T4J"], "23");
    let x = |s: &str, p: &str, e: &str| Action::Play {
        cards: list(s),
        jokers: vec![],
        factors: vec![Factor {
            cards: list(p),
            exponent: list(e),
            ..Default::default()
        }],
    };
    g.act(0, x("8A", "3", "4")).unwrap();
    assert_eq!(g.log[0].text, "8A=3^4");
    g.act(1, Action::Pass).unwrap();
    g.act(0, Action::Pass).unwrap();
    g.act(1, x("T", "J", "4")).unwrap();
    assert!(g.log[3].penalty);
    assert_eq!(g.log[3].drawn, list("233"));
}

#[test]
fn revolution_and_cut() {
    let mut g = pos(&["A729572", "A22933"], "");
    g.act(0, play("A729")).unwrap();
    assert!(g.revolution);
    g.act(1, play("A229")).unwrap();
    assert!(!g.log[1].penalty);
    g.act(0, Action::Pass).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(0, play("57")).unwrap();
    assert!(g.field.is_none());
    assert_eq!(g.turn, 0);
    assert!(g.revolution);
    assert_eq!(
        g.deck.iter().chain(&g.discard).cloned().collect::<Vec<_>>(),
        list("A729A22957")
    );
}

#[test]
fn jokers_and_large_values() {
    let mut g = pos(&["XX3", "X2"], "");
    assert!(g.act(0, play_x("X3", &[0])).is_err());
    g.act(0, play("X")).unwrap();
    assert!(g.field.is_none() && g.log[0].clear);
    assert_eq!(g.turn, 0);
    assert!(g.act(1, play("X")).is_err());
    assert!(g.act(1, Action::Pass).is_err());
    g.act(0, play("X")).unwrap();
    assert!(g.field.is_none() && g.log[1].clear);
    assert_eq!(g.turn, 0);
    let mut g = pos(&["K3", "X4", "X7"], "");
    g.act(0, play("K")).unwrap();
    g.act(1, play("X")).unwrap();
    assert_eq!(g.turn, 1);
    assert!(g.field.is_none() && g.log[1].clear);
    assert_eq!(g.discard.iter().cloned().collect::<Vec<_>>(), list("KX"));
    assert!(g.act(2, play("X")).is_err());
    let mut g = pos(&["KKKKKKKKKKK", "X2"], "");
    g.act(0, play("KKKKKKKKKKK")).unwrap();
    assert_eq!(g.log[0].value, "1313131313131313131313");
    assert!(g.log[0].penalty);
}

#[test]
fn repeated_joker_draws_and_departures_keep_the_order_of_bottom_places() {
    use qk_engine::events::Table;
    // The same physical joker comes back from the discard pile twice.
    let mut g = pos(&["X4", "X6", "7", "3", "2"], "");
    let mut table = Table::practice(&g, (0..5).map(|i| i.to_string()).collect()).unwrap();
    g.act(0, play("X")).unwrap();
    g.act(0, Action::Draw).unwrap();
    g.act(0, play("X")).unwrap();
    g.act(4, Action::Leave).unwrap();
    g.act(0, Action::Draw).unwrap();
    assert_eq!(g.view(Some(0), 0).single_jokers, 2);
    assert!(g.act(0, play("XX")).is_err());
    g.act(0, play("X")).unwrap();
    assert_eq!(g.turn, 1);
    assert_eq!(g.hands[0], list("4"));
    assert!(g.rank.is_empty());
    assert!(!g.active(0));
    assert!(g.active(1));
    let public = Game::from_public(g.settings.clone(), g.view(Some(1), 0), &[]).unwrap();
    assert!(!public.active(0));
    assert!(!public.active(4));
    assert!(public.active(1));
    assert!(g.act(0, Action::Leave).is_err());
    assert_eq!(g.view(Some(1), 0).single_jokers, 0);
    for i in 0..3 {
        if i > 0 {
            g.act(1, Action::Draw).unwrap();
        }
        g.act(1, play("X")).unwrap();
    }
    assert_eq!(g.turn, 2);
    assert!(!g.finished());
    g.act(2, play("7")).unwrap();
    assert_eq!(g.rank, [2, 3, 1, 0, 4]);
    assert_eq!(g.left, [4]);
    for m in &g.log {
        table.play_action(m.seat, m.action.clone()).unwrap();
        if m.disqualified {
            table = serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
            table.restore().unwrap();
            assert!(!table.active(m.seat));
        }
    }
    let record = table.record(g.settings.clone()).unwrap();
    assert_eq!(record.rank, g.rank);
    assert_eq!(serde_json::json!(record.log), serde_json::json!(g.log));
}

#[test]
fn non_joker_turns_break_the_streak_but_draws_do_not() {
    for interruption in [
        Action::Pass,
        Action::Timeout,
        play("4"),
        play("57"),
        play_x("5X", &[7]),
    ] {
        let mut g = pos(&["XXX457", "2"], "X");
        g.act(0, play("X")).unwrap();
        g.act(0, play("X")).unwrap();
        g.act(0, interruption).unwrap();
        if g.turn == 1 {
            g.act(1, Action::Pass).unwrap();
        }
        g.act(0, Action::Draw).unwrap();
        g.act(0, play("X")).unwrap();
        assert_eq!(g.turn, 0);
        assert_eq!(g.view(Some(0), 0).single_jokers, 1);
        assert!(!g.log.last().unwrap().disqualified);
    }
    let mut g = pos(&["XX", "XX", "2"], "");
    for seat in [0, 0, 1, 1] {
        g.act(seat, play("X")).unwrap();
    }
    assert_eq!(g.rank, [0, 1, 2]);
}

#[test]
fn classic_and_shape() {
    let mut g = Game::position(
        Settings::preset("classic"),
        vec![
            vec!["3h", "4h", "5h", "X", "7h", "X", "4s"]
                .into_iter()
                .map(String::from)
                .collect(),
            vec!["3s".into(), "Kh".into()],
        ],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(
        0,
        Action::Play {
            cards: g.hands[0][..5].to_vec(),
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert!(g.revolution);
    assert!(g.field.as_ref().unwrap().stair);
    g.act(1, Action::Pass).unwrap();
    g.act(0, play("X")).unwrap();
    g.act(
        1,
        Action::Play {
            cards: vec!["3s".into()],
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert!(g.field.is_none());
    assert_eq!(g.turn, 1);
}

#[test]
fn settings_roundtrip_and_modified_forces_unrated() {
    for name in ["standard", "beginner", "composite", "semiprime", "classic"] {
        let s = Settings::preset(name);
        let t: Settings = serde_json::from_value(serde_json::to_value(s.clone()).unwrap()).unwrap();
        assert_eq!(s, t);
        assert!(t.official());
        let g = Game::new(t, 5, None).unwrap();
        assert_eq!(g.hands.len(), 5);
    }
    let mut g = pos(&["44", "52"], "");
    g.settings.base = 14;
    assert!(!g.settings.official());
    g.act(0, play("44")).unwrap();
    assert_eq!(g.log[0].value, "60");
}

#[test]
fn branch_restores_draw_pass_queue_and_does_not_include_future_moves() {
    let mut g = pos(&["239", "58", "7"], "KQ");
    g.act(0, play("2")).unwrap();
    g.act(1, Action::Pass).unwrap();
    g.act(2, Action::Draw).unwrap();
    assert!(g.branch(3).is_err());
    let before = serde_json::to_value(&g).unwrap();
    g.act(2, play("7")).unwrap();
    g.act(0, Action::Leave).unwrap();
    g.act(1, Action::Leave).unwrap();
    assert!(g.finished());
    assert!(g.branch(g.log.len()).is_err());
    assert!(g.branch(usize::MAX).is_err());
    let source = serde_json::to_value(&g).unwrap();
    let mut branch = g.branch(3).unwrap();
    assert_eq!(serde_json::to_value(&branch).unwrap(), before);
    assert_eq!(branch.log.len(), 3);
    assert!(branch.drew);
    assert_eq!(branch.passed, vec![1]);
    assert!(branch.act(2, Action::Draw).is_err());
    branch.act(2, Action::Pass).unwrap();
    assert!(branch.field.is_none());
    assert_eq!(
        branch.discard.iter().cloned().collect::<Vec<_>>(),
        list("2")
    );
    assert_eq!(branch.turn, 0);
    assert_eq!(serde_json::to_value(&g).unwrap(), source);
}

#[test]
fn public_input_is_actor_specific_and_never_contains_future_cards() {
    let mut g = pos(&["J73", "X2"], "KQ");
    g.act(0, Action::Draw).unwrap();
    g.act(0, play("J")).unwrap();
    let s = g.settings.clone();
    let json = serde_json::to_string(&g.view(Some(1), 0)).unwrap();
    let actor = Game::from_public(s.clone(), serde_json::from_str(&json).unwrap(), &[]).unwrap();
    assert_eq!(actor.candidates(), g.candidates());
    assert_eq!(actor.hands[0], vec!["?"; 3]);
    assert_eq!(actor.log[0].text, "D(?)");
    let json = serde_json::to_string(&actor).unwrap();
    for card in ["K", "Q", "3", "7"] {
        assert!(!json.contains(&format!(r#""{card}""#)));
    }
    assert!(Game::from_public(s.clone(), g.view(Some(0), 0), &[]).is_err());
    assert!(Game::from_public(s.clone(), g.view(None, 0), &[]).is_err());
    assert!(Game::from_public(s.clone(), g.view(Some(1), 0), &[1, 1]).is_err());
    let mut v = g.view(Some(1), 0);
    v.remaining = usize::MAX;
    assert!(Game::from_public(s.clone(), v, &[]).is_err());
    g.act(1, Action::Leave).unwrap();
    assert!(Game::from_public(s, g.view(Some(0), 0), &[]).is_err());
}

#[test]
fn a_winning_immediate_cut_also_clears_the_replay_and_discard_pile() {
    for (cards, action) in [("57", play("57")), ("X7", play_x("X7", &[5]))] {
        let mut g = pos(&[cards, "4"], "");
        g.act(0, action).unwrap();
        assert!(g.finished());
        assert!(g.log[0].clear && g.log[0].out);
        assert!(g.field.is_none());
        assert_eq!(g.discard.iter().cloned().collect::<Vec<_>>(), list(cards));
        let review = g.review(1);
        assert!(review.view.field.is_none() && review.view.log[0].clear);
        assert_eq!(review.deck, list(cards));
    }
    let mut g = pos(&["XX", "4"], "");
    g.act(0, play("X")).unwrap();
    g.act(0, play("X")).unwrap();
    assert!(g.finished() && g.log[1].clear && g.log[1].out);
    assert_eq!(g.review(2).deck, list("XX"));
    assert!(g.field.is_none());

    let mut g = pos(&["57", "3", "4"], "");
    g.act(0, play("57")).unwrap();
    assert!(g.log[0].clear && !g.finished());
    assert_eq!(g.rank, [0]);
    assert_eq!(g.turn, 1);
}

#[test]
fn qk_and_revolution_are_not_cuts_and_special_numbers_with_factors_are_ordinary() {
    for (cards, expected, revolution) in [("QK", "1213", false), ("A729", "1729", true)] {
        let mut g = pos(&[cards, "K"], "");
        g.act(0, play(cards)).unwrap();
        assert!(g.finished() && !g.log[0].penalty && !g.log[0].clear);
        assert_eq!(g.field.unwrap().value, expected);
        assert_eq!(g.revolution, revolution);
    }
    for (left, rhs) in [("57", vec!["3", "A9"]), ("A729", vec!["7", "K", "A9"])] {
        let cards = left.to_owned() + &rhs.concat() + "4";
        let mut g = pos(&[&cards, "K"], "");
        let action = Action::Play {
            cards: list(left),
            jokers: vec![],
            factors: rhs
                .iter()
                .map(|p| Factor {
                    cards: list(p),
                    ..Default::default()
                })
                .collect(),
        };
        g.act(0, action).unwrap();
        assert!(!g.log[0].penalty && !g.log[0].clear && !g.revolution);
        assert_eq!(g.field.unwrap().cards, list(left));
        assert_eq!(g.turn, 1);
        assert_eq!(
            g.discard.iter().cloned().collect::<Vec<_>>(),
            list(&rhs.concat())
        );
    }
}

use qk_engine::{Action, Game, Settings};
use std::time::Instant;

#[test]
fn bot_replies_replay_and_totals() {
    for preset in ["standard", "beginner", "composite", "semiprime", "classic"] {
        let mut longest = 0;
        let mut g = Game::new(Settings::preset(preset), 3, Some(0)).unwrap();
        let total = g.hands.iter().map(Vec::len).sum::<usize>() + g.deck.len();
        for i in 0..60 {
            if g.finished() {
                break;
            }
            let started = Instant::now();
            let (a, ms) = g.bot(1 + i % 5);
            longest = longest.max(started.elapsed().as_millis());
            assert!(ms >= 500);
            g.act(g.turn, a).unwrap();
            assert!(g.hands.iter().map(Vec::len).sum::<usize>() + g.remaining() <= total);
            if i % 10 == 0 {
                let review = g.review(g.log.len());
                assert_eq!(review.view.hands, g.hands);
                assert_eq!(review.view.field, g.field);
                assert_eq!(review.view.turn, g.turn);
                assert_eq!(review.view.rank, g.rank);
                assert!((review.win_rates.iter().sum::<f32>() - 100.).abs() < 0.01);
            }
        }
        eprintln!("{preset}: {} actions, worst {longest}ms", g.log.len());
    }
}

#[test]
fn hidden_information_does_not_change_review_candidates() {
    let g = Game::new(Settings::default(), 2, Some(0)).unwrap();
    let expected = g.candidates();
    let mut other = g.clone();
    std::mem::swap(&mut other.hands[1][0], other.deck.front_mut().unwrap());
    assert_eq!(other.candidates(), expected);
}
#[test]
fn can_finish_with_a_factor_declaration() {
    let mut g = Game::position(
        Settings::default(),
        vec![vec!["8".into(), "2".into(), "3".into()], vec!["K".into()]],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let (a, _) = g.bot(4);
    assert!(matches!(a, Action::Play { .. }));
    g.act(0, a).unwrap();
    assert_eq!(g.rank[0], 0);
}
#[test]
fn policy_request_contains_no_private_values() {
    let mut g = Game::position(
        Settings::default(),
        vec![
            vec!["As".into(), "Kd".into()],
            vec!["5h".into(), "2c".into()],
        ],
        vec!["Qd".into(), "Tc".into()],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, Action::Draw).unwrap();
    g.act(0, Action::Pass).unwrap();
    let public = g.bot_position();
    let json = serde_json::to_string(&public).unwrap();
    for card in ["As", "Kd", "Qd", "Tc"] {
        assert!(!json.contains(card), "{card} leaked")
    }
    assert!(json.contains("5h"));
    assert_eq!(public.hands[0].len(), 3);
    assert_eq!(public.remaining(), 1);
    assert_eq!(public.candidates(), g.candidates());
}

#[test]
fn position_estimate_is_public_and_review_flags_a_missed_finish() {
    let mut g = Game::position(
        Settings::default(),
        vec![vec!["4".into(), "7".into()], vec!["Q".into(), "A".into()]],
        vec!["6".into()],
        None,
        0,
        false,
    )
    .unwrap();
    let mut alt = Game::position(
        Settings::default(),
        vec![vec!["7".into(), "9".into()], vec!["K".into(), "2".into()]],
        vec!["3".into()],
        None,
        0,
        false,
    )
    .unwrap();
    assert_eq!(g.win_history(), alt.win_history());
    g.act(0, Action::Pass).unwrap();
    let r = g.review(0);
    assert!(r.mistake);
    assert!(r.comment.contains("上がれる"));
    assert!(r.estimate.contains("bot"));
    assert_eq!(r.win_rates, g.win_history()[0]);
    alt.act(
        0,
        Action::Play {
            cards: vec!["7".into(), "9".into()],
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    assert_eq!(alt.win_history()[1], vec![100., 0.]);
    assert!(!alt.review(0).mistake);
}

#[test]
fn modified_multiplayer_review_and_history_share_one_public_model() {
    let settings = Settings {
        hand_size: 2,
        ..Settings::preset("beginner")
    };
    let mut game = Game::new(settings.clone(), 3, Some(1)).unwrap();
    let other = Game::new(settings, 3, Some(1)).unwrap();
    let start = game.review_at_level(0, 1);
    assert!(start.estimate.contains("bot対局"));
    assert!(!start.estimate.contains("概算"));
    assert_eq!(start.win_rates, other.win_history()[0]);
    game.act(2, Action::Leave).unwrap();
    game.act(1, Action::Leave).unwrap();
    let history = game.win_history();
    assert_eq!(history.len(), 3);
    assert_eq!(history[0], start.win_rates);
    assert_eq!(history[1][2], 0.);
    assert_eq!(history[2], vec![100., 0., 0.]);
    for (i, rates) in history.iter().enumerate() {
        let review = game.review(i);
        assert_eq!(review.estimate, start.estimate);
        assert_eq!(&review.win_rates, rates);
        assert!((rates.iter().sum::<f32>() - 100.).abs() < 0.001);
    }
}

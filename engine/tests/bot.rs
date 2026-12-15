use qk_engine::{Action, Game, Settings};
use std::time::Instant;

#[test]
fn bot_replies_replay_and_totals() {
    for preset in ["standard", "beginner", "semiprime", "classic"] {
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

use qk_engine::{Action, Game, Settings};

fn pos(a: &str, b: &str, deck: &str) -> Game {
    let h = |s: &str| s.chars().map(|c| c.to_string()).collect();
    Game::position(
        Settings::default(),
        vec![h(a), h(b)],
        h(deck),
        None,
        0,
        false,
    )
    .unwrap()
}
#[test]
fn immediate_prime_factor_and_draw() {
    let g = pos("623", "5", "");
    let s = g.solve().unwrap();
    assert_eq!(s.winner, Some(0));
    assert!(s.winning.iter().any(|a| a.notation() == "6=2*3"));
    assert!(s.winning.iter().any(|a| a.notation() == "263"));
    let s = pos("256223", "K", "").solve().unwrap();
    assert!(s.winning.iter().any(|a| a.notation() == "256=2^2^3"));
    let s = pos("4", "2", "3").solve().unwrap();
    assert_eq!(s.line.len(), 2);
    assert_eq!(s.best, Action::Draw);
    assert_eq!(s.winner, Some(0));
}
#[test]
fn the_third_joker_is_not_a_winning_move() {
    let mut g = pos("XXX", "2", "");
    let joker = Action::Play {
        cards: vec!["X".into()],
        jokers: vec![],
        factors: vec![],
    };
    g.act(0, joker.clone()).unwrap();
    g.act(0, joker.clone()).unwrap();
    assert!(!g.solve().unwrap().winning.contains(&joker));
    assert!(!g.candidates().contains(&joker));
    g.act(0, joker).unwrap();
    let review = g.review(2);
    assert!(review.mistake && review.comment.contains("失格"));
    assert!(review.candidates.is_empty());
}

#[test]
fn cycle_and_forced_loss() {
    let s = pos("4", "6", "").solve().unwrap();
    assert_eq!(s.winner, None);
    let s = pos("4", "7", "").solve().unwrap();
    assert_eq!(s.winner, Some(1));
    assert_eq!(s.line.len(), 2);
}

#[test]
fn a_forced_opponent_pass_still_loses_the_turn() {
    let g = pos("25", "4", "");
    let ordinary = g.solve().unwrap();
    assert_eq!(ordinary.winner, Some(0));
    assert_eq!(ordinary.line[1], Action::Pass);
    let restricted = g.solve_in_turn().unwrap();
    assert_eq!(restricted.winner, Some(1));
    assert!(restricted.winning.is_empty());
    assert_eq!(restricted.line.len(), 1);
    // A pass cycle also ends as soon as the turn changes.
    assert_eq!(pos("4", "6", "").solve_in_turn().unwrap().winner, Some(1));
}

#[test]
fn keep_turn_proofs_replay_without_an_opponent_move() {
    for (hand, deck) in [("573", ""), ("4", "3")] {
        let mut g = pos(hand, "K", deck);
        let proof = g.solve_in_turn().unwrap();
        assert_eq!(proof.winner, Some(0));
        assert_eq!(proof.line.len(), 2);
        if deck.is_empty() {
            assert_eq!(proof.best.notation(), "57");
        } else {
            assert_eq!(proof.best, Action::Draw);
        }
        assert!(proof.winning.contains(&proof.best));
        for action in proof.line {
            assert_eq!(g.turn, 0);
            g.act(0, action).unwrap();
        }
        assert_eq!(g.rank, [0, 1]);
    }
}

#[test]
fn the_empty_seat_is_only_for_single_turn_positions() {
    let start = |single_turn| {
        Game::position_with_turn_limit(
            Settings::default(),
            vec![vec!["5".into(), "7".into(), "3".into()], vec![]],
            vec![],
            None,
            0,
            false,
            single_turn,
        )
    };
    assert!(start(false).is_err());
    let mut game = start(true).unwrap();
    let solution = game.solve().unwrap();
    game.act(0, Action::Pass).unwrap();
    assert_eq!(game.rank, [1, 0]);
    assert_eq!(game.review(1).view.rank, game.rank);
    assert!(game.act(1, Action::Pass).is_err());
    let mut retry = game.branch(0).unwrap();
    for action in solution.line {
        retry.act(0, action).unwrap();
    }
    assert_eq!(retry.rank, [0, 1]);
    assert!(retry.hands[1].is_empty());
}

#[test]
fn a_solo_joker_can_keep_the_second_seat_on_turn() {
    let mut g = pos("K4", "X2", "");
    g.act(
        0,
        Action::Play {
            cards: vec!["K".into()],
            jokers: vec![],
            factors: vec![],
        },
    )
    .unwrap();
    let proof = g.solve_in_turn().unwrap();
    assert_eq!(proof.winner, Some(1));
    assert_eq!(proof.best.notation(), "X");
    for action in proof.line {
        g.act(1, action).unwrap();
    }
    assert_eq!(g.rank, [1, 0]);
}
#[test]
fn precise_small_graphs() {
    for (a, b, d) in [
        ("57A", "2", ""),
        ("25", "46", ""),
        ("97", "4", ""),
        ("448", "6", ""),
        ("4", "A", "23"),
        ("8A34", "5", ""),
        ("QK", "X", ""),
    ] {
        let mut g = pos(a, b, d);
        let s = g.solve().unwrap();
        eprintln!(
            "{a}/{b}/{d}: {:?} {:?}",
            s.winner,
            s.line.iter().map(Action::notation).collect::<Vec<_>>()
        );
        for m in s.line {
            g.act(g.turn, m).unwrap();
        }
        assert_eq!(g.rank.first().copied(), s.winner);
    }
}
#[test]
fn forced_57_and_large_composite() {
    let s = pos("573", "K", "").solve().unwrap();
    assert_eq!(s.best.notation(), "57");
    let s = pos("327682A5", "K", "").solve().unwrap();
    assert!(s.winning.iter().any(|a| a.notation() == "32768=2^A5"));
    assert!(s.winning.iter().any(|a| a.notation() == "8762523A"));
}
#[test]
fn bigger_puzzles_use_bounded_search_and_wide_numbers() {
    let mut g = pos("KKKQ243273569", "K", "");
    let s = g.solve().unwrap();
    assert!(s
        .winning
        .iter()
        .any(|a| a.notation() == "KKKQ=2^4*3*273569"));
    g.act(0, s.best).unwrap();
    assert!(g.finished());
    let g = pos("4", "K", "723456789TJQKA");
    assert_eq!(g.solve().unwrap().winner, Some(0));
    assert!(pos("4", "K", "723456789TJQKA2").solve().is_err());
}

#[test]
fn divisible_by_three_still_requires_checking_all_equations_before_a_draw() {
    let mut g = pos("A2345678", "K", "7");
    let proof = g.solve().unwrap();
    assert_eq!(proof.line.len(), 2);
    assert_eq!(proof.best, Action::Draw);
    for a in proof.line {
        g.act(g.turn, a).unwrap();
    }
    assert_eq!(g.rank.first(), Some(&0));
    let mut g = pos("A23456789", "K", "7");
    let proof = g.solve().unwrap();
    assert_eq!(proof.line.len(), 1);
    assert!(matches!(&proof.best,Action::Play{factors,..} if !factors.is_empty()));
    g.act(0, proof.best).unwrap();
    assert_eq!(g.rank.first(), Some(&0));
}

#[test]
fn a_long_defence_and_a_joker_in_a_wide_hand_have_concrete_proofs() {
    // Ordering joker substitutions last avoids spending the whole search
    // budget on X=1, which makes every permutation a multiple of three.
    let mut g = pos("XA23456789J", "K", "");
    let proof = g.solve().unwrap();
    assert_eq!(proof.line.len(), 1);
    g.act(0, proof.best).unwrap();
    assert_eq!(g.rank[0], 0);

    let mut g = pos("48", "9", "8TQKJ23");
    let proof = g.solve().unwrap();
    assert_eq!(proof.winner, Some(1));
    assert_eq!(proof.line.len(), 10);
    for action in proof.line {
        g.act(g.turn, action).unwrap();
    }
    assert_eq!(g.rank, [1, 0]);
}

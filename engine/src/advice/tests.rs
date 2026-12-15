use super::repertoire::book;
use super::strategy::signature;
use super::tactics::{plausible, recycled};
use super::*;
use crate::Settings;
use rand::{rngs::StdRng, SeedableRng};

fn cards(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}
fn play(s: &str) -> Action {
    Action::Play {
        cards: cards(s),
        jokers: vec![],
        factors: vec![],
    }
}

#[test]
fn recall_is_finite_and_every_stored_sequence_is_prime() {
    let mut sizes = [0; 6];
    let mut lengths = [0; 22];
    let mut seen = std::collections::HashSet::new();
    for p in book() {
        assert!(
            qk_math::is_prime(&num_bigint::BigUint::from(p.value)),
            "{}",
            p.text
        );
        assert!(seen.insert(&p.text));
        sizes[p.level as usize] += 1;
        lengths[p.text.len()] += 1;
    }
    eprintln!("book entries by level {sizes:?}, by width {lengths:?}");
    assert!(lengths[1..].iter().all(|n| *n > 0));
    assert!(sizes[1..].iter().all(|n| *n > 0));
}

#[test]
fn public_recycling_only_predicts_the_next_card_after_unknown_draws() {
    let mut g = Game::position(
        Settings::default(),
        vec![cards("579"), cards("324")],
        cards("2"),
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("57")).unwrap();
    assert_eq!(recycled(&g.bot_position()), None);
    g.act(0, Action::Draw).unwrap();
    assert_eq!(recycled(&g.bot_position()), Some("5".into()));
    g.act(0, Action::Pass).unwrap();
    g.act(1, Action::Draw).unwrap();
    assert_eq!(recycled(&g.bot_position()), Some("7".into()));
}

#[test]
fn strongest_player_knows_an_opening_plan_and_a_long_group() {
    let mut rng = StdRng::seed_from_u64(1732);
    let g = Game::position(
        Settings::default(),
        vec![cards("J9JKK746759"), cards("QK43A22TQA8")],
        cards("23"),
        None,
        0,
        false,
    )
    .unwrap();
    let best = &g.review(0).candidates[0];
    assert!(best.reason.contains("KKJ"), "{best:?}");
    assert!(best.reason.contains("57"), "{best:?}");
    assert_eq!(
        signature(best.action.used()),
        signature(g.bot_with_rng(5, &mut rng).0.used())
    );
    let long = &book().iter().find(|p| p.text.len() == 20).unwrap().text;
    let mut g = Game::position(
        Settings::default(),
        vec![cards(long), cards("2")],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    let a = g.bot_with_rng(5, &mut rng).0;
    assert_eq!(a.used().len(), 20);
    g.act(0, a).unwrap();
    assert_eq!(g.rank[0], 0);
}

#[test]
fn long_response_uses_small_divisor_tests_but_accepts_the_risk() {
    // The table needs a legal 9-card play; construct one from the book.
    let lead = &book()
        .iter()
        .find(|p| p.text.len() == 9 && p.value < 1_000_000_000)
        .unwrap()
        .text;
    let mut h = cards(lead);
    h.push("J".into());
    let mut g = Game::position(
        Settings::default(),
        vec![h, cards("KQ4567995822")],
        vec![],
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play(lead)).unwrap();
    let mut rng = StdRng::seed_from_u64(1729);
    assert!(challenge(&g, 3, &mut rng).is_none());
    let mut correct = 0;
    let mut misses = 0;
    for _ in 0..100 {
        if let Some(a) = challenge(&g, 5, &mut rng) {
            let v = g.evaluate(1, &a).unwrap();
            assert!(plausible(v.field.value.parse().unwrap(), 5));
            if v.penalty {
                misses += 1
            } else {
                correct += 1
            };
        }
    }
    assert!(correct > 0 && misses > 0);
}

#[test]
fn a_deliberate_replenishment_is_judged_by_the_normal_rules() {
    let mut g = Game::position(
        Settings::default(),
        vec![cards("AA34967KJQT"), cards("986654223Q7")],
        cards("A23JTQ7849652"),
        None,
        0,
        false,
    )
    .unwrap();
    g.act(0, play("AA3")).unwrap();
    g.act(1, Action::Draw).unwrap();
    let public = g.bot_position();
    assert!(replenish(&public, 4, 0).is_none());
    let guess = replenish(&public, 5, 0).unwrap();
    assert_eq!(guess.used().len(), 12);
    g.act(1, guess).unwrap();
    assert!(g.log[2].penalty);
    assert_eq!(g.hands[1].len(), 24);
    assert!(g.review(2).comment.contains("カマトト"));
}

fn fixture(preset: &str, hand: &str, opponent: &str, field: &str, rev: bool) -> Game {
    Game::position(
        Settings::preset(preset),
        vec![cards(hand), cards(opponent)],
        vec![],
        (!field.is_empty()).then(|| crate::Field {
            seat: 1,
            cards: cards(field),
            jokers: vec![],
            value: String::new(),
            stair: false,
        }),
        0,
        rev,
    )
    .unwrap()
}

#[test]
fn official_specials_and_equations_are_shared_by_play_bot_review_and_solver() {
    for preset in ["standard", "beginner", "extended", "semiprime"] {
        for (hand, field, pattern) in [
            ("57", "", "57"),
            ("X7", "", "57"),
            ("A729", "", "A729"),
            ("823", "", "8=2^3"),
            ("573A9", "23", "57=3*A9"),
            ("A7297KA9", "A499", "A729=7*K*A9"),
            ("X", "X", "X"),
        ] {
            let g = fixture(preset, hand, "K", field, false);
            let action = crate::cards::assemble(&g.hands[0], pattern).unwrap();
            let mut manual = g.clone();
            manual.act(0, action.clone()).unwrap();
            assert_eq!(manual.rank, [0, 1], "{preset} {pattern}");
            let public = Game::from_public(g.settings.clone(), g.view(Some(0), 0), &[]).unwrap();
            assert!(public.candidates().contains(&action), "{preset} {pattern}");
            let shown = g.review(0).candidates;
            // Some hands have more than six equally short wins.
            assert!(
                shown.iter().any(|c| c.action == action)
                    || shown.len() == 6
                        && shown.iter().all(|c| c.action.used().len() == hand.len()),
                "{preset} {pattern}: {shown:?}"
            );
            let proof = g.solve().unwrap();
            assert_eq!(proof.winner, Some(0), "{preset} {pattern}");
            assert!(
                proof.winning.contains(&action),
                "{preset} {pattern} {proof:?}"
            );
            let mut played = g.clone();
            played.act(0, public.bot(5).0).unwrap();
            assert_eq!(played.rank, [0, 1], "{preset} {pattern}");
        }
        let game = fixture(preset, "QK", "7", "", false);
        let is_prime_mode = preset != "semiprime";
        assert_eq!(game.candidates().contains(&play("QK")), is_prime_mode);
        assert_eq!(
            game.solve().unwrap().winning.contains(&play("QK")),
            is_prime_mode
        );
    }
}

#[test]
fn candidate_advice_tracks_actual_effects_and_available_draws() {
    let game = fixture("standard", "QK44", "237", "", false);
    let advice = ranked(&game, 5)
        .into_iter()
        .find(|(_, c)| c.text == "QK")
        .unwrap()
        .1;
    assert!(advice.reason.contains("切り札"), "{advice:?}");
    let rev = fixture("standard", "QK44", "237", "", true);
    let advice = ranked(&rev, 5)
        .into_iter()
        .find(|(_, c)| c.text == "QK")
        .unwrap()
        .1;
    assert!(!advice.reason.contains("切り札"), "{advice:?}");

    let g = fixture("standard", "A4274", "3", "", false);
    let formula = crate::cards::assemble(&g.hands[0], "A4=2*7").unwrap();
    assert!(!super::strategy::unanswerable(&g, &formula));
    let mut after = g.clone();
    after.act(0, formula).unwrap();
    after.act(1, Action::Draw).unwrap();
    after.act(1, play("23")).unwrap();
    assert_eq!(after.rank, [1, 0]);

    let mut g = fixture("standard", "X4", "K", "X", true);
    g.act(0, Action::Pass).unwrap();
    assert!(g.review(0).comment.contains("ジョーカー"));
}

#[test]
fn the_revolution_card_does_not_reserve_a_larger_counter_after_flipping() {
    let g = fixture("standard", "A729KJQJ", "A23456789", "", false);
    let item = ranked(&g, 5)
        .into_iter()
        .find(|(_, c)| c.text == "A729")
        .unwrap()
        .1;
    assert!(!item.reason.contains("同じ枚数で返す切り札"), "{item:?}");
}

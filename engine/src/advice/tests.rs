use super::repertoire::book;
use super::strategy::signature;
use super::tactics::recycled;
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
    // Cumulative sizes are part of the five published difficulty levels.
    for i in 1..=5 {
        sizes[i] += sizes[i - 1];
    }
    assert_eq!(sizes, [0, 46, 152, 622, 1805, 2629]);
    assert!(book().iter().all(|p| p.level < 5 || p.text.len() > 4));
}

// Only a complete family earns the discount. Count each prefix once via A or 1.
fn memorized(words: &std::collections::HashSet<String>, endings: &str) -> usize {
    let families = words
        .iter()
        .filter_map(|word| word.strip_suffix(&endings[..1]))
        .filter(|stem| {
            endings
                .chars()
                .all(|c| words.contains(&format!("{stem}{c}")))
        })
        .count();
    words.len() - 3 * families
}

#[test]
fn recall_groups_related_primes_and_learns_one_order_before_variants() {
    let mut levels = std::collections::HashMap::new();
    for name in ["prime", "basic"] {
        for (level, text) in crate::events::bot::patterns(name).unwrap() {
            if text.contains('=') || matches!(text.as_str(), "X" | "57" | "A729") {
                continue;
            }
            levels
                .entry(text.as_str())
                .and_modify(|l: &mut u8| *l = (*l).min(*level))
                .or_insert(*level);
        }
    }
    // Include tactical primes once, at the first level where they appear.
    let totals = [1, 2, 3, 4, 5].map(|level| levels.values().filter(|&&l| l <= level).count());
    assert_eq!(totals, [57, 157, 630, 1839, 2685]);
    let patterns = levels.keys().map(|s| s.to_string()).collect();
    assert_eq!(memorized(&patterns, "A379"), 2055);
    let values = levels
        .keys()
        .map(|s| {
            crate::cards::number(&cards(s), &mut &[][..], 10)
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(memorized(&values, "1379"), 1899);
    for (level, group) in [
        (1, "QK TK 9J 8J 6K TA T3 T7 T9 82A 823 827 829"),
        (2, "2J 3J 3K A9A A93 A97 A99 AT3 AT9 9T3 9T9"),
        (
            2,
            "88A 883 887 QTA QT7 QT9 QTK KKJ KQK KJJ KTJ JQJ TJJ KJQJ KTQJ",
        ),
        (3, "642A 24683 86423 443KJQJ"),
        (4, "TJK"),
        (5, "2TQJ68A 2TQJ683 2TQJ687 2TQJ689"),
    ] {
        for text in group.split_whitespace() {
            assert_eq!(levels[text], level, "{text}");
        }
    }
    // By level n every n-card hand that makes a prime has its strongest order.
    let mut strongest = std::collections::HashMap::new();
    for p in book().iter().filter(|p| p.text.len() <= 4) {
        let mut ranks = p.text.as_bytes().to_vec();
        ranks.sort();
        let entry = strongest.entry(ranks).or_insert(p);
        if p.value > entry.value {
            *entry = p;
        }
    }
    for (ranks, p) in strongest {
        assert!(usize::from(p.level) <= ranks.len(), "{}", p.text);
    }
}

#[test]
fn tactical_patterns_and_product_tables_check_out() {
    for name in ["basic", "composite", "products"] {
        for (_, pattern) in crate::events::bot::patterns(name).unwrap() {
            if matches!(pattern.as_str(), "X" | "57" | "A729") {
                continue;
            }
            let hand: Vec<_> = pattern
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|r| if r == '0' { 'X' } else { r }.to_string())
                .collect();
            let Action::Play {
                cards,
                jokers,
                factors,
            } = crate::cards::assemble(&hand, pattern).unwrap()
            else {
                unreachable!()
            };
            let mut xs = jokers.as_slice();
            let number = crate::cards::number(&cards, &mut xs, 10).unwrap();
            if factors.is_empty() {
                assert!(qk_math::is_prime(&number), "{pattern}");
            } else {
                assert!(
                    crate::cards::expression(&number, &factors, &mut xs, 10).unwrap(),
                    "{pattern}"
                );
            }
            assert!(xs.is_empty());
        }
    }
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

    let mut correct = 0;
    let mut misses = 0;
    for _ in 0..100 {
        let (a, ms) = g.bot_with_rng(5, &mut rng);
        if matches!(a, Action::Play { .. }) {
            assert!(ms >= 2000);
            let v = g.evaluate(1, &a).unwrap();
            let n = v.field.value.parse::<u128>().unwrap();
            assert!([2, 3, 5, 7, 11, 13, 17, 19, 23].iter().all(|d| n % d != 0));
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
    assert_eq!(crate::events::bot::play(&g, 5, 57).unwrap().0, Action::Draw);
    g.act(1, Action::Draw).unwrap();
    let (guess, _) = crate::events::bot::play(&g, 5, 57).unwrap();
    assert_ne!(crate::events::bot::play(&g, 4, 57).unwrap().0, guess);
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
fn intro_plays_a_soft_legal_reply_in_both_directions_and_takes_a_finish() {
    for (id, hand, field, reversed, expected) in [
        ("standard", "2357QK", "", false, "2"),
        ("beginner", "357J", "2", false, "3"),
        ("standard", "357J", "K", true, "J"),
        ("standard", "457QK", "23", false, "47"),
        ("standard", "57", "23", false, "57"),
        ("standard", "X", "X", false, "X"),
        ("standard", "47", "", false, "47"),
        ("standard", "QK", "23", false, "QK"),
        ("semiprime", "469T", "4", false, "6"),
        ("semiprime", "469T", "T", true, "9"),
        ("semiprime", "QA", "", false, "QA"),
        ("composite", "4226833", "", false, "4=2^2"),
        ("composite", "4226833", "4", false, "6=2*3"),
        ("composite", "422", "", false, "4=2^2"),
        ("classic", "4489K", "", false, "4"),
        ("classic", "489K", "7", false, "9"),
        ("classic", "489J", "K", true, "J"),
        ("classic", "44", "", false, "44"),
    ] {
        let game = fixture(id, hand, "7", field, reversed);
        let action = crate::events::bot::play(&game, 1, 57).unwrap().0;
        let want = crate::cards::assemble(&game.hands[0], expected).unwrap();
        assert_eq!(action, want, "{id} {hand} on {field}");
        assert!(!game.evaluate(0, &action).unwrap().penalty);
    }
}

#[test]
fn intro_stops_favoring_soft_plays_after_the_opening() {
    // Keep each hand and seed fixed across the end of the first 24 actions.
    for (id, hand, seed, soft) in [
        ("standard", "2357QK", 110, "2"),
        ("beginner", "2357QK", 200, "2"),
        ("semiprime", "469T", 120, "4"),
        ("composite", "4226833", 57, "4=2^2"),
    ] {
        let mut game = fixture(id, hand, "7", "", false);
        let expected = crate::cards::assemble(&game.hands[0], soft).unwrap();
        for _ in 0..24 {
            game.act(game.turn, Action::Pass).unwrap();
        }
        let choose = |g: &Game| crate::events::bot::play(g, 1, seed).unwrap().0;
        assert_eq!(choose(&game), expected, "{id}");
        for _ in 0..2 {
            game.act(game.turn, Action::Pass).unwrap();
        }
        let next = choose(&game);
        assert!(matches!(next, Action::Play { .. }), "{id}");
        assert_ne!(next, expected, "{id}");
        assert!(!game.evaluate(0, &next).unwrap().penalty);
    }
}

#[test]
fn classic_intro_can_lead_a_single_where_easy_plays_a_pair() {
    let game = fixture("classic", "4469K", "357", "", false);
    let choose = |level| crate::events::bot::play(&game, level, 10).unwrap().0;
    assert_eq!(choose(1), play("4"));
    assert_eq!(choose(2), play("44"));
}

#[test]
fn introductory_number_bots_play_before_drawing_and_only_pass_when_stuck() {
    for (preset, hand) in [
        ("standard", "357QK"),
        ("beginner", "357QK"),
        ("semiprime", "469T"),
        ("composite", "42283"),
    ] {
        let choose = |game: &Game| crate::events::bot::play(game, 1, 57).unwrap().0;
        let mut playable = fixture(preset, hand, "7", "", false);
        playable.deck.push_back("J".into());
        assert!(matches!(choose(&playable), Action::Play { .. }), "{preset}");

        let mut stuck = fixture(preset, "A", "7", "", false);
        assert_eq!(choose(&stuck), Action::Pass, "{preset}");
        stuck.deck.push_back("J".into());
        assert_eq!(choose(&stuck), Action::Draw, "{preset}");
    }
}

#[test]
fn a_master_can_go_out_after_a_pass_or_retake_a_four_card_field() {
    for (hand, field, pattern) in [
        ("443KJQJ", "", "443KJQJ"),
        ("443KJQJ", "2347", "KJQJ"),
        ("KKTAK", "QK", "KK=TA*K"),
        ("5QJ6A783", "4QK", "5QJ=6A7*83"),
    ] {
        let mut g = fixture("standard", hand, "A2345678", field, false);
        let expected = crate::cards::assemble(&g.hands[0], pattern).unwrap();
        let (response, _) = crate::events::bot::play(&g, 5, 57).unwrap();
        assert_eq!(response, expected);
        g.act(0, response).unwrap();
        assert!(!g.log[0].penalty);
        if pattern == "KJQJ" {
            g.act(1, Action::Pass).unwrap();
            g.act(0, play("443")).unwrap();
        }
        assert_eq!(g.rank, [0, 1]);
    }
}

#[test]
fn a_response_can_reserve_a_longer_finish_with_a_split_face_card() {
    // Q23 beats 757 and leaves 842AAA, the memorized 842AJ with J split into AA.
    let g = fixture("standard", "43A22QA8A", "KT4689", "757", false);
    let (response, _) = crate::events::bot::play(&g, 5, 57).unwrap();
    assert_eq!(response, play("Q23"));
    assert_eq!(g.review(0).candidates[0].action, response);
}

#[test]
fn a_semiprime_response_checks_the_quotient_up_to_31() {
    // The master rules out TT6 = 2 × 31 × 163 and finds 11 × 97.
    let g = fixture("semiprime", "TJ7J6T", "347", "943", false);
    let (response, _) = crate::events::bot::play(&g, 5, 2108).unwrap();
    assert_eq!(response, play("T67"));
    assert!(!g.evaluate(0, &response).unwrap().penalty);

    // TKJ = 7 × 41 × 353. Both factors of the quotient are beyond the limit.
    let g = fixture("semiprime", "JKTTKK", "347", "943", false);
    let (response, _) = crate::events::bot::play(&g, 5, 0).unwrap();
    assert_eq!(response, play("TKJ"));
    assert!(g.evaluate(0, &response).unwrap().penalty);
}

#[test]
fn learners_pass_instead_of_guessing_a_five_card_response() {
    for id in ["standard", "beginner", "semiprime", "composite"] {
        let game = fixture(id, "KKQTJ3", "7", "22223", false);
        for level in 1..=2 {
            let (response, _) = crate::events::bot::play(&game, level, 57).unwrap();
            assert_eq!(response, Action::Pass, "{id} level {level}");
        }
    }
}

#[test]
fn classic_preserves_a_joker_but_stops_a_last_card() {
    for (hand, opponent, field, expected) in [
        ("44X6", "579", "", "44"),
        ("4X6", "7", "3", "X"),
        ("844X", "7", "3", "8"),
        ("3X6", "7", "5", "X"),
        ("3X6", "789", "5", "6"),
    ] {
        let game = fixture("classic", hand, opponent, field, false);
        assert_eq!(
            crate::events::bot::play(&game, 5, 57).unwrap().0,
            play(expected),
            "{hand}"
        );
    }
}

#[test]
fn classic_can_hold_the_spade_three_or_cut_a_joker_with_it() {
    for (field, expected) in [("5c", "3h"), ("X", "3s")] {
        let game = Game::position(
            Settings::preset("classic"),
            vec![vec!["3s".into(), "3h".into(), "6s".into()], cards("79")],
            vec![],
            Some(crate::Field {
                seat: 1,
                cards: vec![field.into()],
                jokers: vec![],
                value: String::new(),
                stair: false,
            }),
            0,
            true,
        )
        .unwrap();
        let (action, _) = crate::events::bot::play(&game, 5, 57).unwrap();
        assert_eq!(action.used(), [&expected.to_string()]);
    }
}

#[test]
fn composite_only_accepts_factored_composites_and_the_three_specials() {
    use crate::cards::assemble;
    let settings = Settings::preset("composite");
    assert_eq!(settings.preset_label(), "合成数大富豪");
    assert!(settings.allow.is_empty() && settings.factors);
    for pattern in ["A", "7", "6", "A2", "7=7", "6=6", "6=2*2", "A2=3*4"] {
        let g = fixture("composite", "AA22667347", "K", "", false);
        let action = assemble(&g.hands[0], pattern).unwrap();
        assert!(g.evaluate(0, &action).unwrap().penalty, "{pattern}");
        assert!(!g.candidates().contains(&action));
        let mut next = g;
        next.act(0, action).unwrap();
        assert!(next.log[0].penalty && next.field.is_none(), "{pattern}");
        assert_eq!(next.turn, 1);
    }
    for (pattern, value, clear, revolution) in [
        ("6=2*3", "6", false, false),
        ("8=2^3", "8", false, false),
        ("X", "X", true, false),
        ("57", "57", true, false),
        ("A729", "1729", false, true),
        ("57=3*A9", "57", false, false),
        ("A729=7*K*A9", "1729", false, false),
    ] {
        let mut g = fixture("composite", "6238X57A729KA9", "K", "", false);
        let action = assemble(&g.hands[0], pattern).unwrap();
        g.act(0, action).unwrap();
        assert!(!g.log[0].penalty, "{pattern}");
        assert_eq!(g.log[0].value, value);
        assert_eq!(g.log[0].clear, clear);
        assert_eq!(g.revolution, revolution);
    }
}

#[test]
fn composite_bot_and_review_use_equations_even_after_a_settings_change() {
    for modified in [false, true] {
        let mut g = fixture("composite", "933", "K", "", false);
        if modified {
            g.settings.penalty = 1;
        }
        let win = crate::cards::assemble(&g.hands[0], "9=3*3").unwrap();
        assert_eq!(g.candidates(), std::slice::from_ref(&win));
        assert_eq!(g.review(0).candidates[0].action, win);
        assert_eq!(crate::events::bot::play(&g, 5, 57).unwrap().0, win);
        let mut wrong = g.clone();
        wrong.act(0, play("9")).unwrap();
        assert!(wrong.log[0].penalty);
        g.act(0, win).unwrap();
        assert_eq!(g.rank, [0, 1]);
    }
}

#[test]
fn official_specials_and_equations_are_shared_by_play_bot_review_and_solver() {
    for preset in ["standard", "beginner", "composite", "semiprime"] {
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
        let is_prime_mode = matches!(preset, "standard" | "beginner");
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
    assert!(g.review(0).comment.contains("Xの1枚出し"));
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

#[test]
fn the_review_repertoire_does_not_expand_during_a_stalemate() {
    let mut g = fixture("standard", "KJQJ", "7", "", false);
    for _ in 0..34 {
        g.act(g.turn, Action::Pass).unwrap();
    }
    let intro = g.review_at_level(34, 1);
    assert!(intro.candidates.iter().all(|c| c.text != "KJQJ"));
    let queen = intro.candidates.iter().find(|c| c.text == "QK").unwrap();
    assert!(queen.reason.contains("1213"));
    let next = g.review_at_level(34, 2);
    assert!(next.candidates.iter().any(|c| c.text == "KJQJ"));
    let even = fixture("standard", "883", "7", "", false);
    assert!(even
        .review_at_level(0, 1)
        .candidates
        .iter()
        .all(|c| c.text != "883"));
    assert!(even
        .review_at_level(0, 2)
        .candidates
        .iter()
        .any(|c| c.text == "883"));
}

#[test]
fn a_review_line_really_sheds_our_hand_without_secret_values() {
    let mut g = fixture("standard", "X57QK", "QK", "7", false);
    g.act(0, Action::Pass).unwrap();
    let review = g.review_at_level(0, 2);
    assert!(review.mistake);
    let x = review.candidates.iter().find(|c| c.text == "X").unwrap();
    assert_eq!(x.line, [play("X"), play("57"), play("QK")]);
    let scan = g.review_decisions(&[0], 2);
    assert_eq!(scan[0].comment, review.comment);
    assert_eq!(scan[0].suggestion.as_ref().unwrap().line, x.line);
    let mut table = g.at(0);
    for a in &x.line {
        assert_eq!(table.turn, 0);
        table.act(table.turn, a.clone()).unwrap();
    }
    assert_eq!(table.rank, [0, 1]);

    let qk = fixture("standard", "QK572", "KJ", "", false);
    let intro = qk.review_at_level(0, 1);
    let lead = intro.candidates.iter().find(|c| c.text == "QK").unwrap();
    assert_eq!(lead.line, [play("QK"), Action::Pass, play("57"), play("2")]);

    let mut classic = fixture("classic", "83", "K", "5", false);
    let review = classic.review(0);
    let eight = review.candidates.iter().find(|c| c.text == "8").unwrap();
    assert_eq!(eight.line, [play("8"), play("3")]);
    for a in &eight.line {
        classic.act(0, a.clone()).unwrap();
    }
    assert_eq!(classic.rank, [0, 1]);
}

#[test]
fn a_conditional_line_includes_every_pass_and_can_finish_with_an_equation() {
    let start = |a: &str, b: &str, deck: &str| {
        Game::position(
            Settings::default(),
            // The introductory bot also knows 823 as a plain prime. Use
            // 422 so that the last play still requires a factorization.
            vec![cards("QK422"), cards(a), cards(b)],
            cards(deck),
            Some(crate::Field {
                seat: 1,
                cards: cards("23"),
                jokers: vec![],
                value: String::new(),
                stair: false,
            }),
            0,
            false,
        )
        .unwrap()
    };
    let mut game = start("J456", "QK", "3K7");
    let other = start("XQK5", "29", "9J6");
    let choices = game.review_at_level(0, 1).candidates;
    assert_eq!(
        serde_json::to_value(&choices).unwrap(),
        serde_json::to_value(other.review_at_level(0, 1).candidates).unwrap()
    );
    let c = choices.iter().find(|c| c.text == "QK").unwrap();
    let closing = crate::cards::assemble(&game.hands[0], "4=2^2").unwrap();
    assert_eq!(c.line, [play("QK"), Action::Pass, Action::Pass, closing]);
    assert!(c.reason.contains("パス"));
    for a in &c.line {
        game.act(game.turn, a.clone()).unwrap();
    }
    assert_eq!(game.rank, [0]);
}

#[test]
fn review_distinguishes_partial_replenishment_from_bad_arithmetic() {
    let start = |hand: &str| {
        Game::position(
            Settings::default(),
            vec![cards(hand), cards("KJ")],
            cards("X5"),
            None,
            0,
            false,
        )
        .unwrap()
    };
    let mut g = start("56789JQ");
    let formula = crate::cards::assemble(&g.hands[0], "56=7*8*9*J").unwrap();
    g.act(0, formula).unwrap();
    assert_eq!(g.log[0].drawn.len(), 2);
    let review = g.review_at_level(0, 1);
    assert!(!review.mistake);
    assert!(review.comment.contains("カマトト"));
    assert!(review.comment.contains("7枚から9枚"));

    let mut g = start("8224");
    let wrong = crate::cards::assemble(&g.hands[0], "8=2^2").unwrap();
    g.act(0, wrong).unwrap();
    let review = g.review_at_level(0, 1);
    assert!(review.mistake);
    assert!(review.comment.contains("左辺は8、右辺の積は4"));

    let mut g = start("642");
    g.act(0, play("64")).unwrap();
    let review = g.review_at_level(0, 1);
    assert!(review.mistake);
    assert!(review.comment.contains("2×32"));
}

#[test]
fn recorded_numbers_get_card_aware_explanations_even_on_the_last_move() {
    for (preset, hand, pattern, field, rev, clue) in [
        ("standard", "347", "347", "", false, "並べ替えた743も素数"),
        ("standard", "QK", "QK", "", false, "最大の素数"),
        ("standard", "KKJ", "KKJ", "", false, "最大の素数"),
        ("standard", "T3", "T3", "", false, "四つ子素数"),
        ("standard", "K", "K", "", false, "ジョーカーだけ"),
        ("standard", "43", "43", "", false, "1・3・7"),
        ("standard", "AX", "A3", "", false, "ジョーカーを3"),
        ("standard", "A3", "A3", "AA", false, "双子素数"),
        ("standard", "23", "23", "47", true, "47より小さい23"),
        ("standard", "A729", "A729", "", true, "革命が戻り"),
        ("standard", "57", "57", "", false, "3×19"),
        (
            "composite",
            "573A9",
            "57=3*A9",
            "",
            false,
            "57では場は流れません",
        ),
        ("composite", "823", "8=2^3", "", false, "右辺を含めて3枚"),
        (
            "composite",
            "A6222",
            "A6=2^2^2",
            "",
            false,
            "右辺を含めて5枚",
        ),
        ("semiprime", "49", "49", "", false, "7×7"),
        ("classic", "8", "8", "", false, "8切り"),
    ] {
        let mut g = fixture(preset, hand, "K", field, rev);
        let a = crate::cards::assemble(&g.hands[0], pattern).unwrap();
        g.act(0, a).unwrap();
        let d = &g.review_decisions(&[0], 1)[0];
        assert!(!d.mistake && g.log[0].out, "{pattern}: {}", d.comment);
        assert!(d.comment.contains(clue), "{pattern}: {}", d.comment);
        assert!(d.comment.contains("上がりました"), "{}", d.comment);
    }
}

#[test]
fn recorded_penalties_explain_the_number_even_when_another_play_wins() {
    for (declaration, clue) in [
        ("9823", "11の倍数です（1001チェック：814）"),
        ("47AA", "7の倍数です（1001チェック：707）"),
        ("A3A3", "13の倍数です（1001チェック：312）"),
        ("234A24", "1001チェック：-110"),
        ("A23", "各桁の和が6"),
        ("25", "末尾が5"),
        ("49", "平方数"),
        ("A", "1は素数ではありません"),
    ] {
        let mut g = fixture("standard", declaration, "QK", "", false);
        g.act(0, play(declaration)).unwrap();
        assert!(g.log[0].penalty);
        let d = &g.review_decisions(&[0], 1)[0];
        assert!(d.comment.contains(clue), "{declaration}: {}", d.comment);
    }
}

#[test]
fn draw_comments_use_the_dealt_card_and_prove_absence_including_equations() {
    for (hand, deck, clue) in [
        ("4", "67", "ドローしましたが、出せる札がありませんでした"),
        ("4", "76", "47 で上がれる"),
        ("42", "2", "4=2×2"),
        ("4", "X", "上がれる"),
    ] {
        let mut g = Game::position(
            Settings::default(),
            vec![cards(hand), cards("KJ")],
            cards(deck),
            None,
            0,
            false,
        )
        .unwrap();
        g.act(0, Action::Draw).unwrap();
        g.act(0, Action::Pass).unwrap();
        let batch = g.review_decisions(&[0, 1], 1);
        assert!(
            batch[0].comment.contains(clue),
            "{hand} {deck}: {}",
            batch[0].comment
        );
        assert_eq!(batch[0].comment, g.review_at_level(0, 1).comment);
        if deck == "67" {
            assert!(batch[1].comment.contains("ドロー後も出せる札がありません"));
        } else {
            assert!(!batch[1].comment.contains("出せる札がありません"));
        }
    }
}

#[test]
fn permutations_respect_face_cards_and_the_required_order() {
    // 743 can be made into 347, but that would lose to 541.
    let mut g = fixture("standard", "743", "K", "54A", false);
    g.act(0, play("743")).unwrap();
    assert!(!g.review_decisions(&[0], 1)[0].comment.contains("347"));
    let mut g = fixture("standard", "J3", "K", "", false);
    g.act(0, play("J3")).unwrap();
    assert!(g.review_decisions(&[0], 1)[0].comment.contains("311"));
}

#[test]
fn product_comments_distinguish_missing_factors_and_too_many_prime_factors() {
    for (preset, declaration, clue) in [
        ("composite", "6", "2×3"),
        ("semiprime", "8", "2×2×2"),
        ("semiprime", "43", "43は素数です"),
    ] {
        let mut g = fixture(preset, declaration, "K", "", false);
        g.act(0, play(declaration)).unwrap();
        let d = &g.review_decisions(&[0], 1)[0];
        assert!(d.comment.contains(clue), "{declaration}: {}", d.comment);
    }
}

#[test]
fn review_never_confuses_a_search_limit_with_a_forced_pass() {
    let mut g = fixture("standard", "2222444466668888Q", "K", "", false);
    g.act(0, Action::Pass).unwrap();
    let d = &g.review_decisions(&[0], 1)[0];
    assert!(!d.comment.contains("出せる札がありません"));
}

#[test]
fn third_solo_joker_is_explained_as_disqualification_instead_of_a_cut() {
    let mut g = fixture("standard", "X4", "K", "", false);
    for _ in 0..2 {
        g.act(0, play("X")).unwrap();
        g.act(0, Action::Draw).unwrap();
    }
    g.act(0, play("X")).unwrap();
    let row = &g.review_decisions(&[4], 1)[0];
    assert!(row.mistake && row.comment.contains("失格"));
    assert!(!row.comment.contains("場を流しました"));
}

use super::*;
use crate::stats::{finish, profile, read};
use qk_engine::{Factor, Settings};

fn members() -> Db {
    let mut db = Db::default();
    for uid in ["a", "b"] {
        db.users.insert(
            uid.into(),
            User {
                id: uid.into(),
                handle: uid.into(),
                created: now(),
                ..Default::default()
            },
        );
    }
    db
}

fn cards(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}

fn position(hand: &str, deck: &str) -> Game {
    Game::position(
        Settings::default(),
        vec![cards(hand), cards("3")],
        cards(deck),
        None,
        0,
        false,
    )
    .unwrap()
}

fn play(s: &str) -> Action {
    Action::Play {
        cards: cards(s),
        jokers: vec![],
        factors: vec![],
    }
}

fn result(db: &mut Db, game: &Game) -> Value {
    assert!(game.finished());
    let id = db.stats.games.len().to_string();
    finish(db, &id, game, &["a".into(), "b".into()], false)
}

fn has(row: &Value, name: &str) -> bool {
    row["achievements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == name)
}

#[test]
fn catalog_hides_only_two_and_shows_earned_badges_in_profiles() {
    let mut db = members();
    let prior = db.stats.awards.entry("a".into()).or_default();
    prior.insert("グロタンディーク".into(), 123);
    let catalog = read(&db, "b", "stats.awards", &json!({})).unwrap();
    let badges = catalog.as_array().unwrap();
    assert_eq!(badges.len(), 23);
    assert_eq!(
        badges
            .iter()
            .filter(|a| a["name"] == "？？？" && a["description"] == "隠し実績")
            .count(),
        2
    );
    assert!(
        badges
            .iter()
            .any(|a| a["name"] == "グロタンディーク" && a["count"] == 1 && a["at"].is_null())
    );
    assert_eq!(profile(&db, "a")["awards"], json!({"グロタンディーク":123}));
}

#[test]
fn configured_presets_award_without_changing_the_book_and_discovery_is_global() {
    for preset in PRESETS {
        let mut db = members();
        db.users.get_mut("a").unwrap().favorite = "3".into();
        let mut game = position("3", "");
        game.settings = Settings {
            hand_size: 1,
            allow: vec!["prime".into()],
            ..Settings::preset(preset)
        };
        game.act(0, play("3")).unwrap();
        let outcome = result(&mut db, &game);
        assert_eq!(
            outcome["a"]["achievements"],
            json!([
                "初めての出会い",
                "新種発見",
                "初勝利",
                "推しとの対面",
                "瞬殺",
                "ノードロー",
                "メルセンヌ",
                "フェルマー"
            ])
        );
        assert_eq!(outcome["b"]["achievements"], json!(["沈黙"]));
        assert_eq!(outcome["a"]["hnp"], json!([]));
        assert_eq!(outcome["a"]["discoveries"], json!([]));
        assert_eq!(db.stats.logs["a"][0].kind, "custom");
        let mut db: Db = serde_json::from_value(json!(db)).unwrap();
        assert_eq!(result(&mut db, &game)["a"]["achievements"], json!([]));
        let mut standard = position("3", "");
        standard.act(0, Action::Timeout).unwrap();
        standard.act(1, play("3")).unwrap();
        let later = result(&mut db, &standard);
        assert!(!has(&later["b"], "新種発見"));
        assert_eq!(later["b"]["discoveries"], json!(["3"]));
    }
}

#[test]
fn classic_and_guest_custom_wins_cannot_trigger_awards() {
    let mut db = members();
    let mut game = Game::new(Settings::preset("classic"), 2, Some(0)).unwrap();
    game.act(1, Action::Leave).unwrap();
    let outcome = result(&mut db, &game);
    assert_eq!(outcome["a"]["achievements"], json!([]));
    assert_eq!(outcome["b"]["achievements"], json!([]));
    let mut custom = (*db.stats.games[0]).clone();
    custom.preset = "custom".into();
    custom.id = "custom".into();
    db.stats.games.push(custom.into());
    crate::stats::transfer(&mut db, "a");
    assert_eq!(profile(&db, "a")["awards"], json!({}));
    let mut game = position("2", "");
    game.act(0, play("2")).unwrap();
    let outcome = result(&mut db, &game);
    assert!(has(&outcome["a"], "初勝利"));
    assert!(!has(&outcome["a"], "フェルマー"));
}

#[test]
fn two_cards_requires_both_orders_of_37_and_73() {
    assert_eq!(SHORT_PRIMES.len(), 42);
    for last in ["37", "73"] {
        let mut collection = Collection::default();
        for number in SHORT_PRIMES.iter().filter(|n| *n != last) {
            collection.add(number, true);
        }
        let mut earned = HashSet::new();
        collection.check(&mut earned);
        assert!(!earned.contains(&Pairs));
        collection.add(last, true);
        collection.check(&mut earned);
        assert!(earned.contains(&Pairs));
    }
}

#[test]
fn two_cards_needs_all_single_digit_primes_and_hundred_counts_distinct_values() {
    let mut collection = Collection::default();
    for number in SHORT_PRIMES.iter().filter(|n| n.len() > 1) {
        collection.add(number, true);
    }
    assert_eq!(collection.short.len(), 38);
    for n in ["2", "3", "5"] {
        collection.add(n, true);
    }
    collection.add("7", false);
    let mut earned = HashSet::new();
    collection.check(&mut earned);
    assert!(!earned.contains(&Pairs));
    collection.add("7", true);
    collection.check(&mut earned);
    assert!(earned.contains(&Pairs));
    let mut collection = Collection::default();
    for n in (2..)
        .map(|n| n.to_string())
        .filter(|s| crate::social::valid_prime(s))
        .take(99)
    {
        collection.add(&n, false);
        collection.add(&n, false);
    }
    collection.check(&mut earned);
    assert!(!earned.contains(&Hundred));
    collection.add("997", false);
    collection.check(&mut earned);
    assert!(earned.contains(&Hundred));
}

#[test]
fn long_prime_jokers_and_ordinary_single_joker() {
    let mut game = position("2A47483647", "");
    game.act(0, play("2A47483647")).unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "大きな一手"));
    assert!(has(&outcome["a"], "メルセンヌ"));
    assert!(!has(&outcome["a"], "フェルマー"));
    let mut game = position("XX", "");
    game.act(
        0,
        Action::Play {
            cards: cards("XX"),
            jokers: vec![1, 7],
            factors: vec![],
        },
    )
    .unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "道化の宣言"));
    assert!(has(&outcome["a"], "フェルマー"));
    assert!(!has(&outcome["a"], "メルセンヌ"));
    let mut game = position("X", "");
    game.act(0, play("X")).unwrap();
    assert_eq!(
        result(&mut members(), &game)["a"]["achievements"],
        json!(["初勝利", "瞬殺", "ノードロー"])
    );
}

#[test]
fn successful_equations_use_actual_tower_levels_and_factor_rows() {
    let factor = |s: &str| Factor {
        cards: cards(s),
        ..Default::default()
    };
    let mut game = position("7682233", "");
    game.act(
        0,
        Action::Play {
            cards: cards("768"),
            jokers: vec![],
            factors: vec![
                Factor {
                    exponent: cards("2"),
                    tower: vec![cards("3")],
                    ..factor("2")
                },
                factor("3"),
            ],
        },
    )
    .unwrap();
    let outcome = result(&mut members(), &game);
    for badge in ["三段", "等式の美", "瞬殺"] {
        assert!(has(&outcome["a"], badge));
    }
    assert!(!has(&outcome["a"], "素因数の行列"));
    assert!(!has(&outcome["a"], "初めての出会い"));
    let mut game = position("3222222", "");
    game.act(
        0,
        Action::Play {
            cards: cards("32"),
            jokers: vec![],
            factors: vec![factor("2"); 5],
        },
    )
    .unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "素因数の行列"));
    assert!(!has(&outcome["a"], "三段"));
}

#[test]
fn revolution_and_restoration_are_separate_transitions() {
    let mut game = position("A729A729", "");
    game.act(0, play("A729")).unwrap();
    game.act(1, Action::Pass).unwrap();
    game.act(0, play("A729")).unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "革命家"));
    assert!(has(&outcome["a"], "革命返し"));
    assert!(!has(&outcome["a"], "瞬殺"));
    let mut game = position("57", "");
    game.act(0, play("57")).unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "グロタンディーク"));
    assert!(!has(&outcome["a"], "初めての出会い"));
}

#[test]
fn failed_plays_require_the_entire_hand_and_the_full_penalty() {
    for (hand, deck, doubled) in [("44", "23", true), ("44", "2", false), ("442", "23", false)] {
        let mut game = position(hand, deck);
        game.act(0, play("44")).unwrap();
        game.act(1, Action::Leave).unwrap();
        let outcome = result(&mut members(), &game);
        assert_eq!(has(&outcome["a"], "倍増"), doubled);
        assert!(!has(&outcome["a"], "ノードロー"));
        assert!(!has(&outcome["a"], "懲りない人"));
    }
    let mut game = position("4", "23");
    game.act(0, play("4")).unwrap();
    game.act(1, Action::Timeout).unwrap();
    game.act(0, play("4")).unwrap();
    game.act(1, play("3")).unwrap();
    let mut db = members();
    let outcome = result(&mut db, &game);
    assert!(has(&outcome["a"], "懲りない人"));
    assert!(has(&outcome["a"], "沈黙"));
    let badges = read(&db, "a", "stats.awards", &json!({})).unwrap();
    assert!(
        badges
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["name"] == "懲りない人" && a["at"].is_number())
    );
}

#[test]
fn last_draw_only_counts_on_the_same_turn() {
    for (deck, pass, last) in [("3", false, true), ("37", false, false), ("3", true, false)] {
        let mut game = position("2", deck);
        game.act(0, Action::Draw).unwrap();
        if pass {
            game.act(0, Action::Timeout).unwrap();
            game.act(1, Action::Timeout).unwrap();
        }
        game.act(0, play("23")).unwrap();
        let outcome = result(&mut members(), &game);
        assert_eq!(has(&outcome["a"], "海底"), last);
        assert!(!has(&outcome["a"], "ノードロー"));
        assert!(!has(&outcome["a"], "瞬殺"));
    }
}

#[test]
fn timeouts_require_three_in_one_winning_game() {
    let mut db = members();
    for (timeouts, win) in [(2, true), (3, false), (3, true)] {
        let mut game = position("2", "");
        for _ in 0..timeouts {
            game.act(0, Action::Timeout).unwrap();
            game.act(1, Action::Timeout).unwrap();
        }
        if win {
            game.act(0, play("2")).unwrap();
        } else {
            game.act(0, Action::Leave).unwrap();
        }
        let outcome = result(&mut db, &game);
        assert_eq!(has(&outcome["a"], "寝落ち"), win && timeouts >= 3);
    }
}

#[test]
fn shared_prime_goes_to_the_first_play_even_when_the_other_player_wins() {
    let mut game = position("35", "");
    game.act(0, play("3")).unwrap();
    game.act(1, Action::Pass).unwrap();
    game.act(0, Action::Timeout).unwrap();
    game.act(1, play("3")).unwrap();
    let outcome = result(&mut members(), &game);
    assert!(has(&outcome["a"], "新種発見"));
    assert!(!has(&outcome["a"], "沈黙"));
    assert!(!has(&outcome["b"], "新種発見"));
    assert!(has(&outcome["b"], "初勝利"));
}

#[test]
fn short_primes_combine_across_tables_but_not_from_custom_games_or_jokers() {
    let mut db = members();
    // Use J and K instead of AA and A3, and only one of AK and J3.
    let recipes = "J K A7 A9 J3 23 29 2J 3A 37 3J 3K 4A 43 47 53 59 6A 67
                   6K 7A 73 79 83 89 8J 97 9J TA T3 T7 T9 TK Q7 QK KA K7 K9";
    for recipe in recipes.split_whitespace() {
        let mut game = position(recipe, "");
        game.act(0, play(recipe)).unwrap();
        result(&mut db, &game);
    }
    for n in ["2", "3", "5"] {
        let mut game = position(n, "");
        game.settings.hand_size = 1;
        game.act(0, play(n)).unwrap();
        result(&mut db, &game);
    }
    crate::stats::encounter(&mut db, "a", "custom", "7", "7", "/math");
    let mut game = position("X3", "");
    game.settings.base = 2;
    game.act(
        0,
        Action::Play {
            cards: cards("X3"),
            jokers: vec![1],
            factors: vec![],
        },
    )
    .unwrap();
    assert_eq!(game.log[0].value, "7");
    assert!(!has(&result(&mut db, &game)["a"], "2枚の達人"));
    assert!(!db.stats.awards["a"].contains_key("2枚の達人"));
    let mut game = position("7", "");
    game.act(0, play("7")).unwrap();
    assert!(has(&result(&mut db, &game)["a"], "2枚の達人"));
}

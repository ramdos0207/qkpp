//! A deterministic paired test. Each policy sees both seats of every deal.
//! Run cargo run --release -p qk-engine --example tournament -- 100
use qk_engine::{Action, Factor, Game, Settings};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};

#[derive(Default, Copy, Clone)]
struct Results {
    wins: usize,
    steps: usize,
    draws: usize,
    attempts: usize,
    hits: usize,
    errors: usize,
    trumps: usize,
    cuts: usize,
    formulas: usize,
    long_plays: usize,
    long_hits: usize,
    opening_attempts: usize,
    opening_hits: usize,
    speculative_responses: usize,
}

fn deal(i: usize) -> Game {
    let mut rng = StdRng::seed_from_u64(57 + i as u64);
    let mut deck = vec!["X".to_string(), "X".to_string()];
    for r in "A23456789TJQK".chars() {
        for s in "shdc".chars() {
            deck.push(format!("{r}{s}"));
        }
    }
    deck.shuffle(&mut rng);
    let hands = vec![deck.drain(..11).collect(), deck.drain(..11).collect()];
    Game::position(Settings::default(), hands, deck, None, 0, false).unwrap()
}

// The alternative tries the same small divisors as the master, without
// checking primality. Play all eleven even if no permutation passes.
fn all_in(hand: &[String], seed: u64) -> Action {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut cards = hand.to_vec();
    let mut jokers = vec![];
    for _ in 0..32 {
        cards.shuffle(&mut rng);
        jokers.clear();
        let mut value = 0u128;
        for card in &cards {
            let rank = if card == "X" {
                let x = rng.gen_range(1..=13);
                jokers.push(x);
                u128::from(x)
            } else {
                "0A23456789TJQK"
                    .find(char::from(card.as_bytes()[0]))
                    .unwrap() as u128
            };
            value = value * if rank < 10 { 10 } else { 100 } + rank;
        }
        if [2, 3, 5, 7, 11, 13, 17, 19, 23]
            .iter()
            .all(|&n| !value.is_multiple_of(n))
        {
            break;
        }
    }
    Action::Play {
        cards,
        jokers,
        factors: vec![],
    }
}

// Paired test of deliberately doubling on the lead. Use the same decks and
// per-operation RNG stream in both arms. The only override is operation zero.
fn doubling(rounds: usize) {
    let mut pairs = [[[0; 2]; 2]; 2];
    let mut hits = 0;
    let mut tested = 0;
    let mut excluded = 0;
    let mut same = 0;
    for i in 3_000_000.. {
        if tested == rounds {
            break;
        }
        let game = deal(i);
        // Observable proxy for a poor starting hand. Exclude every deal
        // with a finish or a full continuation in the top six suggestions.
        let options = game.review(0).candidates;
        if options.iter().any(|c| {
            !c.line.is_empty() || matches!(&c.action, Action::Play { cards, factors, .. }
                if cards.len() + factors.iter().map(|f| f.cards.len() + f.exponent.len()).sum::<usize>() == 11)
        }) {
            continue;
        }
        tested += 1;
        let mut rng = StdRng::seed_from_u64(1729 + i as u64);
        let usual = game.bot_with_rng(5, &mut rng).0;
        let h = &game.hands[0];
        // Intentionally wrong but syntactically valid. The nine-card
        // exponent always makes equality with the single left card impossible.
        let double = Action::Play {
            cards: h[..1].to_vec(),
            jokers: vec![1; h.iter().filter(|c| *c == "X").count()],
            factors: vec![Factor {
                cards: h[1..2].to_vec(),
                exponent: h[2..].to_vec(),
                ..Default::default()
            }],
        };
        let mut winners = vec![];
        for (arm, first) in [usual, double, all_in(h, 57 + i as u64)]
            .into_iter()
            .enumerate()
        {
            let mut g = game.clone();
            let mut stream = rng.clone();
            g.act(0, first).unwrap();
            if arm == 2 {
                hits += usize::from(g.finished());
            } else if arm == 1 {
                assert!(g.log[0].penalty && g.hands[0].len() == 22);
                assert_eq!(
                    g.bot_position().hands[0]
                        .iter()
                        .filter(|c| *c != "?")
                        .count(),
                    11
                );
            } else if g.log[0].penalty && g.hands[0].len() == 22 {
                same += 1;
            }
            for _ in 1..150 {
                if g.finished() {
                    break;
                }
                let a = g.bot_with_rng(5, &mut stream).0;
                g.act(g.turn, a).unwrap();
            }
            if let Some(&winner) = g.rank.first() {
                winners.push(winner)
            }
        }
        if let [usual, double, attempt] = winners[..] {
            pairs[0][usual][double] += 1;
            pairs[1][usual][attempt] += 1;
        } else {
            excluded += 1
        }
    }
    println!("eligible={tested} excluded={excluded} usual_also_doubled={same}");
    println!("all_in_immediate_wins={hits}");
    for (name, counts) in ["double", "all_in"].iter().zip(pairs) {
        println!(
            "{name} both={} usual_only={} alternative_only={} neither={}",
            counts[0][0], counts[0][1], counts[1][0], counts[1][1]
        );
    }
}

fn main() {
    let rounds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    if std::env::args().nth(2).as_deref() == Some("double") {
        return doubling(rounds);
    }
    if let Some((first, second)) = std::env::args().nth(2).and_then(|pair| {
        pair.split_once('-')
            .and_then(|(a, b)| Some((a.parse::<u8>().ok()?, b.parse::<u8>().ok()?)))
    }) {
        for i in 0..rounds {
            let mut game = deal(i);
            let mut rng = StdRng::seed_from_u64(1729 + i as u64);
            for _ in 0..150 {
                if game.finished() {
                    break;
                }
                let level = if game.turn == 0 { first } else { second };
                let action = game.bot_with_rng(level, &mut rng).0;
                game.act(game.turn, action).unwrap();
            }
            println!(
                "\n# {}\n{}",
                i,
                game.score_sheet(&[format!("先手{first}"), format!("後手{second}")])
            );
        }
        return;
    }
    let mut results = [Results::default(); 6];
    println!("pair,games,wins_a,wins_b,unfinished,first_wins,mean_actions");
    for a in 1..=4 {
        for b in a + 1..=5 {
            let mut wins = [0; 6];
            let (mut incomplete, mut first, mut length) = (0, 0, 0);
            for i in 0..rounds {
                let original = deal(i);
                for levels in [[a, b], [b, a]] {
                    let mut g = original.clone();
                    let mut rng = StdRng::seed_from_u64(1729 + i as u64);
                    for _ in 0..150 {
                        let t = g.turn;
                        let bot = levels[t];
                        let s = &mut results[bot];
                        s.steps += 1;
                        let (action, _) = g.bot_with_rng(bot as u8, &mut rng);
                        let size = g.hands[t].len();
                        let opening = !g
                            .log
                            .iter()
                            .any(|r| r.seat == t && matches!(r.action, Action::Play { .. }));
                        let reply = g.field.is_some();
                        g.act(t, action).unwrap();
                        let row = g.log.last().unwrap();
                        if let Action::Play { cards, factors, .. } = &row.action {
                            if cards.len() >= 9 {
                                s.long_plays += 1;
                                s.long_hits += usize::from(!row.penalty);
                            }
                            if reply && row.penalty {
                                s.speculative_responses += 1;
                            }
                            if cards.len() == size && size >= 7 {
                                if opening {
                                    s.opening_attempts += 1;
                                    s.opening_hits += usize::from(!row.penalty);
                                }
                                s.attempts += 1;
                                if !row.penalty {
                                    s.hits += 1
                                }
                            }
                            if row.penalty {
                                s.errors += 1
                            }
                            if row.clear {
                                s.cuts += 1
                            }
                            if !factors.is_empty() {
                                s.formulas += 1
                            }
                            if cards.len() >= 4
                                && cards
                                    .iter()
                                    .all(|c| "TJQKX".contains(c.chars().next().unwrap()))
                            {
                                s.trumps += 1
                            }
                        } else if row.action == Action::Draw {
                            s.draws += 1
                        }
                        if g.finished() {
                            break;
                        }
                    }
                    length += g.log.len();
                    if let Some(winner) = g.rank.first() {
                        results[levels[*winner]].wins += 1;
                        wins[levels[*winner]] += 1;
                        first += usize::from(*winner == 0);
                    } else {
                        incomplete += 1;
                    }
                }
            }
            println!(
                "{a}-{b},{},{},{},{incomplete},{first},{:.1}",
                2 * rounds,
                wins[a],
                wins[b],
                length as f32 / (rounds * 2) as f32
            );
        }
    }
    println!("level,wins,steps,draws,all_in,success,errors,trumps,cuts,formulas,long_plays,long_hits,opening_all_in,opening_hits,reply_fouls");
    for (i, s) in results.iter().enumerate().skip(1) {
        println!(
            "{i},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            s.wins,
            s.steps,
            s.draws,
            s.attempts,
            s.hits,
            s.errors,
            s.trumps,
            s.cuts,
            s.formulas,
            s.long_plays,
            s.long_hits,
            s.opening_attempts,
            s.opening_hits,
            s.speculative_responses
        );
    }
}

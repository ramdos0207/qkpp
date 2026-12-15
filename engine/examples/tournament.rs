//! A deterministic paired test. Each policy sees both seats of every deal.
//! Run cargo run --release -p qk-engine --example tournament -- 100
use qk_engine::{Action, Game, Settings};
use rand::{rngs::StdRng, seq::SliceRandom, SeedableRng};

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

fn main() {
    let rounds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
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

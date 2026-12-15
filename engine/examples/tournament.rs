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
                        g.act(t, action).unwrap();
                        let row = g.log.last().unwrap();
                        if let Action::Play { cards, factors, .. } = &row.action {
                            if cards.len() == size && size >= 7 {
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
    println!("level,wins,steps,draws,all_in,success,errors,trumps,cuts,formulas");
    for (i, s) in results.iter().enumerate().skip(1) {
        println!(
            "{i},{},{},{},{},{},{},{},{},{}",
            s.wins, s.steps, s.draws, s.attempts, s.hits, s.errors, s.trumps, s.cuts, s.formulas
        );
    }
}

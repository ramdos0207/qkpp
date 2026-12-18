//! Compare adjacent official bots on both sides of each deal. Also check that
//! the two lowest levels can finish against themselves with short plays.
//! cargo run --locked --release -p qk-engine --example bot_ratings -- 2000
//! Use `2000 0 standard --all` for all pairings of the standard preset.
use qk_engine::events::{bot::Policy, Bundle, Table};
use rand::{rngs::StdRng, Rng, SeedableRng};

#[derive(Clone, Copy, Default)]
struct Stats {
    games: usize,
    wins: usize,
    steps: usize,
    longest: usize,
}

fn play(mut table: Table, levels: [u8; 2], deal: u64, stats: &mut Stats) {
    let mut rng = StdRng::seed_from_u64(1729 + deal);
    while !table.finished() {
        let seat = table.turn();
        let (input, _) = table
            .bot_turn_in_room(seat, levels[seat], rng.gen(), &Policy::Auto, true)
            .unwrap();
        if levels[seat] <= 2 && input.id == "play" {
            assert!(input.cards["cards"].len() <= 4, "deal {deal} {levels:?}");
        }
        table.act(seat, table.revision(), input, 0).unwrap();
    }
    let winner = match table.ranks() {
        [1, 2] => 0,
        [2, 1] => 1,
        ranks => panic!("deal {deal} {levels:?} ended with {ranks:?}"),
    };
    stats.games += 1;
    stats.wins += usize::from(levels[winner] > levels[1 - winner]);
    stats.steps += table.revision();
    stats.longest = stats.longest.max(table.revision());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let rounds: u64 = args.next().unwrap_or_else(|| "100".into()).parse().unwrap();
    let start: u64 = args.next().unwrap_or_else(|| "0".into()).parse().unwrap();
    let presets = args
        .next()
        .unwrap_or_else(|| "standard,beginner,composite,semiprime,classic".into());
    assert!(rounds > 0);
    let mut pairs = vec![(1, 1), (2, 2), (1, 2), (2, 3), (3, 4), (4, 5)];
    if let Some(flag) = args.next() {
        assert_eq!(flag, "--all");
        pairs.extend([(1, 3), (1, 4), (1, 5), (2, 4), (2, 5), (3, 5)]);
    }
    println!("preset,low,high,games,higher_wins,elo_gap,steps,max_steps");
    for id in presets.split(',') {
        let bundle = Bundle::builtin(id).unwrap();
        let mut results = vec![Stats::default(); pairs.len()];
        for deal in start..start + rounds {
            let table = Table::new(
                bundle.clone(),
                vec!["A".into(), "B".into()],
                57 + deal,
                Some(0),
            )
            .unwrap();
            for (&(lo, hi), stats) in pairs.iter().zip(&mut results) {
                play(table.clone(), [lo, hi], deal, stats);
                if lo != hi {
                    play(table.clone(), [hi, lo], deal, stats);
                }
            }
        }
        for (&(lo, hi), stats) in pairs.iter().zip(results) {
            let Stats {
                games,
                wins,
                steps,
                longest,
            } = stats;
            let score = if lo == hi {
                ",".to_owned()
            } else {
                let gap = 400.0 * ((wins as f64 + 0.5) / ((games - wins) as f64 + 0.5)).log10();
                format!("{wins},{gap:.1}")
            };
            println!("{id},{lo},{hi},{games},{score},{steps},{longest}");
        }
    }
}

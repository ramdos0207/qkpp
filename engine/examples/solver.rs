//! Reproducible coverage check for forced lines and bounded searches.
//! cargo run --release -p qk-engine --example solver
use qk_engine::{Action, Game, Settings};
use std::time::Instant;

fn cards(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}

fn main() {
    let samples = [
        ("4", "2", "3"),
        ("4", "A", "23"),
        ("573", "K", ""),
        ("57A2", "K", ""),
        ("327682A5", "K", ""),
        ("KKKQ243273569", "K", ""),
        ("8462", "7", "3"),
        ("AA8886", "7", "3"),
        ("2468TQ", "K", "3"),
        ("234567", "K", "9"),
        ("2345679", "K", "A"),
        ("2345679T", "K", "A"),
        ("A2345678", "K", "7"),
        ("A23456789", "K", "7"),
        ("A23456789TJ", "K", "7"),
        ("A23456789TJQK", "K", "7"),
        ("8XQ", "K4", ""),
        ("444666", "45", "23"),
        ("444666", "46", "23"),
        ("58T", "4X", "66"),
        ("8TQ2", "4X", "66"),
        ("4", "K", "723456789TJQKA"),
        ("48", "9", "8TQKJ23"),
    ];
    println!("mine,cpu,deck,elapsed_ms,winner,line");
    for (a, b, d) in samples {
        let mut g = Game::position(
            Settings::default(),
            vec![cards(a), cards(b)],
            cards(d),
            None,
            0,
            false,
        )
        .unwrap();
        let start = Instant::now();
        let proof = g.solve();
        let ms = start.elapsed().as_millis();
        if let Ok(s) = proof {
            let winner = s.winner.map_or("draw".into(), |w| w.to_string());
            let mut line = vec![];
            for action in s.line {
                line.push(if action == Action::Draw {
                    "D".into()
                } else {
                    action.notation()
                });
                g.act(g.turn, action).unwrap();
            }
            assert_eq!(s.winner, g.rank.first().copied());
            println!("{a},{b},{d},{ms},{winner},{}", line.join(" / "));
        } else {
            println!("{a},{b},{d},{ms},limit,");
        }
    }
}

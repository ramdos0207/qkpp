//! Generate a finite set of long primes, independently of any deal.
//! cargo run --release -p qk-engine --example repertoire > rules/bots/repertoire.ts
use num_bigint::BigUint;
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use std::collections::BTreeSet;

fn encode(cards: &[u8]) -> String {
    cards
        .iter()
        .map(|&n| b"0A23456789TJQK"[n as usize] as char)
        .collect()
}

fn number(cards: &[u8]) -> u128 {
    cards
        .iter()
        .fold(0, |v, &n| v * if n < 10 { 10 } else { 100 } + n as u128)
}

fn possible(cards: &[u8]) -> bool {
    let mut count = [0u8; 14];
    for &r in cards {
        count[r as usize] += 1;
    }
    count.iter().map(|n| n.saturating_sub(4)).sum::<u8>() <= 2
        && !cards.iter().sum::<u8>().is_multiple_of(3)
}

// Descending permutations of face cards. One strong prime per multiset.
fn strongest(cards: &mut Vec<u8>, left: &mut [usize; 4]) -> Option<String> {
    if left.iter().all(|n| *n == 0) {
        return qk_math::is_prime(&BigUint::from(number(cards))).then(|| encode(cards));
    }
    for i in (0..4).rev() {
        if left[i] == 0 {
            continue;
        }
        if left.iter().sum::<usize>() == 1 && i % 2 == 0 {
            continue;
        }
        left[i] -= 1;
        cards.push(i as u8 + 10);
        let result = strongest(cards, left);
        cards.pop();
        left[i] += 1;
        if result.is_some() {
            return result;
        }
    }
    None
}

fn trumps(width: usize) -> Vec<String> {
    let mut result = vec![];
    for t in 0..=6 {
        for j in 0..=6 {
            for q in 0..=6 {
                if t + j + q > width {
                    continue;
                }
                let k = width - t - j - q;
                let mut counts = [t, j, q, k];
                if counts.iter().map(|n| n.saturating_sub(4)).sum::<usize>() > 2
                    || (10 * t + 11 * j + 12 * q + 13 * k).is_multiple_of(3)
                {
                    continue;
                }
                if let Some(s) = strongest(&mut Vec::new(), &mut counts) {
                    result.push(s);
                }
            }
        }
    }
    // Natural order here is descending numeric order, independent of ASCII.
    result.sort_by_cached_key(|s| {
        std::cmp::Reverse(
            s.bytes()
                .map(|c| b"TJQK".iter().position(|&a| a == c).unwrap())
                .collect::<Vec<_>>(),
        )
    });
    result
}

// Draw without replacement from a balanced pool. Keep the low ranks in
// runs where possible. Giving 5/7 less weight leaves more 57 cuts in play.
fn runs(width: usize, count: usize, rng: &mut StdRng) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    for _ in 0..count * 200 {
        if result.len() == count {
            break;
        }
        let mut pool = vec![2, 2, 3, 3, 4, 4, 5, 6, 6, 7, 8, 8, 9, 9];
        if width < 11 || rng.gen_ratio(1, 3) {
            pool.extend([1, 1]);
        }
        if rng.gen_ratio(1, 4) {
            pool.extend([2, 3, 4, 5, 6, 7, 8, 9])
        }
        let faces = if width >= 11 {
            rng.gen_range(2..=8).max(width.saturating_sub(pool.len()))
        } else if rng.gen_ratio(1, 2) {
            0
        } else {
            rng.gen_range(1..width)
        };
        pool.shuffle(rng);
        pool.truncate(width - faces);
        pool.sort_unstable_by(|a, b| b.cmp(a));
        let mut face = vec![10, 11, 12, 13, 10, 11, 12, 13, 10, 11, 12, 13];
        face.shuffle(rng);
        pool.extend(&face[..faces]);
        let mut signature = pool.clone();
        signature.sort_unstable();
        if seen.contains(&signature) || !possible(&pool) {
            continue;
        }
        for i in 0..32 {
            if i != 0 {
                if i <= 5 && faces >= 2 {
                    pool[width - faces..].shuffle(rng);
                } else if i <= 16 {
                    pool[..width - faces].shuffle(rng);
                } else {
                    pool.shuffle(rng);
                }
            }
            if !matches!(pool.last(), Some(1 | 3 | 7 | 9 | 11 | 13)) {
                continue;
            }
            if qk_math::is_prime(&BigUint::from(number(&pool))) {
                result.push(encode(&pool));
                seen.insert(signature);
                break;
            }
        }
    }
    result
}

// A seven- or eight-card play leaves four or three cards from an opening
// hand. Keep one prefix per set of distinct ranks and all four endings.
fn quadruplets(width: usize) -> Vec<String> {
    fn visit(
        stem: &mut Vec<u8>,
        width: usize,
        used: u16,
        seen: &mut BTreeSet<u16>,
        out: &mut Vec<String>,
    ) {
        if stem.len() + 1 == width {
            // Use at least three awkward ranks in a six-card stem, four in seven.
            let awkward = stem.iter().filter(|&&r| r == 5 || r % 2 == 0).count();
            if stem.len() - awkward > 3 || seen.contains(&used) {
                return;
            }
            let base = number(stem) as u64 * 10;
            let ends = [1, 3, 7, 9];
            if ends.iter().all(|&d| qk_math::prime_u64(base + d)) {
                seen.insert(used);
                out.push(encode(stem));
            }
            return;
        }
        // Reserve enough face cards to reach at least 9 or 11 digits.
        let min_rank = if stem.iter().filter(|&&r| r < 10).count() == 4 {
            10
        } else {
            1
        };
        for r in (min_rank..=13).rev() {
            if used & (1 << r) != 0 {
                continue;
            }
            stem.push(r);
            visit(stem, width, used | (1 << r), seen, out);
            stem.pop();
        }
    }
    let mut stems = vec![];
    visit(&mut vec![], width, 0, &mut BTreeSet::new(), &mut stems);
    stems
}

fn write(level: u8, entries: &[String]) {
    for row in entries.chunks(8) {
        println!(r#"  add("prime", {level}, "{}")"#, row.join(" "));
    }
}

fn main() {
    println!(
        r#"// 5〜21枚の定型。engine/examples/repertoire.rs で再生成する。
@external("book", "add")
declare function add(name: string, level: i32, text: string): void

function quadruplets(prefixes: string): void {{
  const stems = prefixes.split(" ")
  for (let i = 0; i < stems.length; i++) {{
    const s = stems[i]
    add("prime", 5, s + "A " + s + "3 " + s + "7 " + s + "9")
  }}
}}

export function repertoire(): void {{"#
    );
    let mut rng = StdRng::seed_from_u64(57_1729);
    for width in 5..=10 {
        let hands = trumps(width);
        let split = hands.len().min(if width <= 7 { 12 } else { 4 });
        write(4, &hands[..split]);
    }
    // Preserve the draw sequence and the published level-four hands.
    for width in 5..=10 {
        let (sample, keep) = if width <= 7 { (120, 24) } else { (80, 8) };
        let hands = runs(width, sample, &mut rng);
        write(4, &hands[..keep]);
    }
    // 842AJ doubles as 842AAA when the jack is split.
    write(5, &["842AJ".into()]);
    for width in [7, 8] {
        for row in quadruplets(width).chunks(8) {
            println!(r#"  quadruplets("{}")"#, row.join(" "));
        }
    }
    for width in 11..=21 {
        write(5, &runs(width, 1, &mut rng));
    }
    println!("}}");
}

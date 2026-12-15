use num_bigint::BigUint;
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

const BASES: [u64; 32] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131,
];

/// Sorenson & Webster, "Strong Pseudoprimes to Twelve Prime Bases".
/// The first 13 primes suffice strictly below psi_13.
pub(crate) const DETERMINISTIC_BOUND: u128 = 3_317_044_064_679_887_385_961_981;

#[inline]
fn mul(a: u64, b: u64, n: u64) -> u64 {
    (a as u128 * b as u128 % n as u128) as u64
}

pub fn prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in BASES {
        if n.is_multiple_of(p) {
            return n == p;
        }
        if p * p > n {
            return true;
        }
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    let rounds = if n < 25_326_001 {
        3
    } else if n < 3_215_031_751 {
        4
    } else if n < 341_550_071_728_321 {
        7
    } else {
        12
    };
    'witness: for &a in &BASES[..rounds] {
        let (mut x, mut power, mut exp) = (1, a, d);
        while exp != 0 {
            if exp & 1 == 1 {
                x = mul(x, power, n);
            }
            power = mul(power, power, n);
            exp >>= 1;
        }
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul(x, x, n);
            if x == n - 1 {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

/// Deterministic for all standard 11-card plays, including 22 digits.
/// For larger hands >= psi_13 we use 32 fixed strong probable-prime tests.
pub fn is_prime(n: &BigUint) -> bool {
    if let Some(k) = n.to_u64() {
        return prime_u64(k);
    }
    for p in BASES {
        if (n % p).is_zero() {
            return false;
        }
    }
    let m = n - 1u32;
    let s = m.trailing_zeros().unwrap();
    let d = &m >> s;
    let rounds = if n.to_u128().is_some_and(|x| x < DETERMINISTIC_BOUND) {
        13
    } else {
        32
    };
    'witness: for &a in &BASES[..rounds] {
        let mut x = BigUint::from(a).modpow(&d, n);
        if x.is_one() || x == m {
            continue;
        }
        for _ in 1..s {
            x = &x * &x % n;
            if x == m {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

// Brent's cycle detection with batched gcd. A work budget bounds the cost of
// difficult semiprimes. Restart on a failed cycle instead of guessing a factor.
fn split(n: &BigUint, fuel: &mut usize) -> Option<BigUint> {
    let root = n.sqrt();
    if &root * &root == *n {
        return Some(root);
    }
    let mut seed = 1u32;
    while *fuel > 0 {
        let mut y = BigUint::from(seed + 1);
        let advance = |v: &BigUint| (v * v + seed) % n;
        let mut r = 1usize;
        'round: loop {
            let x = y.clone();
            *fuel = fuel.checked_sub(r * 2)?;
            for _ in 0..r {
                y = advance(&y)
            }
            for offset in (0..r).step_by(64) {
                let mut q = BigUint::one();
                for _ in 0..(r - offset).min(64) {
                    y = advance(&y);
                    let diff = if x >= y { &x - &y } else { &y - &x };
                    q = q * diff % n;
                }
                let g = q.gcd(n);
                if g == *n {
                    break 'round;
                }
                if !g.is_one() {
                    return Some(g);
                }
            }
            r *= 2;
        }
        seed += 1;
    }
    None
}

fn collect(n: BigUint, out: &mut Vec<BigUint>, fuel: &mut usize) -> Option<()> {
    if n.is_one() {
        return Some(());
    }
    if is_prime(&n) {
        out.push(n);
        return Some(());
    }
    let p = split(&n, fuel)?;
    collect(&n / &p, out, fuel)?;
    collect(p, out, fuel)
}

/// Ascending prime factors, including multiplicity. None for zero or if the
/// deterministic work budget is exhausted. Partial factors are never returned.
pub fn factor(n: &BigUint) -> Option<Vec<BigUint>> {
    if n.is_zero() {
        return None;
    }
    let mut n = n.clone();
    let mut out = Vec::new();
    for p in BASES {
        while (&n % p).is_zero() {
            n /= p;
            out.push(BigUint::from(p))
        }
    }
    let mut fuel = if n.bits() <= 88 { 2_100_000 } else { 262_144 };
    collect(n, &mut out, &mut fuel)?;
    out.sort_unstable();
    Some(out)
}

/// None means the divisor search ran out of work, never a proven negative.
pub fn check_semiprime(n: &BigUint) -> Option<bool> {
    if n.bits() < 3 {
        return Some(false);
    }
    for p in BASES {
        if (n % p).is_zero() {
            return Some(is_prime(&(n / p)));
        }
    }
    if is_prime(n) {
        return Some(false);
    }
    let mut fuel = if n.bits() <= 88 { 2_100_000 } else { 262_144 };
    split(n, &mut fuel).map(|p| is_prime(&p) && is_prime(&(n / p)))
}

/// Convenience for hint generation. Use check_semiprime for adjudication.
pub fn is_semiprime(n: &BigUint) -> bool {
    check_semiprime(n).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sieve_cross_check() {
        let mut sieve = vec![true; 1_000_000];
        sieve[0] = false;
        sieve[1] = false;
        for n in 2..1000 {
            if sieve[n] {
                for i in (n * n..sieve.len()).step_by(n) {
                    sieve[i] = false
                }
            }
        }
        for (i, expected) in sieve.into_iter().enumerate() {
            assert_eq!(prime_u64(i as u64), expected, "{}", i)
        }
    }
    #[test]
    fn witness_boundaries() {
        for n in [
            25_326_001u128,
            3_215_031_751,
            341_550_071_728_321,
            3_825_123_056_546_413_051,
            318_665_857_834_031_151_167_461,
            DETERMINISTIC_BOUND,
        ] {
            assert!(!is_prime(&n.into()), "{n}");
        }
        assert!(is_prime(&BigUint::from((1u128 << 89) - 1)));
    }
    #[test]
    fn semiprime_certainty() {
        for n in [0u64, 1, 2, 3, 8, 12, 13, 1729] {
            assert_eq!(check_semiprime(&n.into()), Some(false));
        }
        for n in [4u64, 6, 9, 15, 57, 1009 * 1009] {
            assert_eq!(check_semiprime(&n.into()), Some(true));
        }
        assert_eq!(split(&BigUint::from(1009 * 1013u64), &mut 0), None);
    }
    #[test]
    fn factorization() {
        assert!(factor(&BigUint::zero()).is_none());
        assert_eq!(factor(&BigUint::one()), Some(vec![]));
        for (n, want) in [
            (1729, vec![7u64, 13, 19]),
            (1001, vec![7, 11, 13]),
            (99991 * 99991u64, vec![99991, 99991]),
        ] {
            let parts = factor(&n.into()).unwrap();
            assert_eq!(parts.iter().product::<BigUint>(), n.into());
            assert_eq!(is_semiprime(&n.into()), parts.len() == 2);
            assert_eq!(
                parts,
                want.into_iter().map(BigUint::from).collect::<Vec<_>>()
            );
        }
        let n = BigUint::from(1_000_000_007u64) * 1_000_000_009u64;
        assert!(is_semiprime(&n));
        assert_eq!(factor(&n).unwrap().len(), 2);
    }
}

//! Shared, deterministic calculations for QK++ (native and wasm32).
#[cfg(any(target_arch = "wasm32", test))]
mod hand;
mod permutation;
mod primes;
mod tools;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use primes::{check_semiprime, factor, is_prime, prime_u64};
pub use tools::evaluate;

/// Evaluate the exponent of a factor from right to left. An omitted
/// exponent means 1. Every explicit level must be at least 2.
pub fn exponent_value(levels: &[u32]) -> Option<u32> {
    levels.iter().rev().try_fold(
        1,
        |power, &n| {
            if n < 2 { None } else { n.checked_pow(power) }
        },
    )
}

/// Spellings for exponents in a u128 product. Try the literal first, then
/// every perfect power, including alternate spellings of its own exponent.
pub fn exponent_spellings(value: u32) -> &'static [String] {
    use std::sync::LazyLock;
    static FORMS: LazyLock<[Vec<String>; 128]> = LazyLock::new(|| {
        let mut forms = std::array::from_fn(|i| vec![i.to_string()]);
        for power in 2..u128::BITS.ilog2() {
            for base in 2u32.. {
                let n = base.pow(power) as usize;
                if n >= forms.len() {
                    break;
                }
                for suffix in forms[power as usize].clone() {
                    forms[n].push(format!("{base}^{suffix}"));
                }
            }
        }
        forms
    });
    FORMS.get(value as usize).map_or(&[], Vec::as_slice)
}

/// Byte-for-byte compatible JSON for the browser and native clients.
/// Integers that might overflow Number.MAX_SAFE_INTEGER are decimal strings.
pub fn query(input: &str) -> String {
    serde_json::from_str(input)
        .map_err(|_| "入力形式が違います。JSONを確認してください。".to_string())
        .and_then(|data| evaluate(&data))
        .unwrap_or_else(|error| serde_json::json!({ "error": error }))
        .to_string()
}

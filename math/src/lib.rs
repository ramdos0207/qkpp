//! Shared, deterministic calculations for QK++ (native and wasm32).
mod hand;
mod primes;
mod tools;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use primes::{check_semiprime, factor, is_prime, is_semiprime, prime_u64};
pub use tools::evaluate;

/// Byte-for-byte compatible JSON for the browser and native clients.
/// Integers that might overflow Number.MAX_SAFE_INTEGER are decimal strings.
pub fn query(input: &str) -> String {
    serde_json::from_str(input)
        .map_err(|_| "入力形式が違います。JSONを確認してください。".to_string())
        .and_then(|data| evaluate(&data))
        .unwrap_or_else(|error| serde_json::json!({ "error": error }))
        .to_string()
}

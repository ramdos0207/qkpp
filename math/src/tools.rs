use crate::primes::{DETERMINISTIC_BOUND, factor, is_prime};
use num_bigint::BigUint;
use num_traits::{One, ToPrimitive, Zero};
use serde_json::{Value, json};

pub(super) const RANKS: &[u8; 14] = b"0A23456789TJQK";
const MAX_DIGITS: usize = 64;
const PAGE: usize = 64;

fn normalize(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '·' | '・'))
        .map(|c| {
            let c = if ('！'..='～').contains(&c) {
                char::from_u32(c as u32 - 0xfee0).unwrap()
            } else {
                c
            };
            if c == '×' {
                '*'
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect()
}

fn digits(input: &str) -> Result<String, String> {
    let mut digits = String::new();
    for c in input.chars() {
        match c {
            '0'..='9' => digits.push(c),
            'A' => digits.push('1'),
            'T' => digits.push_str("10"),
            'J' => digits.push_str("11"),
            'Q' => digits.push_str("12"),
            'K' => digits.push_str("13"),
            _ => {
                return Err(
                    "使えない文字があります。数字または A・T・J・Q・K で入力してください。".into(),
                );
            }
        }
    }
    if digits.is_empty() || digits.len() > MAX_DIGITS {
        return Err(format!(
            "数が範囲外です。1〜{MAX_DIGITS}桁で入力してください。"
        ));
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return Err("先頭が0です。0を取り除いてください。".into());
    }
    Ok(digits)
}

fn parse(input: &str) -> Result<BigUint, String> {
    digits(input)?
        .parse()
        .map_err(|_| "数を読めません。整数を入力してください。".into())
}

fn recipes(digits: &str, offset: u64) -> (u64, Vec<String>) {
    let (count, rows) = recipe_page(digits, &offset.into(), PAGE);
    // At most Fibonacci(65) splits for the 64-digit calculator.
    (count.to_u64().expect("bounded calculator input"), rows)
}

// dp[i] = number of ways to split suffix i.. into real cards, without
// jokers. Rank each path directly so even the last page of a 512-digit
// entry uses only one count per suffix and skips all intervening pages.
fn recipe_page(digits: &str, offset: &BigUint, limit: usize) -> (BigUint, Vec<String>) {
    let bytes = digits.as_bytes();
    let len = bytes.len();
    let pair = |i: usize| i + 1 < len && bytes[i] == b'1' && bytes[i + 1] <= b'3';
    let mut dp = vec![BigUint::zero(); len + 1];
    dp[len] = BigUint::one();
    for i in (0..len).rev() {
        let mut count = BigUint::zero();
        if pair(i) {
            count += &dp[i + 2];
        }
        if bytes[i] != b'0' {
            count += &dp[i + 1];
        }
        dp[i] = count;
    }
    let mut rows = Vec::new();
    for index in 0..limit {
        let mut rank = offset + index;
        if rank >= dp[0] {
            break;
        }
        let mut i = 0;
        let mut path = String::new();
        while i < len {
            if pair(i) {
                if rank < dp[i + 2] {
                    path.push(RANKS[(10 + bytes[i + 1] - b'0') as usize] as char);
                    i += 2;
                    continue;
                }
                rank -= &dp[i + 2];
            }
            path.push(RANKS[(bytes[i] - b'0') as usize] as char);
            i += 1;
        }
        rows.push(path);
    }
    (dp.swap_remove(0), rows)
}

/// Local-only display for numbers already recorded in the collection. Skip
/// neighbors, factorization and additional primality tests for tags. On a
/// page change only the requested recipes are recomputed.
#[cfg(any(target_arch = "wasm32", test))]
fn book(input: &str, start: &Value) -> Result<Value, String> {
    if !(65..=512).contains(&input.len())
        || input.starts_with('0')
        || !input.bytes().all(|c| c.is_ascii_digit())
    {
        return Err("図鑑の数を読めません。65〜512桁の整数を指定してください。".into());
    }
    let offset = if start.is_null() {
        BigUint::zero()
    } else {
        start
            .as_str()
            .filter(|s| s.len() <= 108)
            .and_then(|s| s.parse::<BigUint>().ok())
            .ok_or("表示位置を読めません。図鑑を開き直してください。")?
    };
    let (total, rows) = recipe_page(input, &offset, 8);
    if !start.is_null() {
        return Ok(json!({"recipes":rows}));
    }
    let prime = is_prime(&input.parse().unwrap());
    let tags = if input.bytes().eq(input.bytes().rev()) {
        vec!["回文"]
    } else {
        vec![]
    };
    Ok(json!({
        "number":input,"prime":prime,"probable":prime,"index":null,"tags":tags,
        "total":total.to_string(),"recipes":rows
    }))
}

/// Count primes through n by sieving distinct quotients floor(n/i).
/// For memory and query time, indices above 10^10 are left unassigned.
fn prime_pi(n: u64) -> u64 {
    if n < 2 {
        return 0;
    }
    let r = n.isqrt();
    let mut small: Vec<_> = (0..=r).map(|i| i.saturating_sub(1)).collect();
    let mut large: Vec<_> = (0..=r).map(|i| n / i.max(1) - 1).collect();
    for p in 2..=r {
        let s = small[(p - 1) as usize];
        if small[p as usize] == s {
            continue;
        }
        for i in 1..=r.min(n / (p * p)) {
            let d = i * p;
            let count = if d <= r {
                large[d as usize]
            } else {
                small[(n / d) as usize]
            };
            large[i as usize] -= count - s;
        }
        for i in (p * p..=r).rev() {
            small[i as usize] -= small[(i / p) as usize] - s;
        }
    }
    large[1]
}

fn tags(n: &BigUint, decimal: &str, prime: bool) -> Vec<&'static str> {
    let mut tags = Vec::new();
    if decimal.chars().eq(decimal.chars().rev()) {
        tags.push("回文")
    }
    if prime {
        if is_prime(&(n - 2u32)) || is_prime(&(n + 2u32)) {
            tags.push("双子素数")
        }
        let reversed: BigUint = decimal.chars().rev().collect::<String>().parse().unwrap();
        if reversed != *n && is_prime(&reversed) {
            tags.push("エマープ")
        }
        if is_prime(&(n * 2u32 + 1u32)) {
            tags.push("ソフィー・ジェルマン素数")
        }
        if is_prime(&((n - 1u32) >> 1)) {
            tags.push("安全素数")
        }
        let above = n + 1u32;
        if (&above & n).is_zero() {
            tags.push("メルセンヌ素数")
        }
    }
    match decimal {
        "57" => tags.push("グロタンカット"),
        "1729" => tags.push("ラマヌジャン革命"),
        _ => (),
    }
    tags
}

fn neighbor(n: &BigUint, up: bool) -> Option<String> {
    if up && *n < BigUint::from(2u32) {
        return Some("2".into());
    }
    let mut m = n.clone();
    for _ in 0..4096 {
        if up {
            m += 1u32
        } else if m > BigUint::from(2u32) {
            m -= 1u32
        } else {
            return None;
        }
        if is_prime(&m) {
            return Some(m.to_string());
        }
    }
    None
}

fn number(n: &BigUint, offset: u64, full: bool) -> Value {
    let decimal = n.to_string();
    let prime = is_prime(n);
    let index = if prime {
        n.to_u64().filter(|&k| k <= 10_000_000_000).map(prime_pi)
    } else {
        None
    };
    let (total, rows) = recipes(&decimal, offset);
    let mut result = json!({
        "number":decimal,"prime":prime,
        "probable":prime && n>=&BigUint::from(DETERMINISTIC_BOUND),
        "tags":tags(n,&decimal,prime),"index":index,
        "total":total,"recipes":rows,
    });
    if full {
        let parts = if prime {
            Some(vec![decimal])
        } else {
            factor(n).map(|parts| parts.iter().map(BigUint::to_string).collect::<Vec<_>>())
        };
        result["factors"] = json!(parts);
        result["previous"] = json!(neighbor(n, false));
        result["next"] = json!(neighbor(n, true));
    }
    result
}

fn jokers(input: &str) -> Result<Value, String> {
    let count = input.matches('X').count();
    if !(1..=3).contains(&count) {
        return Err("ジョーカーの枚数が範囲外です。Xを1〜3枚入れてください。".into());
    }
    let chunks = input.split('X').collect::<Vec<_>>();
    // Validate every other character and the longest possible substitution.
    digits(&input.replace('X', "13"))?;
    let mut results = Vec::new();
    for code in 0..14u32.pow(count as u32) {
        let mut replaced = chunks[0].to_string();
        let mut values = Vec::new();
        for (i, chunk) in chunks[1..].iter().enumerate() {
            let value = code / 14u32.pow((count - 1 - i) as u32) % 14;
            replaced.push_str(&value.to_string());
            replaced.push_str(chunk);
            values.push(value);
        }
        if replaced.starts_with('0') {
            continue;
        }
        let n = parse(&replaced)?;
        if is_prime(&n) {
            results.push(json!({"number":n.to_string(),"values":values}));
        }
    }
    Ok(json!({"matches":results}))
}

/// Check a factorization without computing the factors of the left side.
fn check(input: &str) -> Result<Value, String> {
    let (lhs, rhs) = input
        .split_once('=')
        .ok_or("式がありません。6=2*3 のように入力してください。")?;
    let n = parse(lhs)?;
    let mut product = BigUint::one();
    let mut parts = Vec::new();
    let mut bad = Vec::new();
    let mut count = 0;
    for token in rhs.split('*') {
        let mut numbers = token.split('^');
        let p = parse(numbers.next().unwrap())?;
        let levels = numbers
            .map(|s| Ok(parse(s)?.to_u32().unwrap_or(u32::MAX)))
            .collect::<Result<Vec<_>, String>>()?;
        let e = crate::exponent_value(&levels)
            .filter(|&e| e <= 256)
            .ok_or("指数が範囲外です。各段は2以上、計算した指数は256以下にしてください。")?;
        if parts.len() >= 64 || p.bits() * u64::from(e) > 2048 {
            return Err("式が長すぎます。因数や指数を小さくしてください。".into());
        }
        if !is_prime(&p) {
            bad.push(p.to_string())
        }
        product *= p.pow(e);
        if product.bits() > 2048 {
            return Err("積が大きすぎます。入力を確認してください。".into());
        }
        count += e;
        parts.push(json!({"base":p.to_string(),"exponent":e}));
    }
    Ok(
        json!({"number":n.to_string(),"product":product.to_string(),"parts":parts,
        "invalid":bad,"valid":product==n && bad.is_empty() && count>=2}),
    )
}

pub fn evaluate(data: &Value) -> Result<Value, String> {
    let op = data["op"].as_str().unwrap_or("number");
    let raw = data["input"]
        .as_str()
        .filter(|s| s.len() <= 1024)
        .ok_or("入力が長すぎるか空欄です。数を確認してください。")?;
    let input = normalize(raw);
    let offset = data["offset"].as_u64().unwrap_or(0);
    match op {
        #[cfg(any(target_arch = "wasm32", test))]
        "book" => book(&input, &data["offset"]),
        "number" | "info" if input.contains('X') => jokers(&input),
        "number" | "info" => Ok(number(&parse(&input)?, offset, op == "number")),
        #[cfg(any(target_arch = "wasm32", test))]
        "factors" => {
            let parts = factor(&parse(&input)?)
                .map(|parts| parts.iter().map(BigUint::to_string).collect::<Vec<_>>());
            Ok(json!({"factors":parts}))
        }
        // The browser can stop this separate pass without losing the top ten.
        #[cfg(any(target_arch = "wasm32", test))]
        "permutationCount" => Ok(crate::permutation::find(
            &input,
            digits(&input)?.len(),
            1_000_000,
            true,
        )),
        "permutation" => Ok(crate::permutation::largest(
            &input,
            digits(&input)?.len(),
            50_000,
        )),
        "check" => check(&input),
        #[cfg(any(target_arch = "wasm32", test))]
        "handRange" => crate::hand::range(&input, data["count"].as_u64().unwrap_or(0)),
        "hand" => crate::hand::search(&input, data["count"].as_u64().unwrap_or(2)),
        "prime" => Ok(json!({"prime":is_prime(&parse(&input)?)})),
        _ => Err("計算方法が見つかりません。項目を選び直してください。".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn special_numbers_are_composites_with_rule_names() {
        for (input, name) in [("57", "グロタンカット"), ("1729", "ラマヌジャン革命")]
        {
            for op in ["number", "info"] {
                let result = evaluate(&json!({"op": op, "input": input})).unwrap();
                assert_eq!(result["prime"], false);
                assert_eq!(result["tags"], json!([name]));
            }
        }
    }
    #[test]
    fn local_factors_match_number_details() {
        for input in ["57", "Q", "1729", "1001"] {
            let full = evaluate(&json!({"op":"number","input":input})).unwrap();
            let parts = evaluate(&json!({"op":"factors","input":input})).unwrap();
            assert_eq!(parts["factors"], full["factors"]);
        }
    }

    #[test]
    fn ranking() {
        for (n, count) in [
            (2, 1),
            (47, 15),
            (100, 25),
            (1213, 198),
            (1000000, 78498),
            (100000000, 5761455),
        ] {
            assert_eq!(prime_pi(n), count, "{n}");
        }
    }
    #[test]
    fn recipes_paginated() {
        assert_eq!(recipes("1213", 0).1, ["QK", "QA3", "A2K", "A2A3"]);
        assert_eq!(recipes("1013", 0).1, ["TK", "TA3"]);
        assert_eq!(recipes("1070", 0).0, 0);
        let s = "1".repeat(64);
        let (count, rows) = recipes(&s, 0);
        assert_eq!(rows.len(), 64);
        assert_eq!(recipes(&s, count - 1).1, ["A".repeat(64)]);
    }
    #[test]
    fn book_keeps_exact_counts_and_skips_directly_to_a_long_last_page() {
        let input = "1".repeat(512);
        let page = evaluate(&json!({"op":"book","input":input})).unwrap();
        assert_eq!(page["prime"], false);
        assert_eq!(page["probable"], false);
        assert_eq!(page["recipes"][0], "J".repeat(256));
        assert_eq!(page["recipes"].as_array().unwrap().len(), 8);
        // Fibonacci(513), well beyond both u64 and the JS exact integer range.
        let total = "72639767602615659833415769076743441675530755653534070653184546540063470576806357692953027861477736726533858";
        assert_eq!(page["total"], total);
        let last = (total.parse::<BigUint>().unwrap() - 2u32).to_string();
        let page = evaluate(&json!({"op":"book","input":input,"offset":last})).unwrap();
        assert!(page.get("prime").is_none());
        assert_eq!(page["recipes"].as_array().unwrap().len(), 2);
        assert_eq!(page["recipes"][1], "A".repeat(512));
        let prime = "57896044618658097711785492504343953926634992332820282019728792003956564819949";
        let info = book(prime, &Value::Null).unwrap();
        assert_eq!(info["prime"], true);
        assert_eq!(info["probable"], true);
        assert_eq!(info["total"], "0");
        assert!(book(&"3".repeat(65), &Value::Null).is_ok());
        assert!(book(&"1".repeat(513), &Value::Null).is_err());
        assert!(book(&"X".repeat(65), &Value::Null).is_err());
        assert!(book(&input, &json!("-1")).is_err());
        for op in ["number", "info", "prime"] {
            assert!(evaluate(&json!({"op":op,"input":prime})).is_err());
        }
    }
    #[test]
    fn wildcard() {
        let a = evaluate(&json!({"input":"ｑＸ"})).unwrap();
        assert!(
            a["matches"]
                .as_array()
                .unwrap()
                .contains(&json!({"number":"1213","values":[13]}))
        );
        let b = evaluate(&json!({"input":"XX"})).unwrap();
        assert!(
            b["matches"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["values"][0] != 0)
        );
        assert!(jokers("XXXX").is_err());
    }
    #[test]
    fn expressions() {
        for s in ["Q=2^2*3", "T=2*5", "32768=2^15", "8=2*2*2"] {
            assert_eq!(check(s).unwrap()["valid"], true)
        }
        for s in ["13=13", "Q=3*4", "Q=2^4", "0=0*2"] {
            assert_eq!(check(s).unwrap()["valid"], false)
        }
        for s in ["", "=", "8=2^9999999999", "4=4^1", "T=2*", "A=2^0", "1=X"] {
            assert!(check(s).is_err())
        }
    }

    #[test]
    fn towers_are_right_associative_and_bounded() {
        let checked = check("256=2^2^3").unwrap();
        assert_eq!(checked["valid"], true);
        assert_eq!(checked["parts"], json!([{"base":"2","exponent":8}]));
        assert_eq!(check("64=2^2^3").unwrap()["valid"], false);
        assert_eq!(check("768=2^2^3*3").unwrap()["valid"], true);
        assert_eq!(check("65536=2^2^2^2").unwrap()["valid"], true);
        assert_eq!(check("65536=2^4^2").unwrap()["valid"], true);
        assert_eq!(check("256=4^2^2").unwrap()["valid"], false);
        assert_eq!(check("1=2^2^8").unwrap()["parts"][0]["exponent"], 256);
        for s in [
            "4=2^^2",
            "4=2^2^",
            "4=2^2^1",
            "4=2^1^2",
            "4=2^2^0",
            "4=2^2^9",
            "4=2^2^2^2^2",
            "4=2^2^99999999999999999",
        ] {
            assert!(check(s).is_err(), "{s}");
        }
    }
}

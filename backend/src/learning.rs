//! Learning and in-person games are intentionally isolated from ranked rooms.
//! A self-reported score sheet never becomes a verified online achievement.
pub(crate) mod postgres;
mod puzzles;
mod race;
mod records;

use crate::{Db, Reply, encounter, field};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Learning {
    records: records::Records,
    puzzles: puzzles::Puzzles,
    race: race::Races,
}

pub fn ranking(db: &Db) -> Value {
    puzzles::ranking(db)
}

/// Registration reuses the guest's UID. Only the current JST day's results
/// may acquire a public name. On-site records already require an account.
pub fn transfer(db: &mut Db, uid: &str) {
    let today = crate::day(crate::now());
    db.learning.puzzles.transfer(uid, today);
    db.learning.race.transfer(uid, today);
}

pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "math.inbox" | "math.records" | "math.preview" | "math.cast" | "math.screen" => {
            records::read(db, uid, op, data)
        }
        "learn.scores" => race::scores(db, data),
        "learn.catalog" | "learn.puzzle" | "learn.verify" | "learn.analyze" | "learn.poll"
        | "learn.move" => puzzles::read(db, uid, op, data),
        _ => Err("unknown".into()),
    }
}

pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "math.mark" => {
            let n = field(data, "number");
            let kind = field(data, "kind");
            if !matches!(kind, "lookup" | "learn" | "factor")
                || n.is_empty()
                || n.len() > 64
                || !n.bytes().all(|b| b.is_ascii_digit())
                || n.starts_with('0')
                || n == "1"
            {
                return Err("数が不正です。2以上の整数を指定してください。".into());
            }
            let path = if kind == "learn" { "/learn" } else { "/math" };
            if let Some(list) = data["factors"].as_array().filter(|items| !items.is_empty()) {
                // One encounter per distinct prime divisor, written in the
                // same transaction as the lookup that produced the factors.
                let value: num_bigint::BigUint = n.parse().unwrap();
                let mut seen = std::collections::HashSet::new();
                for item in list.iter().take(64) {
                    let Some(raw) = item.as_str().filter(|s| {
                        s.len() <= n.len()
                            && !s.starts_with('0')
                            && s.bytes().all(|b| b.is_ascii_digit())
                    }) else {
                        continue;
                    };
                    let Ok(p) = raw.parse::<num_bigint::BigUint>() else {
                        continue;
                    };
                    if seen.insert(raw)
                        && p < value
                        && qk_math::is_prime(&p)
                        && &value % &p == num_bigint::BigUint::default()
                    {
                        encounter(db, uid, "factor", raw, "", path);
                    }
                }
            }
            encounter(db, uid, kind, n, "", path);
            Ok(json!({}))
        }
        "math.import" | "math.record" | "math.decide" => records::write(db, uid, op, data),
        "learn.race" | "learn.play" | "learn.draw" => race::write(db, uid, op, data),
        _ => puzzles::write(db, uid, op, data),
    }
}

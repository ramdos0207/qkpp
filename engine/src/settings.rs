use crate::{cards::letter, rules};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Param {
    pub key: String,
    pub description: String,
    pub kind: String,
    pub default: i32,
    pub min: Option<i32>,
    pub max: Option<i32>,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub wasm: String,
    pub hash: String,
    pub params: Vec<Param>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub preset: String,
    pub base: u32,
    pub hand_size: usize,
    pub decks: usize,
    pub jokers: usize,
    pub deck: String,
    pub penalty: i32,
    pub refill: String,
    pub allow: Vec<String>,
    pub factors: bool,
    pub cut57: bool,
    pub revolution1729: bool,
    pub lock_pass: bool,
    pub first_win: bool,
    pub open_hands: bool,
    pub modules: Vec<Module>,
    pub params: BTreeMap<String, i32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::preset("standard")
    }
}

const PRESETS: [(&str, &str); 5] = [
    ("standard", "素数大富豪"),
    ("beginner", "素数大富豪（初心者向け）"),
    ("extended", "素数大富豪（拡張）"),
    ("semiprime", "半素数大富豪"),
    ("classic", "普通の大富豪"),
];

impl Settings {
    pub fn preset(id: &str) -> Self {
        let beginner = id == "beginner";
        let classic = id == "classic";
        let deck = (1..=13)
            .map(|i| {
                let count = if beginner && i % 2 == 0 { 2 } else { 4 };
                format!("{}*{}", count, letter(i))
            })
            .collect::<Vec<_>>()
            .join(",");
        let kind = if id == "semiprime" {
            "semiprime"
        } else {
            "prime"
        };
        Self {
            preset: PRESETS
                .iter()
                .find(|p| p.0 == id)
                .unwrap_or(&PRESETS[0])
                .0
                .into(),
            base: 10,
            hand_size: 11,
            decks: 0,
            jokers: if classic { 1 } else { 2 },
            deck,
            penalty: if beginner { 1 } else { -1 },
            refill: "fifo".into(),
            allow: vec![kind.into()],
            factors: !classic,
            cut57: !classic,
            revolution1729: !classic,
            lock_pass: classic,
            first_win: false,
            open_hands: false,
            modules: vec![],
            params: BTreeMap::new(),
        }
    }

    pub fn preset_label(&self) -> String {
        PRESETS
            .iter()
            .find(|p| p.0 == self.preset)
            .unwrap_or(&PRESETS[0])
            .1
            .into()
    }

    pub fn official(&self) -> bool {
        *self == Self::preset(&self.preset)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !PRESETS.iter().any(|p| p.0 == self.preset) {
            return Err("プリセットが不明です。公式プリセットから選んでください。".into());
        }
        if !(2..=36).contains(&self.base)
            || !(1..=54).contains(&self.hand_size)
            || self.decks > 64
            || self.jokers > 54
            || !(-1..=54).contains(&self.penalty)
            || !matches!(self.refill.as_str(), "fifo" | "shuffle" | "none")
        {
            return Err("ルールの値が範囲外です。配札や進数を確認してください。".into());
        }
        if self.allow.is_empty()
            || self.allow.len() > 3
            || self
                .allow
                .iter()
                .any(|a| !matches!(a.as_str(), "prime" | "composite" | "semiprime"))
        {
            return Err("出せる数の条件を1つ以上選んでください。".into());
        }
        self.make_deck()?;
        if self.modules.len() > 4 || self.params.len() > 32 {
            return Err("名前付きルールは4つ、設定項目は32個までです。".into());
        }
        let mut keys = HashSet::new();
        for m in &self.modules {
            if m.name.trim().is_empty() || m.name.chars().count() > 40 || m.params.len() > 8 {
                return Err("ルール名は1〜40文字、設定項目は1ルール8個までにしてください。".into());
            }
            for p in &m.params {
                let value = *self.params.get(&p.key).unwrap_or(&p.default);
                let options = p.options.len();
                if p.key.is_empty()
                    || p.key.len() > 48
                    || !p
                        .key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    || p.description.len() > 240
                    || options > 16
                    || p.options.iter().any(|o| o.len() > 80)
                    || ![value, p.default].iter().all(|v| match p.kind.as_str() {
                        "integer" => {
                            *v >= p.min.unwrap_or(i32::MIN) && *v <= p.max.unwrap_or(i32::MAX)
                        }
                        "boolean" => (0..=1).contains(v),
                        "choice" => (0..options as i32).contains(v),
                        "multiple" => options > 0 && (0..(1 << options)).contains(v),
                        "cards" => (0..(1 << 14)).contains(v),
                        _ => false,
                    })
                {
                    return Err(
                        "パラメータが不正です。型、選択肢、値の範囲を確認してください。".into(),
                    );
                }
                keys.insert(&p.key);
            }
            rules::validate(m)?;
        }
        if self.params.keys().any(|k| !keys.contains(k)) {
            return Err("未定義の設定項目があります。ルールを選び直してください。".into());
        }
        Ok(())
    }

    // One list per deck, suits allocated cyclically per rank. An explicit X
    // count takes precedence over the separate Joker field.
    pub(crate) fn make_deck(&self) -> Result<Vec<String>, String> {
        let err = "札のリストは「4*A,2,3,4*X」のように最大216枚で指定してください。";
        if self.deck.len() > 2048 {
            return Err(err.into());
        }
        let mut counts = [0usize; 14];
        for entry in self.deck.split(',') {
            let (n, rank) = match entry.trim().split_once('*') {
                Some((n, r)) => (n.parse::<usize>().map_err(|_| err)?, r),
                None => (1, entry.trim()),
            };
            let i = "A23456789TJQKX"
                .find(rank)
                .filter(|_| rank.len() == 1)
                .ok_or(err)?;
            if n == 0 || n > 216 {
                return Err(err.into());
            }
            counts[i] += n;
        }
        counts[13] = rules::decide(self, rules::Policy::Jokers, &[counts[13] as i32]) as usize;
        if counts.iter().sum::<usize>() > 216 {
            return Err(err.into());
        }
        let mut cards = Vec::new();
        for (i, n) in counts.into_iter().enumerate() {
            for j in 0..n {
                cards.push(if i == 13 {
                    "X".into()
                } else {
                    format!("{}{}", letter(i as u8 + 1), b"shdc"[j % 4] as char)
                });
            }
        }
        Ok(cards)
    }
}

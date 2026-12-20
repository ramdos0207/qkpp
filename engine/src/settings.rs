use crate::cards::letter;
use serde::{Deserialize, Serialize};

/// Immutable reference for settings saved without the compiled rule bundle
/// (e.g. published puzzles, attempts, and room templates).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum PresetVersion {
    #[serde(rename = "v1")]
    V1,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub preset: String,
    pub preset_version: PresetVersion,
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
    pub open_hands: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::preset("standard")
    }
}

const PRESETS: [(&str, &str); 5] = [
    ("standard", "素数大富豪"),
    ("beginner", "素数大富豪（初心者向け）"),
    ("composite", "合成数大富豪"),
    ("semiprime", "半素数大富豪"),
    ("classic", "普通の大富豪"),
];

impl Settings {
    pub fn preset_ids() -> impl Iterator<Item = &'static str> {
        PRESETS.into_iter().map(|(id, _)| id)
    }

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
        // Only ordinary plays without an equation are checked against this list.
        let allow = match id {
            "composite" => vec![],
            "semiprime" => vec!["semiprime".into()],
            _ => vec!["prime".into()],
        };
        Self {
            preset: PRESETS
                .iter()
                .find(|p| p.0 == id)
                .unwrap_or(&PRESETS[0])
                .0
                .into(),
            preset_version: PresetVersion::V1,
            base: 10,
            hand_size: 11,
            decks: 0,
            jokers: if classic { 1 } else { 2 },
            deck,
            penalty: if beginner { 1 } else { -1 },
            refill: "fifo".into(),
            allow,
            factors: !classic,
            cut57: !classic,
            revolution1729: !classic,
            open_hands: false,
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
        if !Self::preset_ids().any(|id| id == self.preset) {
            return Err("プリセットが不明です。公式プリセットから選んでください。".into());
        }
        if !(2..=36).contains(&self.base)
            || !(1..=54).contains(&self.hand_size)
            || self.decks > 16
            || self.jokers > 54
            || !(-1..=54).contains(&self.penalty)
            || !matches!(self.refill.as_str(), "fifo" | "shuffle" | "none")
        {
            return Err("ルールの値が範囲外です。配札や進数を確認してください。".into());
        }
        if self.allow.is_empty() && !(self.preset == "composite" && self.factors)
            || self.allow.len() > 3
            || self
                .allow
                .iter()
                .any(|a| !matches!(a.as_str(), "prime" | "composite" | "semiprime"))
        {
            return Err("式なしで出せる数を1つ以上選んでください。".into());
        }
        self.make_deck()?;
        Ok(())
    }

    pub fn is_classic(&self) -> bool {
        self.preset == "classic"
    }

    // One list per deck, suits allocated cyclically per rank. An explicit X
    // count takes precedence over the separate Joker field.
    pub(crate) fn make_deck(&self) -> Result<Vec<String>, String> {
        let mut counts = [0usize; 14];
        for value in parse_card_list(&self.deck)? {
            counts[value as usize - 1] += 1;
        }
        if counts[13] == 0 {
            counts[13] = self.jokers;
        }
        if counts.iter().sum::<usize>() > 216
            || counts[13] > 54
            || counts[..13].iter().any(|&n| n > 64)
        {
            return Err(LIST_ERROR.into());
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

const LIST_ERROR: &str = "札のリストは「4*A,2,3,4*X」のように最大216枚で指定してください。";

fn parse_card_list(list: &str) -> Result<Vec<u8>, String> {
    if list.len() > 2048 {
        return Err(LIST_ERROR.into());
    }
    let mut cards = Vec::new();
    for entry in list.split(',') {
        let (n, rank) = match entry.trim().split_once('*') {
            Some((n, r))
                if n.as_bytes()
                    .first()
                    .is_some_and(|c| matches!(c, b'1'..=b'9')) =>
            {
                (n.parse::<usize>().map_err(|_| LIST_ERROR)?, r)
            }
            None => (1, entry.trim()),
            _ => return Err(LIST_ERROR.into()),
        };
        let i = "A23456789TJQKX"
            .find(rank)
            .filter(|_| rank.len() == 1)
            .ok_or(LIST_ERROR)?;
        if n > 216 - cards.len() {
            return Err(LIST_ERROR.into());
        }
        cards.extend(std::iter::repeat_n(i as u8 + 1, n));
    }
    Ok(cards)
}

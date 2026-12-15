use crate::{cards::letter, rules, SystemRule};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Param {
    pub key: String,
    pub description: String,
    pub kind: String,
    pub default: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list: String,
    pub min: Option<i32>,
    pub max: Option<i32>,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Module {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<SystemRule>,
    pub name: String,
    pub wasm: String,
    pub hash: String,
    pub params: Vec<Param>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_rules: Option<Vec<SystemRule>>,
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
    pub lists: BTreeMap<String, String>,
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
            system_rules: None,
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
            lists: BTreeMap::new(),
        }
    }

    pub fn preset_label(&self) -> String {
        if self.system_rules.is_some() {
            return "組み合わせルール".into();
        }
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
        self.validate_and_leads().map(|_| ())
    }

    // A bot building a position from public input has no private Setup.
    // Detect lead hooks during the existing signature check. Do not run
    // setup() a second time or guess that every module can change a lead.
    pub(crate) fn validate_and_leads(&self) -> Result<u32, String> {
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
        if let Some(ids) = &self.system_rules {
            if ids.len() != ids.iter().collect::<HashSet<_>>().len() {
                return Err("同じ基本ルールは1回だけ指定できます。".into());
            }
        }
        self.make_deck()?;
        if self.modules.len() > 24 || self.params.len() + self.lists.len() > 64 {
            return Err("名前付きルールは24個、設定項目は64個までです。".into());
        }
        if self.modules.iter().map(|m| m.wasm.len()).sum::<usize>() > 128 * 1024 {
            return Err("追加するWasmの合計は96KiB以内にしてください。".into());
        }
        let mut keys = HashSet::new();
        let mut lists = HashSet::new();
        let mut replaced = HashSet::new();
        let mut leads = 0;
        for (index, m) in self.modules.iter().enumerate() {
            if let Some(id) = m.replaces {
                if !self.has_rule(id) || !replaced.insert(id) {
                    return Err(format!(
                        "「{}」の差し替え先が未指定か、他のルールと重複しています。",
                        m.name
                    ));
                }
            }
            if m.name.trim().is_empty() || m.name.chars().count() > 40 || m.params.len() > 8 {
                return Err("ルール名は1〜40文字、設定項目は1ルール8個までにしてください。".into());
            }
            for p in &m.params {
                let first = self.first_param(p);
                if p.kind != first.kind || p.options != first.options {
                    return Err(format!(
                        "共有キー「{}」の型と選択肢を揃えてください。",
                        p.key
                    ));
                }
                let value = *self.params.get(&p.key).unwrap_or(&first.default);
                let options = p.options.len();
                if p.key.is_empty()
                    || matches!(p.key.as_str(), "__proto__" | "constructor" | "prototype")
                    || (p.kind != "list" && !p.list.is_empty())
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
                        "list" => *v == 0,
                        _ => false,
                    })
                {
                    return Err(
                        "パラメータが不正です。型、選択肢、値の範囲を確認してください。".into(),
                    );
                }
                if p.kind == "list" {
                    parse_card_list(&p.list)?;
                    if p.key != "deck" {
                        if let Some(list) = self.lists.get(&p.key) {
                            parse_card_list(list)?;
                        }
                        lists.insert(&p.key);
                    }
                } else {
                    keys.insert(&p.key);
                }
            }
            if rules::validate(m)? {
                leads |= 1 << index;
            }
        }
        if self.params.keys().any(|k| !keys.contains(k))
            || self.lists.keys().any(|k| !lists.contains(k))
        {
            return Err("未定義の設定項目があります。ルールを選び直してください。".into());
        }
        Ok(leads)
    }

    fn first_param<'a>(&'a self, p: &'a Param) -> &'a Param {
        self.modules
            .iter()
            .flat_map(|m| &m.params)
            .find(|q| q.key == p.key)
            .unwrap_or(p)
    }

    pub(crate) fn arguments(&self, m: &Module) -> (Vec<i32>, Vec<Vec<u8>>) {
        m.params
            .iter()
            .map(|p| {
                let first = self.first_param(p);
                if p.kind == "list" {
                    // Input lists have already been validated. Preserve their order
                    // except for the shared deck, whose joker override is applied.
                    let ranks = if p.key == "deck" {
                        self.make_deck()
                            .unwrap_or_default()
                            .iter()
                            .map(|c| crate::cards::rank(c))
                            .collect()
                    } else {
                        parse_card_list(self.lists.get(&p.key).unwrap_or(&first.list))
                            .unwrap_or_default()
                    };
                    (ranks.len() as i32, ranks)
                } else {
                    (
                        self.params.get(&p.key).copied().unwrap_or(first.default),
                        vec![],
                    )
                }
            })
            .unzip()
    }

    // One list per deck, suits allocated cyclically per rank. An explicit X
    // count takes precedence over the separate Joker field.
    pub(crate) fn make_deck(&self) -> Result<Vec<String>, String> {
        let mut counts = [0usize; 14];
        for value in parse_card_list(&self.deck)? {
            counts[value as usize - 1] += 1;
        }
        counts[13] = rules::decide(self, rules::Policy::Jokers, &[counts[13] as i32]) as usize;
        if counts.iter().sum::<usize>() > 216 {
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

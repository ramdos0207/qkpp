//! Built-in positions are checked against the same official rule engine used
//! for published work. The catalog also upgrades existing installations.
use super::{Field, Position, Puzzle, Settings};
use serde::{Deserialize, Deserializer};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    id: String,
    title: String,
    collection: String,
    mine: String,
    cpu: String,
    #[serde(default)]
    deck: String,
    #[serde(default)]
    field: String,
    #[serde(default)]
    revolution: bool,
    #[serde(default)]
    preset: Option<String>,
    rating: i32,
    hint: String,
    intended: String,
}

fn cards(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}

impl Lesson {
    fn build(&self) -> Result<Puzzle, String> {
        let mut position = Position {
            settings: Settings::preset(self.preset.as_deref().unwrap_or("standard")),
            hands: vec![cards(&self.mine), cards(&self.cpu)],
            deck: cards(&self.deck),
            field: (!self.field.is_empty()).then(|| Field {
                cards: cards(&self.field),
                seat: 1,
                value: String::new(),
                stair: false,
                jokers: vec![],
            }),
            turn: 0,
            revolution: self.revolution,
        };
        let game = position.game()?;
        position.field.clone_from(&game.field);
        let proof = game.solve()?;
        if proof.winner != Some(0) {
            return Err("先手の勝ちが確認できません。".into());
        }
        Ok(Puzzle {
            id: self.id.clone(),
            title: self.title.clone(),
            collection: self.collection.clone(),
            position,
            proof,
            intended: self.intended.clone(),
            rating: self.rating,
            author: String::new(),
            attempts: 0,
            solves: 0,
            votes: Default::default(),
            at: 0,
        })
    }
}

static LESSONS: LazyLock<Vec<Lesson>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json")).expect("Invalid built-in lesson catalog")
});

pub(super) static OFFICIAL: LazyLock<BTreeMap<String, Puzzle>> = LazyLock::new(|| {
    LESSONS
        .iter()
        .filter_map(|example| match example.build() {
            Ok(p) => Some((p.id.clone(), p)),
            Err(message) => {
                eprintln!("Could not validate lesson {}: {message}", example.id);
                None
            }
        })
        .collect()
});

pub(super) fn hint(id: &str) -> Option<&'static str> {
    LESSONS.iter().find(|r| r.id == id).map(|r| r.hint.as_str())
}

pub(super) fn load<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Puzzle>, D::Error> {
    let mut items = BTreeMap::<String, Puzzle>::deserialize(deserializer)?;
    for (key, example) in OFFICIAL.iter() {
        // Preserve rating, votes and results, including records made before
        // the current set of lessons was shipped.
        if let Some(old) = items.get_mut(key) {
            if old.author.is_empty() {
                old.collection.clone_from(&example.collection);
                old.title.clone_from(&example.title);
                old.intended.clone_from(&example.intended);
                old.proof.clone_from(&example.proof);
                old.position.clone_from(&example.position);
            }
        } else {
            items.insert(key.clone(), example.clone());
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning::puzzles::Puzzles;
    use std::collections::HashSet;
    #[test]
    fn every_official_line_wins_and_fits_one_deck() {
        let mut ids = HashSet::new();
        for lesson in LESSONS.iter() {
            assert!(ids.insert(&lesson.id), "duplicate lesson {}", lesson.id);
            assert!(!lesson.hint.is_empty() && !lesson.intended.is_empty());
            let p = OFFICIAL
                .get(&lesson.id)
                .unwrap_or_else(|| panic!("{}", lesson.id));
            let mut g = p.position.game().unwrap();
            let pos = &p.position;
            let mut remaining = pos
                .settings
                .deck
                .split(',')
                .flat_map(|chunk| {
                    let (n, c) = chunk.split_once('*').unwrap();
                    std::iter::repeat_n(c, n.parse::<usize>().unwrap())
                })
                .chain(std::iter::repeat_n("X", pos.settings.jokers))
                .collect::<Vec<_>>();
            for c in pos
                .hands
                .iter()
                .flatten()
                .chain(&pos.deck)
                .chain(pos.field.iter().flat_map(|f| &f.cards))
            {
                let index = remaining
                    .iter()
                    .position(|s| s.starts_with(c))
                    .unwrap_or_else(|| panic!("{} {}", lesson.id, c));
                remaining.swap_remove(index);
            }
            for action in &p.proof.line {
                g.act(g.turn, action.clone()).unwrap()
            }
            assert!(g.finished() && g.rank[0] == 0, "{}", p.id);
        }
        assert_eq!(ids.len(), 45);
    }
    #[test]
    fn stored_attempt_statistics_survive_catalog_updates() {
        let mut old = Puzzles::default();
        old.items.retain(|id, _| id == "cut");
        let p = old.items.get_mut("cut").unwrap();
        p.attempts = 42;
        p.rating = 1149;
        p.votes.insert("one".into(), 5);
        let loaded: Puzzles = serde_json::from_value(serde_json::to_value(old).unwrap()).unwrap();
        assert_eq!(loaded.items.len(), 45);
        assert_eq!(loaded.items["cut"].attempts, 42);
        assert_eq!(loaded.items["cut"].rating, 1149);
        assert_eq!(loaded.items["cut"].votes["one"], 5);
    }
}

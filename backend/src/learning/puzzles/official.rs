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
            no_cpu_turn: false,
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
        let proof = position.solve(&game)?;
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
    refresh(&mut items);
    Ok(items)
}

pub(in crate::learning) fn refresh(items: &mut BTreeMap<String, Puzzle>) {
    for (key, example) in OFFICIAL.iter() {
        // Preserve rating and results, including records made before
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning::puzzles::Puzzles;
    use qk_engine::{Action, Factor};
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
        assert_eq!(ids.len(), 50);
    }
    #[test]
    fn stored_attempt_statistics_survive_catalog_updates() {
        let mut old = Puzzles::default();
        old.items.retain(|id, _| id == "cut");
        let p = old.items.get_mut("cut").unwrap();
        p.attempts = 42;
        p.solves = 21;
        p.rating = 1149;
        let mut saved = serde_json::to_value(old).unwrap();
        saved["items"]["cut"]["votes"] = serde_json::json!({"one": 5});
        let loaded: Puzzles = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.items.len(), 50);
        assert_eq!(loaded.items["cut"].attempts, 42);
        assert_eq!(loaded.items["cut"].solves, 21);
        assert_eq!(loaded.items["cut"].rating, 1149);
        let saved = serde_json::to_value(loaded).unwrap();
        assert!(saved["items"]["cut"].get("votes").is_none());
    }

    // The shortest engine line can differ from the example in an explanation.
    // Replay the authors' lines too. In this fixture + draws, % passes and
    // :n specifies the number declared for a joker.
    fn action(example: &str) -> Action {
        match example {
            "+" => return Action::Draw,
            "%" => return Action::Pass,
            _ => {}
        }
        let (example, jokers) = example
            .split_once(':')
            .map_or((example, vec![]), |(s, j)| (s, vec![j.parse().unwrap()]));
        let mut expression = example.split('=');
        Action::Play {
            cards: cards(expression.next().unwrap()),
            jokers,
            factors: expression
                .flat_map(|f| f.split('*'))
                .map(|f| {
                    let mut levels = f.split('^');
                    Factor {
                        cards: cards(levels.next().unwrap()),
                        exponent: cards(levels.next().unwrap_or("")),
                        tower: levels.map(cards).collect(),
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn examples_in_the_explanations_keep_the_win_at_each_step() {
        let examples = [
            ("single", "J"),
            ("reverse-two", "3A"),
            ("avoid-91", "A9"),
            ("unit", "47"),
            ("five", "59"),
            ("ten", "T3"),
            ("pair", "QK"),
            ("eight", "88A"),
            ("double-four", "443"),
            ("draw", "+ 47"),
            ("two-plus", "+ 27A"),
            ("two-plus", "+ A27"),
            ("times", "6=2*3"),
            ("times", "263"),
            ("cut", "57 3"),
            ("sweep", "57 3K"),
            ("pocket", "QK % 2"),
            ("reversed", "A3"),
            ("under", "2 % QK"),
            ("power", "A6=2^4"),
            ("queen", "Q=2^2*3"),
            ("queen", "Q=2*2*3"),
            ("square", "8A=3^4"),
            ("sixty-four", "64=2^6"),
            ("queen-low", "Q=2*2*3"),
            ("wild-single", "X"),
            ("wild-ten", "TX:13"),
            ("wild-eight", "8X:9"),
            ("wild-eight", "8X:11"),
            ("wild-zero", "3X7:0"),
            ("face-three", "KKJ"),
            ("face-four", "KJQJ"),
            ("hundred-one", "JJ=J*TA"),
            ("over-qk", "KK=K*TA"),
            ("div-seven", "928A"),
            ("div-eleven", "9283"),
            ("div-thirteen", "7243"),
            ("two-divisors", "8287"),
            ("king-lead", "K % K7"),
            ("odd-pair", "6K % AA"),
            ("recycle", "J K % + J + K % 7"),
            ("high-draw", "+ J % K % 5"),
            ("detour", "+ 24 % 43 % 2"),
            ("sacrifice", "5 K % + 5 + K % 67"),
            ("revolution", "A729 % 2"),
            ("face-five", "KKQTJ"),
            ("face-six", "KKKKTJ"),
            ("alternate", "32768=2^A5"),
            ("alternate", "8762523A"),
            ("long-power", "KKKQ=2^4*3*273569"),
            ("classic-two", "77"),
            ("classic-eight", "8 3"),
            ("semi-square", "25"),
            ("semi-even", "T6"),
            ("semi", "9A"),
        ];
        let mut tested = HashSet::new();
        for (id, line) in examples {
            tested.insert(id);
            let mut game = OFFICIAL[id].position.game().unwrap();
            for play in line.split_ascii_whitespace() {
                game.act(game.turn, action(play))
                    .unwrap_or_else(|e| panic!("{id} {line}, {play}: {e}"));
                if !game.finished() {
                    assert_eq!(game.solve().unwrap().winner, Some(0), "{id} {line}, {play}");
                }
            }
            assert!(game.finished() && game.rank[0] == 0, "{id} {line}");
        }
        assert_eq!(tested.len(), LESSONS.len());
    }
}

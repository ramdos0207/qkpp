//! A disposable table inside a dedicated browser worker, for testing
//! unpublished rules. No network, clock, account, reward or storage APIs.
//! Only this trusted crate is instantiated by the browser. Individual named
//! modules run under the exact same Wasmi sandbox as live games.

use crate::{Action, Field, Game, Settings};
use rand::{rngs::StdRng, SeedableRng};
use serde::Deserialize;
use serde_json::{json, Value};

const MAX_MOVES: usize = 512;

/// An artificial turn for the rule editor. No shuffle or other players'
/// private cards are needed to judge a declaration.
#[derive(Deserialize)]
struct Sample {
    action: Action,
    field: Option<Field>,
    revolution: bool,
    drew: bool,
    hand: usize,
    remaining: usize,
    #[serde(default)]
    turn: usize,
    #[serde(default)]
    history: Vec<PastPlay>,
}

/// Editor-only reconstruction of public history. These entries do not
/// replay the underlying turns or modify the independently supplied field.
#[derive(Deserialize)]
struct PastPlay {
    cards: Vec<String>,
    seat: usize,
    #[serde(default)]
    clear: bool,
    #[serde(default)]
    revolution: bool,
}

impl Sample {
    fn position(&self, settings: &Settings, players: usize) -> Result<Game, String> {
        if !(2..=16).contains(&players) {
            return Err("試し対局の人数は2〜16人です。".into());
        }
        if self.turn >= players {
            return Err("指定した人数に含まれる手番の席を選んでください。".into());
        }
        if self.history.len() > crate::rules::HISTORY
            || self.history.iter().any(|p| {
                p.seat >= players
                    || !(1..=128).contains(&p.cards.len())
                    || !p.cards.iter().all(|c| crate::cards::valid(c))
            })
        {
            return Err("履歴は直近8手までです。各手の席と1〜128枚の札を確認してください。".into());
        }
        let used = self.action.used();
        if !matches!(self.action, Action::Play { .. })
            || self.hand > 128
            || used.len() > self.hand
            || self.remaining > 1024
        {
            return Err("試す札が手札に収まるように枚数を調整してください。".into());
        }
        let mut hands = vec![vec!["As".to_string(); settings.hand_size]; players];
        hands[self.turn] = used.iter().map(|c| (*c).clone()).collect();
        hands[self.turn].resize(self.hand, "As".to_string());
        let mut game = Game::position(
            settings.clone(),
            hands,
            vec!["As".to_string(); self.remaining],
            self.field.clone(),
            self.turn,
            self.revolution,
        )?;
        game.drew = self.drew;
        game.log
            .extend(self.history.iter().map(|p| crate::MoveRecord {
                seat: p.seat,
                give_to: None,
                lead_to: None,
                draw_to: None,
                draw_requested: None,
                draw_count: None,
                action: Action::Play {
                    cards: p.cards.clone(),
                    jokers: vec![],
                    factors: vec![],
                },
                value: String::new(),
                penalty: false,
                drawn: vec![],
                clear: p.clear,
                revolution: p.revolution,
                out: false,
                text: String::new(),
            }));
        Ok(game)
    }

    fn check(&self, settings: &Settings, players: usize, trace: bool) -> Result<Value, String> {
        let game = self.position(settings, players)?;
        Ok(judgment(&game, &self.action, trace))
    }
}

fn judgment(game: &Game, action: &Action, trace: bool) -> Value {
    // Use the live evaluator, including terminal rejections by earlier
    // modules and any custom penalty. Only one column can fail at a time.
    let (judged, steps) = if trace {
        game.traced(action, false)
    } else {
        (game.evaluate(game.turn, action), vec![])
    };
    let mut result = match judged {
        Ok(v) => {
            let mut result = json!({
                "flags":v.flags,
                "value":v.field.value,
                "penalty":if v.penalty {
                    crate::rules::penalty_size(&game.settings, v.flags, action.used().len())
                } else {0},
            });
            if let Some(d) = v.draw_for {
                d.write(&mut result);
            }
            result
        }
        Err(reason) => json!({"flags":128,"reason":reason}),
    };
    if trace {
        result["trace"] = Value::Array(steps);
    }
    result
}

fn compare(
    settings: Settings,
    players: usize,
    samples: Vec<Sample>,
    trace: bool,
) -> Result<Value, String> {
    if !(2..=16).contains(&players) || !(1..=12).contains(&samples.len()) {
        return Err("人数は2〜16人、判定する局面は1〜12件を指定してください。".into());
    }
    settings.validate()?;
    let mut variants = vec![Settings::preset(&settings.preset)];
    // Each column starts afresh. A refusal or unavailable setup in one
    // version does not prevent viewing another version's result.
    for end in 0..=settings.modules.len() {
        let mut current = settings.clone();
        current.modules.truncate(end);
        let has = |key: &String| {
            current
                .modules
                .iter()
                .any(|m| m.params.iter().any(|p| &p.key == key))
        };
        current.params.retain(|k, _| has(k));
        current.lists.retain(|k, _| has(k));
        variants.push(current);
    }
    let rows = samples
        .iter()
        .map(|sample| {
            variants
                .iter()
                .enumerate()
                .map(|(i, variant)| {
                    sample
                        .check(variant, players, trace && i + 1 == variants.len())
                        .unwrap_or_else(|error| json!({"error":error}))
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    Ok(json!(rows))
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Command {
    Validate {
        settings: Box<Settings>,
    },
    Inspect {
        module: Box<crate::Module>,
        cards: Vec<u8>,
        field: Vec<u8>,
    },
    InspectTurn {
        module: Box<crate::Module>,
        sample: Box<Sample>,
        players: usize,
        #[serde(default)]
        trace: bool,
    },
    Compare {
        settings: Box<Settings>,
        players: usize,
        samples: Vec<Sample>,
        #[serde(default)]
        trace: bool,
    },
    Position {
        settings: Box<Settings>,
        hands: Vec<Vec<String>>,
        deck: Vec<String>,
        field: Option<Field>,
        turn: usize,
        revolution: bool,
        seed: u32,
    },
    Start {
        settings: Box<Settings>,
        players: usize,
        first: Option<usize>,
        seed: u32,
    },
    Next {
        seed: u32,
    },
    Action {
        index: usize,
        seat: Option<usize>,
        action: Action,
    },
    Auto {
        count: usize,
        level: u8,
    },
    Seek {
        index: usize,
    },
    InspectPlay {
        index: usize,
        action: Option<Action>,
    },
    Hints,
    Analyze {
        level: Option<u8>,
    },
    Spectate,
}

struct Trial {
    game: Game,
    // Keep one immutable continuation while navigating. Replaying recorded
    // effects avoids executing a custom rule again on every seek.
    continuation: Option<Game>,
    seed: u32,
    round: usize,
}

impl Trial {
    fn can_act(&self) -> Result<(), String> {
        if self.game.finished() {
            return Err("この局は終了しました。次の局を開始してください。".into());
        }
        if self.game.log.len() >= MAX_MOVES {
            return Err("試し対局は512手までです。手順を戻すか、配り直してください。".into());
        }
        Ok(())
    }

    fn execute(slot: &mut Option<Self>, input: &[u8]) -> Result<Value, String> {
        let op = serde_json::from_slice(input).map_err(|_| "試し対局の入力を確認してください。")?;
        if let Command::Validate { settings } = op {
            // Import checks the wire format, module hashes and signatures
            // without creating a table or invoking any supplied rule hook.
            settings.validate()?;
            return Ok(json!(settings));
        }
        if let Command::Inspect {
            module,
            cards,
            field,
        } = op
        {
            return crate::rules::inspect(*module, cards, field);
        }
        if let Command::InspectTurn {
            module,
            sample,
            players,
            trace,
        } = op
        {
            let position =
                sample.position(&crate::SystemRule::example_settings(&module), players)?;
            return crate::rules::inspect_turn(*module, position, &sample.action, trace);
        }
        if let Command::Compare {
            settings,
            players,
            samples,
            trace,
        } = op
        {
            return compare(*settings, players, samples, trace);
        }
        if let Command::Position {
            settings,
            hands,
            deck,
            field,
            turn,
            revolution,
            seed,
        } = op
        {
            if !(2..=16).contains(&hands.len()) {
                return Err("試し対局の人数は2〜16人です。".into());
            }
            let game = Game::position(*settings, hands, deck, field, turn, revolution)?;
            *slot = Some(Self {
                game,
                continuation: None,
                seed,
                round: 1,
            });
        } else if let Command::Start {
            settings,
            players,
            first,
            seed,
        } = op
        {
            if !(2..=16).contains(&players) {
                return Err("試し対局の人数は2〜16人です。".into());
            }
            let game = Game::deal(
                *settings,
                players,
                first,
                &[],
                &mut StdRng::seed_from_u64(seed.into()),
            )?;
            *slot = Some(Self {
                game,
                continuation: None,
                seed,
                round: 1,
            });
        } else {
            let trial = slot.as_mut().ok_or("試し対局を開始してください。")?;
            match op {
                Command::Start { .. }
                | Command::Validate { .. }
                | Command::Inspect { .. }
                | Command::InspectTurn { .. }
                | Command::Position { .. }
                | Command::Compare { .. } => unreachable!(),
                Command::Next { seed } => {
                    if !trial.game.finished() {
                        return Err("終局後に次の局を開始できます。".into());
                    }
                    trial.game = Game::deal(
                        trial.game.settings.clone(),
                        trial.game.hands.len(),
                        None,
                        &trial.game.rank,
                        &mut StdRng::seed_from_u64(seed.into()),
                    )?;
                    trial.seed = seed;
                    trial.round += 1;
                    trial.continuation = None;
                }
                Command::Action {
                    index,
                    seat,
                    action,
                } => {
                    trial.can_act()?;
                    if trial.game.log.len() != index {
                        return Err("手番が変わりました。もう一度選んでください。".into());
                    }
                    // A recorded resignation can occur on another seat's
                    // turn. Game::act rejects any other out-of-turn move.
                    trial.game.act(seat.unwrap_or(trial.game.turn), action)?;
                    trial.continuation = None;
                }
                Command::Seek { index } => {
                    let last = trial.continuation.as_ref().unwrap_or(&trial.game);
                    if index > last.log.len() {
                        return Err("移動する手順を確認してください。".into());
                    }
                    if index == last.log.len() {
                        if let Some(last) = trial.continuation.take() {
                            trial.game = last;
                        }
                    } else if index != trial.game.log.len() {
                        let next = last.at(index);
                        let old = std::mem::replace(&mut trial.game, next);
                        trial.continuation.get_or_insert(old);
                    }
                }
                Command::InspectPlay { index, action } => {
                    // Only this isolated practice table can inspect live states.
                    // For an attempted move, inspect the current turn only.
                    let recorded = trial.game.log.get(index);
                    let action = match (action.as_ref(), recorded) {
                        (Some(action), None) if index == trial.game.log.len() => action,
                        (None, Some(record)) => &record.action,
                        _ => return Err("調べる手順を選び直してください。".into()),
                    };
                    if !matches!(action, Action::Play { .. }) {
                        return Err("札を出した手を選んでください。".into());
                    }
                    let state = trial.game.at(index);
                    let mut result = judgment(&state, action, true);
                    result["view"] = json!(state.view(Some(state.turn), 0));
                    return Ok(result);
                }
                Command::Auto { count, level } => {
                    trial.can_act()?;
                    if !(1..=20).contains(&count) || !(1..=5).contains(&level) {
                        return Err("自動進行の手数と強さを確認してください。".into());
                    }
                    // Apply the batch atomically. Going back and asking the
                    // same level to play again gives the same move.
                    let mut game = trial.game.clone();
                    for _ in 0..count {
                        if game.finished() || game.log.len() >= MAX_MOVES {
                            break;
                        }
                        let actor = Game::from_public(
                            game.settings.clone(),
                            game.view(Some(game.turn), 0),
                            game.previous(),
                        )?;
                        let seed = (u64::from(trial.seed) << 32) | game.log.len() as u64;
                        let (action, _) =
                            actor.bot_with_rng(level, &mut StdRng::seed_from_u64(seed));
                        game.act(game.turn, action)?;
                    }
                    trial.game = game;
                    trial.continuation = None;
                }
                Command::Hints => {
                    trial.can_act()?;
                    return Ok(json!(trial.game.review(trial.game.log.len()).candidates));
                }
                Command::Analyze { level } => {
                    return Ok(json!(trial
                        .game
                        .review_at_level(trial.game.log.len(), level.unwrap_or(5))));
                }
                Command::Spectate => {
                    return Ok(json!(trial.game.view(None, 0)));
                }
            }
        }
        let trial = slot.as_ref().ok_or("試し対局を開始してください。")?;
        Ok(json!({
            "view": trial.game.view(Some(trial.game.turn), 0),
            "round": trial.round,
            "length": trial.continuation.as_ref().unwrap_or(&trial.game).log.len(),
            "seed": trial.seed,
            "previous": trial.game.previous(),
            "score": if trial.game.finished() { trial.game.score_sheet(&[]) } else { String::new() },
        }))
    }
}

#[cfg(target_arch = "wasm32")]
mod abi {
    use super::Trial;
    use serde_json::json;
    use std::cell::RefCell;

    thread_local! {
        static INPUT: RefCell<Vec<u8>> = const {RefCell::new(Vec::new())};
        static OUTPUT: RefCell<String> = const {RefCell::new(String::new())};
        static TABLE: RefCell<Option<Trial>> = const {RefCell::new(None)};
        static EVENTS: RefCell<crate::events::Trial> = RefCell::default();
    }

    // The worker never frees Rust pointers. The input lives through qk_run,
    // the result through the next call. Reject larger messages in JS as well.
    #[unsafe(no_mangle)]
    pub extern "C" fn qk_prepare(length: usize) -> *mut u8 {
        INPUT.with(|bytes| {
            let mut bytes = bytes.borrow_mut();
            bytes.resize(length.min(256 * 1024), 0);
            bytes.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn qk_run() -> usize {
        let result = TABLE.with(|table| {
            INPUT.with(|bytes| {
                let input = bytes.borrow();
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&input) {
                    if v["op"].as_str().is_some_and(|s| s.starts_with("events.")) {
                        return EVENTS.with(|e| e.borrow_mut().execute(v));
                    }
                }
                Trial::execute(&mut table.borrow_mut(), &input)
            })
        });
        let output = match result {
            Ok(data) => json!({"data":data}),
            Err(error) => json!({"error":error}),
        }
        .to_string();
        let len = output.len();
        OUTPUT.with(|text| text.replace(output));
        len
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn qk_result() -> *const u8 {
        OUTPUT.with(|text| text.borrow().as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(table: &mut Option<Trial>, command: Value) -> Result<Value, String> {
        Trial::execute(table, command.to_string().as_bytes())
    }

    #[test]
    fn validate_normalizes_settings_without_opening_a_trial() {
        let mut table = None;
        let settings = send(
            &mut table,
            json!({"op":"validate","settings":{"systemRules":[],"unknown":"extra"}}),
        )
        .unwrap();
        assert_eq!(settings["systemRules"], json!([]));
        assert_eq!(settings["base"], 10);
        assert!(settings.get("unknown").is_none());
        assert!(send(&mut table, json!({"op":"validate","settings":{"base":1}})).is_err());
        assert!(table.is_none());
    }

    #[test]
    fn inspect_includes_the_official_and_extension_results() {
        let modules: Vec<crate::Module> =
            serde_json::from_str(include_str!("../../frontend/src/rules/builtins.json")).unwrap();
        let result = send(
            &mut None,
            json!({"op":"inspect","cards":[13,11,12,11],"field":[],"module":modules[0]}),
        )
        .unwrap();
        assert_eq!(result["prior"], 1);
        assert_eq!(result["flags"], 128);
        let mut bad = modules[0].clone();
        bad.hash = "0".repeat(64);
        assert!(send(
            &mut None,
            json!({"op":"inspect","cards":[2],"field":[],"module":bad})
        )
        .is_err());
    }

    #[test]
    fn trace_shows_the_reversal_from_foul_to_57_cut_without_changing_the_decision() {
        let mut command = json!({
            "op":"compare","players":2,"settings":{},"samples":[{
                "action":{"type":"play","cards":["5s","7h"]},
                "hand":5,"remaining":10,"drew":false,"revolution":false
            }]
        });
        let plain = send(&mut None, command.clone()).unwrap();
        command["trace"] = json!(true);
        let mut detail = send(&mut None, command).unwrap();
        let trace = detail[0][1]
            .as_object_mut()
            .unwrap()
            .remove("trace")
            .unwrap();
        assert_eq!(plain, detail);
        let step = |id: &str| {
            trace
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id)
                .unwrap()
        };
        assert_eq!(step("numberKind")["after"], 2);
        assert_eq!(step("cut57")["before"], 2);
        assert_eq!(step("cut57")["after"], 257);
    }

    #[test]
    fn undo_replays_identical_bot_turns_and_spectator_cannot_see_hands() {
        let mut slot = None;
        let start =
            json!({"op":"start","players":2,"first":1,"seed":57,"settings":Settings::default()});
        let first = send(&mut slot, start).unwrap();
        assert_eq!(first["view"]["turn"], 1);
        assert_eq!(first["view"]["hands"][0][0], "?");
        assert_ne!(first["view"]["hands"][1][0], "?");
        let public = send(&mut slot, json!({"op":"spectate"})).unwrap();
        assert_eq!(public["hands"][1][0], "?");
        let auto = json!({"op":"auto","count":6,"level":2});
        let later = send(&mut slot, auto.clone()).unwrap();
        assert_ne!(later, first);
        let i = later["view"]["log"]
            .as_array()
            .unwrap()
            .iter()
            .position(|r| r["action"]["type"] == "play")
            .unwrap();
        let inspected = send(&mut slot, json!({"op":"inspectPlay","index":i})).unwrap();
        assert!(!inspected["trace"].as_array().unwrap().is_empty());
        assert_eq!(inspected["view"]["log"].as_array().unwrap().len(), i);
        let rewound = send(&mut slot, json!({"op":"seek","index":0})).unwrap();
        assert_eq!(rewound["view"], first["view"]);
        assert_eq!(rewound["length"], later["length"]);
        assert_eq!(
            send(&mut slot, json!({"op":"seek","index":later["length"]})).unwrap(),
            later
        );
        send(&mut slot, json!({"op":"seek","index":0})).unwrap();
        assert_eq!(send(&mut slot, auto).unwrap(), later);
    }

    #[test]
    fn invalid_steps_are_atomic_and_next_round_preserves_places() {
        let mut slot = None;
        let start = json!({"op":"start","players":2,"seed":1,"settings":Settings::default()});
        let first = send(&mut slot, start).unwrap();
        assert!(send(
            &mut slot,
            json!({"op":"action","index":1,"action":{"type":"leave"}})
        )
        .is_err());
        assert_eq!(
            send(&mut slot, json!({"op":"seek","index":0})).unwrap(),
            first
        );
        let end = send(
            &mut slot,
            json!({"op":"action","index":0,"action":{"type":"leave"}}),
        )
        .unwrap();
        assert_eq!(end["view"]["finished"], true);
        assert!(end["score"].as_str().unwrap().contains("% leave"));
        let second = send(&mut slot, json!({"op":"next","seed":2})).unwrap();
        assert_eq!(second["round"], 2);
        assert_eq!(second["previous"], end["view"]["rank"]);
    }
}

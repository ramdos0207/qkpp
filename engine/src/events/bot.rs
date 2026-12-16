//! Provisional bot for every preset. It builds candidates only from the
//! seat's own view (its hand, the visible actions and their input fields).
//! The authoritative table answers nothing but "accepted or rejected", the
//! same feedback a human receives when submitting an operation.
use super::*;

const MAX_SUBSET: usize = 4;

impl Table {
    /// A sandbox for trying candidate operations. Replay frames are dropped.
    pub fn sandbox(&self) -> Self {
        Self {
            bundle: self.bundle.clone(),
            names: self.names.clone(),
            pos: self.pos.clone(),
            games: self.games.clone(),
            replay: Default::default(),
            series: self.series.clone(),
            module: self.module.clone(),
        }
    }

    /// Choose an operation for `seat`. Higher levels try more candidates and
    /// prefer getting rid of more cards at once.
    pub fn bot_input(&mut self, seat: usize, level: u8, seed: u64) -> Result<Input> {
        if self.finished() || self.turn() != seat {
            return Err("botの手番ではありません。".into());
        }
        self.restore()?;
        let view = self.view(Some(seat), Input::default())?;
        let mut rng = StdRng::seed_from_u64(seed);
        let hand: Vec<(usize, String)> = items(&view["hands"][seat])
            .iter()
            .filter_map(|c| Some((c["id"].as_u64()? as usize, string(&c["card"]).to_owned())))
            .collect();
        let active: Vec<usize> = items(&view["players"])
            .iter()
            .enumerate()
            .filter(|(i, p)| *i != seat && p["active"] == true)
            .map(|(i, _)| i)
            .collect();
        let mut plays = vec![];
        let mut others = vec![];
        for action in items(&view["actions"]) {
            if action["enabled"] != true {
                continue;
            }
            let id = string(&action["id"]);
            if id == "play" {
                for cards in subsets(&hand, level, &mut rng) {
                    // Some fields, such as a joker's declared value, appear
                    // only after the cards are selected. Ask the form again.
                    let joker = hand.iter().any(|(i, c)| c == "X" && cards.contains(i));
                    let refreshed = if joker {
                        let form = Input {
                            id: "play".into(),
                            cards: [("cards".to_owned(), cards.clone())].into(),
                            ..Default::default()
                        };
                        self.view(Some(seat), form).ok().and_then(|v| {
                            items(&v["actions"])
                                .iter()
                                .find(|a| a["id"] == "play")
                                .cloned()
                        })
                    } else {
                        None
                    };
                    let action = refreshed.as_ref().unwrap_or(action);
                    if let Some(input) = fill(action, Some(&cards), &hand, &active, &mut rng) {
                        plays.push(input)
                    }
                }
            } else if let Some(input) = fill(action, None, &hand, &active, &mut rng) {
                others.push(input)
            }
        }
        // Draw before giving up the turn. Other buttons, such as pass or a
        // challenge, are tried in random order so no choice repeats forever.
        others.shuffle(&mut rng);
        others.sort_by_key(|i: &Input| i.id != "draw");
        let limit = 24 + 24 * level.min(8) as usize;
        let revision = self.revision();
        let before = self.pos.seats[seat].hand.len();
        for input in plays.into_iter().take(limit).chain(others) {
            let mut trial = self.sandbox();
            if trial
                .apply(seat, revision, input.clone(), 0, Some(&mut vec![]))
                .is_err()
            {
                continue;
            }
            // A play that leaves the hand no smaller is a penalty, for example
            // a composite number declared as a prime. Never choose one.
            if input.id == "play" && trial.pos.seats[seat].hand.len() >= before {
                continue;
            }
            return Ok(input);
        }
        Err("botが選べる操作がありません。".into())
    }
}

/// Card groups to try for the main selection: same-rank groups, singles and
/// a few random combinations, larger groups first for stronger levels.
fn subsets(hand: &[(usize, String)], level: u8, rng: &mut StdRng) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    let mut by_rank: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (id, card) in hand {
        by_rank
            .entry(crate::cards::rank(card))
            .or_default()
            .push(*id);
    }
    for ids in by_rank.values() {
        for k in 2..=ids.len().min(MAX_SUBSET) {
            out.push(ids[..k].to_vec());
        }
    }
    out.extend(hand.iter().map(|(id, _)| vec![*id]));
    for _ in 0..8 * (1 + level as usize) {
        if hand.len() < 2 {
            break;
        }
        let k = rng.gen_range(2..=hand.len().min(MAX_SUBSET));
        let mut ids: Vec<usize> = hand.iter().map(|(id, _)| *id).collect();
        ids.shuffle(rng);
        ids.truncate(k);
        out.push(ids);
    }
    out.shuffle(rng);
    if level >= 2 {
        out.sort_by_key(|ids| std::cmp::Reverse(ids.len()));
    }
    out.dedup();
    out
}

fn bound(v: &Value, default: i64) -> i64 {
    v.as_i64().unwrap_or(default)
}

/// Fill the action's fields with the smallest acceptable values. Returns None
/// when a required card field cannot be satisfied from the hand.
fn fill(
    action: &Value,
    main: Option<&[usize]>,
    hand: &[(usize, String)],
    active: &[usize],
    rng: &mut StdRng,
) -> Option<Input> {
    let mut input = Input {
        id: string(&action["id"]).into(),
        ..Default::default()
    };
    let mut used: BTreeSet<usize> = main.into_iter().flatten().copied().collect();
    for f in items(&action["inputs"]) {
        let name = string(&f["name"]).to_owned();
        let required = f["required"] == true;
        let min = bound(&f["min"], 0);
        match string(&f["type"]) {
            "cards" => {
                let ids: Vec<usize> = if name == "cards" {
                    main?.to_vec()
                } else {
                    let need = min.max(i64::from(required)) as usize;
                    let free: Vec<usize> = hand
                        .iter()
                        .map(|(id, _)| *id)
                        .filter(|id| !used.contains(id))
                        .take(need)
                        .collect();
                    if free.len() < need {
                        return None;
                    }
                    free
                };
                let decl = &f["declaration"];
                if decl.is_object() {
                    for id in &ids {
                        let card = &hand.iter().find(|(i, _)| i == id)?.1;
                        if decl["rank"] == crate::cards::rank(card) {
                            let lo = bound(&decl["min"], 0) as i32;
                            let hi = bound(&decl["max"], 13) as i32;
                            input
                                .declarations
                                .insert(*id, rng.gen_range(lo..=hi.max(lo)));
                        }
                    }
                }
                used.extend(&ids);
                if !ids.is_empty() {
                    input.cards.insert(name, ids);
                }
            }
            "repeat" => {
                if min > 0 {
                    return None;
                }
            }
            "select" => {
                if required {
                    let o = items(&f["options"]).first()?;
                    let v = o.as_i64().or_else(|| o["value"].as_i64())?;
                    input.values.insert(name, v as i32);
                }
            }
            "player" => {
                if required {
                    input.values.insert(name, *active.first()? as i32);
                }
            }
            "checkbox" => {
                if required {
                    input.values.insert(name, 0);
                }
            }
            "integer" => {
                if required {
                    input.values.insert(name, min as i32);
                }
            }
            _ => return None,
        }
    }
    Some(input)
}

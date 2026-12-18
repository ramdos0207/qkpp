use super::*;
use crate::advice::repertoire::groups_and_runs;

fn input_number(input: &Input, view: &Value, base: u32) -> Option<String> {
    let hand = items(&view["hands"][view["turn"].as_u64().unwrap() as usize]);
    let mut main = Vec::new();
    let mut jokers = Vec::new();
    for &id in input.cards.get("cards")? {
        let card = hand.iter().find(|c| c["id"] == id)?;
        let name = string(&card["card"]);
        if name == "?" {
            return None;
        }
        if let Some(&v) = input.declarations.get(&id) {
            jokers.push(u8::try_from(v).ok()?);
            main.push("X".to_owned());
        } else {
            main.push(name.to_owned());
        }
    }
    Some(number(&main, &jokers, base))
}

pub(super) fn choice(input: Input, view: &Value, base: u32, plan: i32) -> Choice {
    Choice {
        number: input_number(&input, view, base).unwrap_or_default(),
        input,
        plan,
        ..Default::default()
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Options {
    pub groups_only: bool,
    pub prefer_width: bool,
}

pub(super) fn choices(
    table: &Table,
    view: &Value,
    options: Options,
    level: u8,
    rng: &mut StdRng,
) -> Vec<Choice> {
    let seat = table.turn();
    let hand = items(&view["hands"][seat])
        .iter()
        .filter_map(|c| Some((c["id"].as_u64()? as usize, string(&c["card"]).to_owned())))
        .collect::<Vec<_>>();
    let active = items(&view["players"])
        .iter()
        .enumerate()
        .filter(|(i, p)| *i != seat && p["active"] == true)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    let mut add = |input: Input| {
        if seen.insert(serde_json::to_string(&input).unwrap()) {
            out.push(choice(input, view, number_base(table), 0));
        }
    };
    let width = items(&view["field"])
        .last()
        .map_or(0, |f| items(&f["cards"]).len());
    let budget = if level == 0 {
        6
    } else {
        10 + level as usize * 5
    };
    let mut refresh = if level == 0 { 1 } else { 6 };
    for action in items(&view["actions"]) {
        if action["id"] != "play"
            && action["enabled"] != true
            && items(&action["inputs"]).is_empty()
        {
            continue;
        }
        let main = items(&action["inputs"])
            .iter()
            .find(|f| f["name"] == "cards");
        let mut groups = vec![];
        if let Some(f) = main {
            let min = bound(&f["min"], 1).clamp(0, 128) as usize;
            let max = bound(&f["max"], 128).clamp(0, 128) as usize;
            let mut sets = groups_and_runs(
                &hand.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>(),
                width,
            );
            sets.shuffle(rng);
            for action in sets {
                let Action::Play { cards, .. } = action else {
                    continue;
                };
                if !(min..=max).contains(&cards.len())
                    || options.groups_only && width != 0 && cards.len() != width
                {
                    continue;
                }
                // Resolve identical cards using only IDs shown on this form.
                let mut ids = Vec::with_capacity(cards.len());
                for name in &cards {
                    if let Some((id, _)) = hand
                        .iter()
                        .find(|(id, card)| card == name && !ids.contains(id))
                    {
                        ids.push(*id);
                    }
                }
                if ids.len() == cards.len() {
                    groups.push(ids);
                }
            }
            if !options.groups_only && hand.len() >= min && max >= min {
                let mut ids = hand.iter().map(|(id, _)| *id).collect::<Vec<_>>();
                for i in 0..budget {
                    ids.shuffle(rng);
                    let n =
                        if i % 2 == 0 && (min..=max.min(ids.len())).contains(&width) && width > 0 {
                            width
                        } else if i == 0 {
                            max.min(ids.len())
                        } else {
                            rng.gen_range(min..=max.min(ids.len()).min(min + 4))
                        };
                    groups.push(ids[..n].to_vec())
                }
            }
            groups.shuffle(rng);
            if options.groups_only || options.prefer_width && width != 0 {
                // Leave room for natural groups even when X extends many runs.
                // Keep a play that empties the hand ahead of either kind.
                groups.sort_by_cached_key(|ids| {
                    let wild = options.groups_only
                        && ids
                            .iter()
                            .any(|id| hand.iter().any(|(i, c)| i == id && c == "X"));
                    (
                        width > 0 && ids.len() != width,
                        options.groups_only && ids.len() != hand.len(),
                        std::cmp::Reverse(ids.len() + if wild { 0 } else { 2 }),
                    )
                });
                if options.groups_only {
                    let mut distinct = BTreeSet::new();
                    groups.retain(|ids| distinct.insert(ids.clone()));
                }
            }
            groups.truncate(budget);
        } else {
            groups.push(vec![])
        }
        for group in groups {
            let Some(mut input) = fill(action, Some(&group), &hand, &active, rng) else {
                continue;
            };
            // Dynamic rows and joker declarations become visible only after
            // selecting cards. Ask exactly the same form as the client.
            if refresh > 0
                && (!input.rows.is_empty()
                    || group
                        .iter()
                        .any(|id| hand.iter().any(|(i, c)| i == id && c == "X"))
                    || !options.prefer_width && items(&action["inputs"]).len() > 1)
            {
                refresh -= 1;
                if let Ok(v) = table.view(Some(seat), input.clone()) {
                    if let Some(f) = items(&v["actions"]).iter().find(|f| f["id"] == input.id) {
                        if let Some(next) = fill(f, Some(&group), &hand, &active, rng) {
                            input = next
                        }
                    }
                }
            }
            add(input);
        }
    }
    out.sort_by_key(|o| o.input.id == "play");
    out.truncate(budget + 4);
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
                        if decl["rank"] == crate::cards::standard_rank(card) {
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
                    if min > 128 {
                        return None;
                    }
                    input.rows.insert(name, min as usize);
                }
            }
            "select" => {
                if required {
                    let o = items(&f["options"]).choose(rng)?;
                    let v = o.as_i64().or_else(|| o["value"].as_i64())?;
                    input.values.insert(name, v as i32);
                }
            }
            "player" => {
                if required {
                    input.values.insert(name, *active.choose(rng)? as i32);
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

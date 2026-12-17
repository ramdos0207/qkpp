use super::*;
use crate::{advice::strategy::known, cards, Action, Field, Game, View};

pub(super) fn position(view: &Value, settings: Settings) -> Result<Game> {
    let displays = items(&view["displays"]);
    let shown = |id: &str| displays.iter().find(|d| d["id"] == id);
    let field = items(&view["field"]).last().map(|f| Field {
        cards: items(&f["cards"])
            .iter()
            .map(|c| string(c).into())
            .collect(),
        jokers: items(&f["declarations"])
            .iter()
            .filter_map(|n| n.as_u64().map(|v| v as u8))
            .collect(),
        value: shown("number").map_or("", |d| string(&d["value"])).into(),
        seat: f["seat"].as_u64().unwrap_or_default() as usize,
        stair: false,
    });
    let mut public = View {
        hands: items(&view["hands"])
            .iter()
            .map(|h| items(h).iter().map(|c| string(&c["card"]).into()).collect())
            .collect(),
        turn: view["turn"].as_u64().unwrap() as usize,
        remaining: items(&view["deck"]).len()
            + if settings.refill == "none" {
                0
            } else {
                items(&view["discard"]).len()
            },
        field,
        revolution: shown("revolution").is_some(),
        drew: shown("drawn").is_some(),
        rank: vec![],
        left: vec![],
        passed: vec![],
        log: vec![],
        single_jokers: 0,
        no_draw: false,
        team: false,
        finished: false,
        reverse: false,
        give_to: None,
        can_discard: false,
    };
    for (i, p) in items(&view["players"]).iter().enumerate() {
        if p["left"] == true {
            public.left.push(i)
        } else if p["active"] == false {
            public.rank.push(i)
        }
    }
    Game::from_public(settings, public, &[])
}

// Sample possible opponents' reach, including one draw. A hand with too
// few face cards cannot match the digit count, even with perfect memory.
fn reach(
    table: &Table,
    view: &Value,
    level: u8,
    rng: &mut StdRng,
) -> Result<Vec<Vec<(usize, usize)>>> {
    let mut pool = simulation::unseen(table, view)?;
    let mut samples = vec![];
    for _ in 0..(level.saturating_sub(2) * 8) {
        pool.shuffle(rng);
        let mut hidden = pool.iter();
        let mut players = vec![];
        for (i, h) in items(&view["hands"]).iter().enumerate() {
            let faces = items(h)
                .iter()
                .filter(|c| {
                    let card = string(&c["card"]);
                    cards::rank(if card == "?" {
                        hidden.next().map_or("", String::as_str)
                    } else {
                        card
                    }) >= 10
                })
                .count();
            if i != table.turn() && view["players"][i]["active"] == true {
                players.push((items(h).len(), faces))
            }
        }
        let draw = items(&view["deck"])
            .first()
            .or_else(|| items(&view["discard"]).first());
        if let Some(card) = draw {
            let name = if card == "?" {
                hidden.next().map_or("", String::as_str)
            } else {
                string(card)
            };
            for (size, faces) in &mut players {
                *size += 1;
                *faces += usize::from(cards::rank(name) >= 10)
            }
        }
        samples.push(players)
    }
    Ok(samples)
}

pub(super) fn choices(
    table: &Table,
    g: &Game,
    view: &Value,
    level: u8,
    rng: &mut StdRng,
) -> Result<Vec<Choice>> {
    let mut out = vec![];
    for a in items(&view["actions"]) {
        if a["enabled"] == true && matches!(string(&a["id"]), "draw" | "pass") {
            let mut plan = 0;
            if a["id"] == "draw" && level >= 3 {
                let next = items(&view["deck"])
                    .first()
                    .or_else(|| items(&view["discard"]).first());
                if let Some(card) = next.and_then(Value::as_str).filter(|s| *s != "?") {
                    let mut after = g.clone();
                    after.hands[g.turn].push(card.to_owned());
                    after.drew = true;
                    after.deck.pop_front();
                    plan = known(&after, level).first().map_or(0, |v| v.0);
                }
            }
            out.push(Choice {
                plan,
                input: Input {
                    id: string(&a["id"]).into(),
                    ..Default::default()
                },
                ..Default::default()
            })
        }
    }
    let plans = known(g, level);
    let current = plans.first().map_or(0, |p| p.0);
    out.extend(evaluate(table, g, view, level, rng, &plans)?);
    if level == 5
        && items(&view["log"])
            .iter()
            .all(|row| row["seat"] != g.turn || string(&row["text"]).starts_with("D("))
    {
        if let Some(action) = crate::advice::tactics::replenish(g, level, current) {
            out.push(Choice {
                input: table.action_input(g.turn, action)?,
                plan: -1,
                number: hand_digits(&g.hands[g.turn]),
                guess: true,
                ..Default::default()
            });
        }
    }
    let hand = &g.hands[g.turn];
    let width = g.field.as_ref().map_or(
        if level < 4 {
            hand.len().min(3)
        } else {
            hand.len()
        },
        |f| f.cards.len(),
    );
    if !(3..=18).contains(&width) || width > hand.len() {
        return Ok(out);
    }
    // These permutations do not go through onPlay or Game::evaluate.
    let mut group = hand.clone();
    for _ in 0..32 {
        group.shuffle(rng);
        let cards = group[..width].to_vec();
        let jokers = cards
            .iter()
            .filter(|c| *c == "X")
            .map(|_| rng.gen_range(1..=13))
            .collect::<Vec<_>>();
        let number = cards::number(&cards, &mut jokers.as_slice(), 10)?.to_string();
        if g.field.as_ref().is_some_and(|f| {
            let cmp = (number.len(), &number).cmp(&(f.value.len(), &f.value));
            cmp.is_eq() || cmp.is_lt() != g.revolution
        }) {
            continue;
        }
        let action = Action::Play {
            cards,
            jokers,
            factors: vec![],
        };
        out.push(Choice {
            input: table.action_input(g.turn, action)?,
            number,
            guess: true,
            ..Default::default()
        });
    }
    Ok(out)
}

pub(super) fn evaluate(
    table: &Table,
    g: &Game,
    view: &Value,
    level: u8,
    rng: &mut StdRng,
    plans: &[(i32, crate::Candidate)],
) -> Result<Vec<Choice>> {
    let mut out = vec![];
    let samples = reach(table, view, level, rng)?;
    for (plan, c) in plans.iter().take(160) {
        let Action::Play { cards, factors, .. } = &c.action else {
            continue;
        };
        let width = cards.len();
        let flip = factors.is_empty() && c.value == "1729";
        let cut = factors.is_empty() && matches!(c.value.as_str(), "57" | "X");
        let replies = if cut {
            0
        } else {
            samples
                .iter()
                .filter(|players| {
                    players.iter().any(|&(n, faces)| {
                        n >= width
                            && if g.revolution ^ flip {
                                width + width.saturating_sub(n - faces) <= c.value.len()
                            } else {
                                width + faces.min(width) >= c.value.len()
                            }
                    })
                })
                .count()
                * 100
                / samples.len().max(1)
        };
        out.push(Choice {
            input: table.action_input(g.turn, c.action.clone())?,
            number: c.value.clone(),
            plan: *plan,
            replies: replies as i32,
            guess: false,
        });
    }
    Ok(out)
}

fn hand_digits(hand: &[String]) -> String {
    hand.iter()
        .map(|c| cards::rank(c).min(13).to_string())
        .collect()
}

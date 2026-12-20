//! Classify the whole field before filtering out opponents and bots. Only the
//! resulting per-play facts are needed when aggregating a player's statistics.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) enum Outcome {
    Lost,
    Miss,
    Other,
    Regained,
    Unanswered,
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub(super) enum FieldPlay {
    Lead {
        starter: bool,
        opening: bool,
        first_cards: usize,
        outcome: Outcome,
    },
    Reply {
        answered: bool,
    },
}

/// Keys are one-based score sheet steps, including intervening passes and draws.
pub(super) fn classify(game: &Game) -> BTreeMap<usize, FieldPlay> {
    let mut plays = BTreeMap::new();
    if game.settings.is_classic() {
        return plays;
    }
    // Same definition as the history filter: the first play that left a field.
    let first_cards = game
        .log
        .iter()
        .find_map(|m| match &m.action {
            Action::Play { cards, .. } if !m.penalty && !m.clear => Some(cards.len()),
            _ => None,
        })
        .unwrap_or(0);
    let mut opened = HashSet::new();
    // First and most recent successful play on the current field.
    let mut field = None;
    for (index, m) in game.log.iter().enumerate() {
        let step = index + 1;
        if let Action::Play { factors, .. } = &m.action
            && !m.disqualified
        {
            if let Some((start, previous)) = field {
                if !m.penalty {
                    if let Some(FieldPlay::Reply { answered }) = plays.get_mut(&previous) {
                        *answered = true;
                    }
                    plays.insert(step, FieldPlay::Reply { answered: false });
                    field = Some((start, step));
                }
            } else if m.value != "X"
                && !(m.value == "57" && m.clear && factors.is_empty() && game.settings.cut57)
            {
                plays.insert(
                    step,
                    FieldPlay::Lead {
                        starter: m.seat == game.initial_turn(),
                        opening: opened.insert(m.seat),
                        first_cards,
                        outcome: if m.penalty {
                            Outcome::Miss
                        } else {
                            Outcome::Other
                        },
                    },
                );
                if !m.penalty {
                    field = Some((step, step));
                }
            }
        }
        if m.clear {
            // Use the committed turn: the next logged action might be an
            // out-of-turn resignation. A game-ending clear has no next lead.
            if let Some((start, last)) = field.take()
                && let Some(next) = m.next_turn
                && let Some(FieldPlay::Lead { outcome, .. }) = plays.get_mut(&start)
            {
                let owner = game.log[start - 1].seat;
                *outcome = match (last == start, next == owner) {
                    (true, true) => Outcome::Unanswered,
                    (false, false) => Outcome::Lost,
                    (false, true) if game.log[last - 1].seat == owner => Outcome::Regained,
                    _ => Outcome::Other,
                };
            }
        }
    }
    plays
}

pub(crate) fn restore_field_plays(db: &mut Db) {
    for g in db.stats.games.iter_mut() {
        if g.hands.is_empty() || g.hands.iter().any(|h| h.field_play.is_some()) {
            continue;
        }
        if let Some(game) = db.play.finished_score_sheet(&g.id) {
            let mut plays = classify(&game);
            for h in &mut g.hands {
                h.field_play = plays.remove(&h.step);
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReplyQuery {
    pub size: i32,
    #[serde(default)]
    pub term: String,
    #[serde(default)]
    pub by_value: bool,
    #[serde(default)]
    pub offset: i32,
}

impl ReplyQuery {
    pub fn parse(data: &Value) -> Result<Self, String> {
        let err = "返しの枚数、札の並び、表示位置を確認してください。";
        let mut query: Self = serde_json::from_value(data.clone()).map_err(|_| err)?;
        query.term = query.term.trim().to_ascii_uppercase();
        if !(1..=864).contains(&query.size)
            || query.offset < 0
            || query.term.len() > 1728
            || !query
                .term
                .bytes()
                .all(|c| c.is_ascii_digit() || b"ATJQKX".contains(&c))
        {
            return Err(err.into());
        }
        Ok(query)
    }
}

type LeadKey = (bool, bool, usize, usize, Outcome);

#[derive(Default)]
pub(super) struct Explorer<'a> {
    leads: BTreeMap<LeadKey, (usize, usize)>,
    sizes: BTreeMap<(usize, usize), (usize, usize)>,
    replies: HashMap<(&'a str, &'a str), (usize, usize)>,
}

impl<'a> Explorer<'a> {
    pub fn count(&mut self, h: &'a Hand, game: &Match, query: Option<&ReplyQuery>) {
        let size = h.cards.len();
        match (h.field_play, query) {
            (
                Some(FieldPlay::Lead {
                    starter,
                    opening,
                    first_cards,
                    outcome,
                }),
                None,
            ) => {
                let row = self
                    .leads
                    .entry((starter, opening, first_cards, size, outcome))
                    .or_default();
                row.0 += 1;
                row.1 += usize::from(game.won(&h.uid));
            }
            (Some(FieldPlay::Reply { answered }), filter) => {
                let row = if let Some(q) = filter {
                    if size != q.size as usize
                        || !(q.term.is_empty() || q.term == h.cards || q.term == h.number)
                    {
                        return;
                    }
                    self.replies.entry((&h.cards, &h.number)).or_default()
                } else {
                    let digits = if h.number == "X" { 0 } else { h.number.len() };
                    self.sizes.entry((size, digits)).or_default()
                };
                row.0 += 1;
                row.1 += usize::from(answered);
            }
            _ => {}
        }
    }

    pub fn summary(self) -> (Vec<Value>, Vec<Value>) {
        let leads = self
            .leads
            .into_iter()
            .map(
                |((starter, opening, first_cards, size, outcome), (count, wins))| {
                    json!({"starter":starter,"opening":opening,"firstCards":first_cards,"size":size,
                   "outcome":outcome,"count":count,"wins":wins})
                },
            )
            .collect();
        let sizes = self.sizes.into_iter().map(|((size, digits), (count, answered))|
            json!({"size":size,"digits":digits,"count":count,"answered":answered})
        ).collect();
        (leads, sizes)
    }

    pub fn page(self, query: &ReplyQuery) -> Value {
        let mut entries = self.replies.into_iter().collect::<Vec<_>>();
        entries.sort_unstable_by_key(|&((cards, number), (count, _))| {
            (
                std::cmp::Reverse(if query.by_value { 0 } else { count }),
                std::cmp::Reverse((number == "X", number.len(), number)),
                cards,
            )
        });
        let total = entries.len();
        let rows = entries.into_iter().skip(query.offset as usize).take(30)
            .map(|((cards, number), (count, answered))|
                json!({"cards":cards,"number":number,"count":count,"answered":answered}))
            .collect::<Vec<_>>();
        json!({"total":total,"rows":rows})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(text: &str) -> Vec<String> {
        text.chars().map(|c| c.to_string()).collect()
    }

    fn play(game: &mut Game, hand: &str) {
        let action = match hand {
            "-" => Action::Pass,
            "D" => Action::Draw,
            _ => Action::Play {
                cards: cards(hand),
                jokers: vec![],
                factors: vec![],
            },
        };
        game.act(game.turn, action).unwrap();
    }

    #[test]
    fn field_control_and_replies_use_the_entire_sequence() {
        let mut game = Game::position(
            Default::default(),
            vec![cards("2TK35"), cards("57X223KJK728")],
            vec![],
            None,
            1,
            false,
        )
        .unwrap();
        for hand in [
            "57", "X", "223", "2TK", "KJK", "-", "7", "-", "2", "3", "-", "5",
        ] {
            play(&mut game, hand);
        }
        assert!(game.finished());
        let plays = classify(&game);
        assert_eq!(plays.len(), 7);
        assert_eq!(
            plays[&3],
            FieldPlay::Lead {
                starter: true,
                opening: true,
                first_cards: 3,
                outcome: Outcome::Regained,
            }
        );
        assert_eq!(plays[&4], FieldPlay::Reply { answered: true });
        assert_eq!(plays[&5], FieldPlay::Reply { answered: false });
        assert_eq!(
            plays[&7],
            FieldPlay::Lead {
                starter: true,
                opening: false,
                first_cards: 3,
                outcome: Outcome::Unanswered,
            }
        );
        assert_eq!(
            plays[&9],
            FieldPlay::Lead {
                starter: true,
                opening: false,
                first_cards: 3,
                outcome: Outcome::Lost,
            }
        );
        assert_eq!(plays[&10], FieldPlay::Reply { answered: false });
        assert_eq!(
            plays[&12],
            FieldPlay::Lead {
                starter: false,
                opening: true,
                first_cards: 3,
                outcome: Outcome::Other,
            }
        );
        let mut db = Db::default();
        db.users.insert("me".into(), User::default());
        finish(&mut db, "a", &game, &["me".into(), "bot:1".into()], false);
        let all = read(&db, "me", "stats.numbers", &json!({"scope":"all"})).unwrap();
        assert_eq!(
            all["leads"],
            json!([{"starter":false, "opening":true, "firstCards":3,
            "outcome":"other", "size":1, "count":1, "wins":1}])
        );
        assert_eq!(
            all["replySizes"],
            json!([
                {"size":1,"digits":1,"count":1,"answered":0},
                {"size":3,"digits":5,"count":1,"answered":1}
            ])
        );
        for term in ["2tk", "21013", ""] {
            let page = read(&db, "me", "stats.replies", &json!({"size":3,"term":term})).unwrap();
            assert_eq!(
                page,
                json!({"total":1,"rows":[{"cards":"2TK","number":"21013","count":1,"answered":1}]})
            );
        }
        for filters in [
            json!({"matchType":"human"}),
            json!({"people":3}),
            json!({"term":"KJK"}),
            json!({"preset":"classic"}),
        ] {
            let mut data = filters;
            data["size"] = json!(3);
            assert_eq!(read(&db, "me", "stats.replies", &data).unwrap()["total"], 0);
        }
        assert!(read(&db, "me", "stats.replies", &json!({"size":0})).is_err());
    }

    #[test]
    fn immediate_cuts_can_answer_and_the_next_action_need_not_be_on_turn() {
        let mut game = Game::position(
            Default::default(),
            vec![cards("237"), cards("575"), cards("37")],
            vec![],
            None,
            0,
            false,
        )
        .unwrap();
        play(&mut game, "23");
        play(&mut game, "57");
        assert_eq!(game.turn, 1);
        game.act(2, Action::Leave).unwrap();
        play(&mut game, "5");
        let plays = classify(&game);
        assert_eq!(
            plays[&1],
            FieldPlay::Lead {
                starter: true,
                opening: true,
                first_cards: 2,
                outcome: Outcome::Lost,
            }
        );
        assert_eq!(plays[&2], FieldPlay::Reply { answered: false });
        assert_eq!(
            plays[&4],
            FieldPlay::Lead {
                starter: false,
                opening: true,
                first_cards: 2,
                outcome: Outcome::Other,
            }
        );
    }

    #[test]
    fn missed_lead_counts_once_and_failed_replies_do_not_answer() {
        let mut game = Game::position(
            Default::default(),
            vec![cards("4937"), cards("257")],
            cards("A"),
            None,
            0,
            false,
        )
        .unwrap();
        for hand in ["D", "4", "2", "3", "5", "9"] {
            play(&mut game, hand);
        }
        let plays = classify(&game);
        assert_eq!(
            plays[&2],
            FieldPlay::Lead {
                starter: true,
                opening: true,
                first_cards: 1,
                outcome: Outcome::Miss,
            }
        );
        assert_eq!(plays[&4], FieldPlay::Reply { answered: true });
        assert_eq!(plays[&5], FieldPlay::Reply { answered: false });
        assert!(!plays.contains_key(&6));
    }
}

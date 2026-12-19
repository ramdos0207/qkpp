use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FieldRun {
    pub cards: usize,
    pub turns: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnSummary {
    pub turns: usize,
    pub fields: Vec<FieldRun>,
    pub more_fields: bool,
}

impl Table {
    /// Use the committed movements, even when earlier replay frames have expired.
    /// Neither the card identities nor the contents of hands are needed.
    pub fn turn_summary(&self, limit: usize) -> TurnSummary {
        summarize(&self.pos.history, limit)
    }
}

fn summarize(history: &[Record], limit: usize) -> TurnSummary {
    const FIELD: i32 = -3;
    let mut summary = TurnSummary::default();
    let mut last_turn = None;
    let mut field_turn = None;
    let mut on_field = 0usize;
    for record in history {
        let turn = Some(record.turn);
        if record.input.id != "$leave" && last_turn != turn {
            summary.turns += 1;
            last_turn = turn;
        }
        if summary.more_fields {
            continue;
        }
        let mut added = 0;
        for &(_, from, to) in &record.moves {
            if from == FIELD {
                on_field = on_field.saturating_sub(1);
                if on_field == 0 {
                    field_turn = None;
                    added = 0;
                }
            }
            if to == FIELD {
                on_field += 1;
                added += 1;
            }
        }
        // Only count turns that establish or update a field. A play that
        // clears immediately leaves no field for the next player to answer.
        if added == 0 || field_turn == turn {
            continue;
        }
        if field_turn.is_none() {
            if summary.fields.len() == limit {
                summary.more_fields = true;
                continue;
            }
            summary.fields.push(FieldRun {
                cards: added,
                turns: 1,
            });
        } else if let Some(field) = summary.fields.last_mut() {
            field.turns += 1;
        }
        field_turn = turn;
    }
    summary
}

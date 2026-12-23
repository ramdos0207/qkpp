use super::{Position, Result};
use serde::Serialize;
use std::io::{self, Write};

const LIMIT: usize = 64 * 1024 * 1024;
// One mandatory timeout/leave record (including all 17 lines) twice,
// plus the final ranks and places. No rule code runs during recovery.
const RECOVERY: usize = 4096;

// Count compact UTF-8 JSON, including escaping, without allocating a copy.
fn bytes(value: &impl Serialize) -> usize {
    struct Counter(usize);
    impl Write for Counter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut count = Counter(0);
    serde_json::to_writer(&mut count, value).expect("serializable table data");
    count.0
}

fn required(games: &[Position], p: &mut Position) -> usize {
    // Only committed rows and archived games are immutable. Rebuild their
    // sizes lazily after loading a table, including tables saved before the cap.
    let past = games
        .iter()
        .map(|g| *g.archived_bytes.get_or_init(|| bytes(g)))
        .sum::<usize>();
    let history = std::mem::take(&mut p.history);
    let rows = history
        .iter()
        .map(|r| *r.recorded_bytes.get_or_init(|| bytes(r)))
        .sum::<usize>()
        + history.len().saturating_sub(1);
    // Reserve the complete Position that will be appended to games. Its
    // empty history already includes the brackets. Add games' brackets and
    // the comma for each preceding game.
    let games_bytes = 2 + past + games.len() + bytes(p) + rows;
    p.history = history;
    let state = [&p.game_state, &p.turn_state, &p.field_state]
        .into_iter()
        .chain(p.seats.iter().map(|s| &s.state))
        .chain(p.field.iter().map(|play| &play.state))
        .map(bytes)
        .sum::<usize>();
    games_bytes + 2 + rows + state
}

pub(super) fn check(games: &[Position], p: &mut Position) -> Result<()> {
    let reserve = if p.ranks.is_empty() { RECOVERY } else { 0 };
    if required(games, p) + reserve > LIMIT {
        return Err("卓の履歴と状態の保存上限（64 MiB）を超えます。".into());
    }
    Ok(())
}

// If this fallback would consume the last reserve, end the game now.
pub(super) fn can_recover_twice(games: &[Position], p: &mut Position) -> bool {
    required(games, p) + 2 * RECOVERY <= LIMIT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{Bundle, Play, Record, Table, Trial, MAX_PLAYERS};
    use crate::Action;

    fn table() -> Table {
        Table::new(
            Bundle::builtin("standard").unwrap(),
            (0..MAX_PLAYERS).map(|i| i.to_string()).collect(),
            57,
            Some(0),
        )
        .unwrap()
    }

    #[test]
    fn matches_stored_json_including_escaped_state_and_final_copy() {
        let mut t = table();
        let p = &mut t.pos;
        p.game_state.insert("rule\0key".into(), "数\n譜".into());
        p.field_state.insert("x".into(), "\\\"".into());
        p.turn_state.insert("y".into(), "1".into());
        p.seats[3].state.insert("seat".into(), "2".into());
        p.field.push(Play::default());
        p.field[0].state.insert("play".into(), "3".into());
        p.history = vec![
            Record {
                lines: vec!["札\t".into()],
                ..Default::default()
            };
            2
        ];
        p.ranks = vec![1; MAX_PLAYERS];
        t.games = vec![p.clone(), p.clone()];
        let measured = required(&t.games, p);
        t.games.push(p.clone());
        let stored = serde_json::to_vec(&t).unwrap();
        let p = &t.pos;
        let mut loaded: Table = serde_json::from_slice(&stored).unwrap();
        let actual = bytes(&t.games)
            + bytes(&p.history)
            + bytes(&p.game_state)
            + bytes(&p.field_state)
            + bytes(&p.turn_state)
            + p.seats.iter().map(|s| bytes(&s.state)).sum::<usize>()
            + bytes(&p.field[0].state);
        assert_eq!(measured, actual);
        loaded.games.pop();
        assert_eq!(required(&loaded.games, &mut loaded.pos), actual);
    }

    #[test]
    fn capacity_boundary_rolls_back_actions_and_keeps_system_exit_available() {
        let mut t = table();
        let mut past = t.pos.clone();
        past.ranks = vec![1; MAX_PLAYERS];
        past.history.push(Record::default());
        let padding = LIMIT - RECOVERY - required(&[], &mut t.pos) - bytes(&past) - 1;
        past.history[0].tag = "x".repeat(padding);
        t.games.push(past);
        assert_eq!(required(&t.games, &mut t.pos) + RECOVERY, LIMIT);
        check(&t.games, &mut t.pos).unwrap();
        t.pos.game_state.insert("extra".into(), "1".into());
        assert!(check(&t.games, &mut t.pos).is_err());
        t.pos.game_state.remove("extra");

        let before = serde_json::to_vec(&t.pos).unwrap();
        let input = t.action_input(t.turn(), Action::Draw).unwrap();
        assert!(t.act(t.turn(), 0, input, 0).unwrap_err().contains("64 MiB"));
        assert_eq!(serde_json::to_vec(&t.pos).unwrap(), before);
        assert!(t.replay.is_empty());
        assert_eq!(t.games.len(), 1);
        t.timeup(u32::MAX).unwrap();
        assert!(t.finished());
        assert_eq!(t.revision(), 1);
        assert_eq!(t.games.len(), 2);
        assert!(required(&t.games[..1], &mut t.pos) <= LIMIT);

        let mut trial = Trial {
            table: Some(t),
            ..Default::default()
        };
        trial
            .execute(serde_json::json!({"op":"events.undo","batch":true}))
            .unwrap();
        let t = trial.table.as_mut().unwrap();
        assert_eq!(t.revision(), 0);
        assert_eq!(t.games.len(), 1);
        t.leave(15).unwrap();
        assert!(t.finished());
        assert_eq!(t.ranks()[15], 16);
        assert!(required(&t.games[..1], &mut t.pos) <= LIMIT);
    }
}

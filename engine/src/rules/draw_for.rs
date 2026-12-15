//! Draws caused by an accepted play. No card identities are persisted in
//! the move record, so every viewer can share exactly this public effect.
//! Replay draws from the original deck using the previously recorded count.

use super::{custom, Facts, Module, Reads, Trace, BAD};
use crate::{Action, Game, MoveRecord};

#[derive(Clone, Copy)]
pub(crate) struct DrawFor {
    pub seat: usize,
    pub requested: usize,
    pub count: usize,
}

impl DrawFor {
    pub(crate) fn recorded(m: &MoveRecord) -> Option<Self> {
        Some(Self {
            seat: m.draw_to?,
            requested: m.draw_requested?,
            count: m.draw_count.unwrap_or_default(),
        })
    }

    pub(crate) fn valid(m: &MoveRecord, players: usize) -> bool {
        if let Some(d) = Self::recorded(m) {
            matches!(m.action, Action::Play { .. })
                && !m.penalty
                && d.seat < players
                && d.seat != m.seat
                && (1..=4).contains(&d.requested)
                && m.draw_count.is_none_or(|n| (1..=d.requested).contains(&n))
        } else {
            m.draw_to.is_none() && m.draw_requested.is_none() && m.draw_count.is_none()
        }
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn write(self, result: &mut serde_json::Value) {
        result["drawTo"] = self.seat.into();
        result["drawRequested"] = self.requested.into();
        if self.count > 0 {
            result["drawCount"] = self.count.into();
        }
    }
}

pub(super) fn resolve<T: Trace>(
    game: &Game,
    modules: &[(usize, &Module)],
    facts: &mut Facts,
    flags: i32,
    trace: &mut T,
) -> Result<Option<DrawFor>, String> {
    let mut selected = None;
    facts.slots[25] = flags;
    for &(i, m) in modules {
        let mut runner = custom(m)?;
        let f = runner.draw_for.ok_or(BAD)?;
        (facts.params, facts.lists) = game.settings.arguments(m);
        facts.reads = Reads::new(T::ENABLED, m, "drawFor");
        let code = runner.execute(f, facts)?;
        match code {
            0 => {
                trace.draw(i, flags, None, true, &facts.reads);
                continue;
            }
            -1 => selected = None,
            _ => {
                let id = code >> 8;
                let requested = (code & 255) as usize;
                if id <= 0
                    || id as usize > game.hands.len()
                    || id as usize == game.turn + 1
                    || !(1..=4).contains(&requested)
                {
                    return Err(facts.reads.invalid(
                        code,
                        &format!(
                            "「{}」の drawFor で、自分以外の席と1〜4枚を指定してください。",
                            m.name
                        ),
                    ));
                }
                let seat = id as usize - 1;
                // A previously selected seat may have left or finished
                // while this rule was waiting to fire. Skip this effect.
                if game.rank.contains(&seat) || game.left.contains(&seat) {
                    trace.draw(i, flags, None, true, &facts.reads);
                    continue;
                }
                selected = Some(DrawFor {
                    seat,
                    requested,
                    count: requested.min(game.remaining()),
                });
            }
        }
        trace.draw(i, flags, selected, false, &facts.reads);
    }
    Ok(selected)
}

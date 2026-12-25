//! The server owns the deadlines. A draw consumes part of the *same* turn.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    None,
    PerTurn,
    Fischer,
    Correspondence,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    pub mode: Mode,
    pub seconds: u32,
    pub increment: u32,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            mode: Mode::PerTurn,
            seconds: 60,
            increment: 5,
        }
    }
}

impl Clock {
    pub fn validate(&self) -> Result<(), String> {
        if self.mode == Mode::None {
            return Ok(());
        }
        if self.mode == Mode::Correspondence {
            if !(3600..=2_592_000).contains(&self.seconds) {
                return Err("通信対局の制限時間は1時間から30日にしてください。".into());
            }
            return Ok(());
        }
        if !(5..=86_400).contains(&self.seconds) {
            return Err("持ち時間は5秒から24時間にしてください。".into());
        }
        if self.mode == Mode::Fischer && !(1..=3600).contains(&self.increment) {
            return Err("加算時間は1秒から60分にしてください。".into());
        }
        Ok(())
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Timers {
    pub since: i64,
    pub deadline: Option<i64>,
    pub bank: Vec<i64>,
    pub misses: Vec<u32>,
}

impl Timers {
    pub fn new(clock: Clock, players: usize, now: i64) -> Self {
        let bank = vec![clock.seconds as i64 * 1000; players];
        Self {
            since: now,
            deadline: (clock.mode != Mode::None).then_some(now + bank[0]),
            bank,
            misses: vec![0; players],
        }
    }

    pub fn expired(&self, now: i64) -> bool {
        self.deadline.is_some_and(|t| t <= now)
    }

    pub fn advance(&mut self, clock: Clock, from: usize, to: usize, now: i64, timeout: bool) {
        if timeout {
            self.misses[from] += 1;
        } else {
            self.misses[from] = 0;
        }
        if clock.mode == Mode::Fischer {
            let elapsed = (now - self.since).max(0);
            self.bank[from] = (self.bank[from] - elapsed).max(0) + clock.increment as i64 * 1000;
        }
        self.since = now;
        self.deadline = (clock.mode != Mode::None).then_some(now + self.bank[to]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fischer_debits_the_right_person_on_a_cut() {
        let clock = Clock {
            mode: Mode::Fischer,
            ..Clock::default()
        };
        let mut t = Timers::new(clock, 2, 0);
        t.advance(clock, 0, 0, 14_000, false);
        assert_eq!(t.bank, [51_000, 60_000]);
        assert_eq!(t.deadline, Some(65_000));
        t.advance(clock, 0, 1, 65_200, true);
        assert_eq!(t.bank, [5_000, 60_000]);
        assert_eq!(t.deadline, Some(125_200));
        assert_eq!(t.misses, [1, 0]);
    }
    #[test]
    fn per_turn_uses_an_absolute_deadline() {
        let clock = Clock::default();
        let mut t = Timers::new(clock, 2, 0);
        assert!(t.expired(60_000));
        t.advance(clock, 1, 0, 60_000, true);
        assert!(!t.expired(119_999));
        assert!(t.expired(120_000));
    }
    #[test]
    fn untimed_never_expires() {
        let clock = Clock {
            mode: Mode::None,
            ..Clock::default()
        };
        assert!(!Timers::new(clock, 2, 0).expired(i64::MAX));
    }
}

//! Off-lock bot workers. Built-ins keep their own pool. User strategies share
//! one time-sliced worker and cannot queue behind or occupy either built-in worker.
use super::room::Room;
use qk_engine::events::{
    Input, Table,
    bot::{Policy, Thinking},
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, OnceLock, Weak, mpsc},
    time::{Duration, Instant},
};

type Answer = OnceLock<(Value, u64)>;

#[derive(Clone)]
pub struct Job {
    ready: Arc<Answer>,
    started: i64,
    max_delay: u64,
}
struct Request {
    room: String,
    table: Table,
    seat: usize,
    level: u8,
    policy: Policy,
    built_in_bots_only: bool,
    ready: Weak<Answer>,
    deadline: Option<Instant>,
}

impl Request {
    fn advance(&mut self, turn: &mut Option<Thinking>) -> Result<Option<(Input, u64)>, String> {
        let Some(deadline) = self.deadline else {
            return self
                .table
                .bot_turn_in_room(
                    self.seat,
                    self.level,
                    rand::random(),
                    &self.policy,
                    self.built_in_bots_only,
                )
                .map(Some);
        };
        if turn.is_none() {
            if Instant::now() >= deadline {
                return Err("botの思考時間が終了しました。".into());
            }
            *turn = Some(self.table.start_custom_bot(
                self.level,
                rand::random(),
                &self.policy,
                self.built_in_bots_only,
                deadline,
            )?);
        }
        turn.as_mut().unwrap().step()
    }

    // A dropped room job cancels both queued and partially evaluated turns.
    fn finished(&mut self, turn: &mut Option<Thinking>) -> bool {
        if self.ready.strong_count() == 0 {
            return true;
        }
        let decision = catch_unwind(AssertUnwindSafe(|| self.advance(turn)));
        let (action, delay) = match decision {
            Ok(Ok(None)) => return false,
            Ok(Ok(Some((input, ms)))) => (Some(input), ms),
            Ok(Err(error)) => {
                eprintln!("bot failed in room {}: {error}", self.room);
                (None, 750)
            }
            Err(_) => {
                eprintln!("bot panicked in room {}", self.room);
                (None, 750)
            }
        };
        if let Some(ready) = self.ready.upgrade() {
            // A null action expires just this revision. The room validates the move and clock.
            let request = json!({
                "id":1, "op":"play.action",
                "data":{"id":self.room,"index":self.table.revision(),"action":action}
            });
            let _ = ready.set((request, delay));
        }
        true
    }
}

fn workers() -> &'static mpsc::SyncSender<Request> {
    static QUEUE: OnceLock<mpsc::SyncSender<Request>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<Request>(16);
        let receiver = Arc::new(Mutex::new(receiver));
        for _ in 0..2 {
            let receiver = receiver.clone();
            std::thread::spawn(move || {
                loop {
                    let msg = receiver.lock().unwrap().recv();
                    let Ok(mut request) = msg else { return };
                    request.finished(&mut None);
                }
            });
        }
        sender
    })
}

fn custom_worker() -> &'static mpsc::SyncSender<Request> {
    static QUEUE: OnceLock<mpsc::SyncSender<Request>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel(16);
        std::thread::spawn(move || schedule(receiver));
        sender
    })
}

fn schedule(receiver: mpsc::Receiver<Request>) {
    let mut turns = VecDeque::new();
    loop {
        if turns.is_empty() {
            let Ok(request) = receiver.recv() else { return };
            turns.push_back((request, None));
        }
        // Bound retained Wasm instances as well as the submission channel.
        while turns.len() < 16 {
            let Ok(request) = receiver.try_recv() else {
                break;
            };
            turns.push_back((request, None));
        }
        let (mut request, mut turn) = turns.pop_front().unwrap();
        let started = Instant::now();
        if !request.finished(&mut turn) {
            turns.push_back((request, turn));
        }
        // Even a single busy table must leave CPU time for the rest of the server.
        std::thread::sleep(started.elapsed());
    }
}

// The room clock is polled every 500 ms. Reserve two ticks to deliver a move.
// A long correspondence clock or an untimed room cannot lease a worker indefinitely.
fn budget(deadline: Option<i64>, now: i64) -> Duration {
    let Some(end) = deadline else {
        return Duration::from_secs(60);
    };
    let left = end.saturating_sub(now).max(0) as u64;
    Duration::from_millis((left - (left / 2).min(1_000)).min(60_000))
}

pub fn start(room: &Room, now: i64) -> Option<Job> {
    let table = room.event_game.as_ref()?;
    let seat = table.turn();
    let player = &room.players[seat];
    let custom = player.policy.is_custom();
    let limit = custom.then(|| budget(room.timer.deadline, now));
    let deadline = limit.map(|duration| Instant::now() + duration);
    let job = Job {
        started: now,
        ready: Arc::new(OnceLock::new()),
        max_delay: limit.map_or(u64::MAX, |duration| duration.as_millis() as u64),
    };
    let sender = if custom { custom_worker() } else { workers() };
    sender
        .try_send(Request {
            room: room.id.clone(),
            table: table.sandbox(),
            seat,
            level: player.level,
            policy: player.policy.clone(),
            built_in_bots_only: room.players.iter().enumerate().all(|(seat, p)| {
                !table.active(seat) || (p.level > 0 && !matches!(p.policy, Policy::Custom(_)))
            }),
            ready: Arc::downgrade(&job.ready),
            deadline,
        })
        .ok()?;
    Some(job)
}

impl Job {
    pub fn poll(&self, now: i64) -> Option<Value> {
        let (request, delay) = self.ready.get()?;
        (now >= self.started + (*delay).min(self.max_delay) as i64).then(|| request.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use qk_engine::events::Bundle;

    #[test]
    fn time_budget_uses_the_remaining_clock_and_bounds_long_games() {
        assert_eq!(budget(Some(60_000), 0), Duration::from_secs(59));
        assert_eq!(budget(Some(60_000), 55_000), Duration::from_secs(4));
        assert_eq!(budget(Some(60_000), 59_000), Duration::from_millis(500));
        assert_eq!(budget(Some(60_000), 61_000), Duration::ZERO);
        assert_eq!(budget(Some(86_400_000), 0), Duration::from_secs(60));
        assert_eq!(budget(None, 0), Duration::from_secs(60));
    }

    #[test]
    fn a_spinning_wasm_turn_yields_to_another_room_and_stops_when_dropped() {
        let table = Table::new(
            Bundle::builtin("doubt").unwrap(),
            vec!["A".into(), "B".into()],
            57,
            Some(0),
        )
        .unwrap();
        let make = |policy, ready: &Arc<Answer>| Request {
            room: "test".into(),
            table: table.sandbox(),
            seat: 0,
            level: 3,
            policy,
            built_in_bots_only: true,
            ready: Arc::downgrade(ready),
            deadline: Some(Instant::now() + Duration::from_secs(10)),
        };
        let spin = wat::parse_str(
            r#"(module (@custom "qk.bot.sdk" "\01") (func (export "choose") (param i32 i32) (result i32)
                (loop br 0) unreachable))"#,
        )
        .unwrap();
        let slow = Arc::new(Answer::new());
        let fast = Arc::new(Answer::new());
        let (sender, receiver) = mpsc::sync_channel(2);
        sender
            .send(make(Policy::Custom(STANDARD.encode(spin)), &slow))
            .unwrap();
        let fast_bot = qk_engine::events::bot::strategy("doubt")
            .unwrap()
            .to_owned();
        sender.send(make(Policy::Custom(fast_bot), &fast)).unwrap();
        drop(sender);
        let worker = std::thread::spawn(move || schedule(receiver));
        let end = Instant::now() + Duration::from_secs(3);
        while fast.get().is_none() {
            assert!(Instant::now() < end, "the second room was starved");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(fast.get().unwrap().0["data"]["action"]["id"], "play");
        assert!(slow.get().is_none());
        drop(slow);
        worker.join().unwrap();
        assert!(
            Instant::now() < end,
            "the cancelled turn ran until its deadline"
        );
    }
}

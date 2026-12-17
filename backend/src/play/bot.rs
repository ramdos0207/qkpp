//! Bounded, off-lock worker pool. Only the seat view and sampled
//! positions enter the policy. Results still go through play.action.
use super::room::Room;
use qk_engine::{
    Settings,
    events::{Table, bot::Policy},
};
use serde_json::{Value, json};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, OnceLock, mpsc},
};

#[derive(Clone)]
pub struct Job {
    ready: Arc<OnceLock<(Value, u64)>>,
    started: i64,
}
struct Request {
    room: String,
    table: Table,
    seat: usize,
    level: u8,
    policy: Policy,
    settings: Option<Settings>,
    job: Job,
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
                    let Ok(Request {
                        room,
                        mut table,
                        seat,
                        level,
                        policy,
                        settings,
                        job,
                    }) = msg
                    else {
                        return;
                    };
                    // Bind the proposal to the exact revision originally seen
                    // by this client, even if play continues during search.
                    let index = table.revision();
                    let (action, delay) = catch_unwind(AssertUnwindSafe(|| {
                        table.bot_turn(seat, level, rand::random(), &policy, settings.as_ref())
                    }))
                    .ok()
                    .and_then(Result::ok)
                    .map(|(input, ms)| (Some(input), ms))
                    .unwrap_or((None, 750));
                    // A null action asks the room to end this turn as a timeout.
                    let request = json!({
                        "id":1, "op":"play.action",
                        "data":{"id":room,"index":index,"action":action}
                    });
                    let _ = job.ready.set((request, delay));
                }
            });
        }
        sender
    })
}

pub fn start(room: &Room, now: i64) -> Option<Job> {
    let table = room.event_game.as_ref()?;
    let seat = table.turn();
    let player = &room.players[seat];
    let job = Job {
        started: now,
        ready: Arc::new(OnceLock::new()),
    };
    workers()
        .try_send(Request {
            room: room.id.clone(),
            table: table.sandbox(),
            seat,
            level: player.level,
            policy: player.policy.clone(),
            settings: room.standard().then(|| room.config.settings.clone()),
            job: job.clone(),
        })
        .ok()?;
    Some(job)
}

impl Job {
    pub fn poll(&self, now: i64) -> Option<Value> {
        let (request, delay) = self.ready.get()?;
        (now >= self.started + *delay as i64).then(|| request.clone())
    }
}

//! A bot is an in-process client. The worker receives a sandbox copy of the
//! table without replay frames. The policy reads only the bot seat's own view
//! and uses the sandbox solely to learn whether a candidate is accepted, the
//! same answer a human gets by submitting it. Never read hidden cards here.
use qk_engine::events::Table;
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
    job: Job,
}

fn think(table: &mut Table, seat: usize, level: u8) -> Option<Value> {
    let input = table.bot_input(seat, level, rand::random()).ok()?;
    serde_json::to_value(input).ok()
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
                        job,
                    }) = msg
                    else {
                        return;
                    };
                    // Bind the proposal to the exact revision originally seen
                    // by this client, even if play continues during search.
                    let index = table.revision();
                    let action = catch_unwind(AssertUnwindSafe(|| think(&mut table, seat, level)))
                        .ok()
                        .flatten();
                    // A null action asks the room to end this turn as a timeout.
                    let request = json!({
                        "id":1, "op":"play.action",
                        "data":{"id":room,"index":index,"action":action}
                    });
                    let _ = job
                        .ready
                        .set((request, 600 + 200 * u64::from(level.min(5))));
                }
            });
        }
        sender
    })
}

pub fn start(room: &str, table: &Table, seat: usize, level: u8, now: i64) -> Option<Job> {
    let job = Job {
        started: now,
        ready: Arc::new(OnceLock::new()),
    };
    workers()
        .try_send(Request {
            room: room.into(),
            table: table.sandbox(),
            seat,
            level,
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

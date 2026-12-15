//! Bots only propose an action. The room validates it through the same engine
//! and clock path as a human request. Search must never block the room lock.
use qk_engine::{Action, Game};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, OnceLock, mpsc},
};

#[derive(Clone)]
pub struct Job {
    ready: Arc<OnceLock<(Action, u64)>>,
    started: i64,
}

struct Request {
    game: Game,
    level: u8,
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
                    let Ok(Request { game, level, job }) = msg else {
                        return;
                    };
                    let decision = catch_unwind(AssertUnwindSafe(|| game.bot(level)))
                        .unwrap_or((Action::Pass, 1000));
                    let _ = job.ready.set(decision);
                }
            });
        }
        sender
    })
}

pub fn poll(slot: &mut Option<Job>, game: &Game, level: u8, now: i64) -> Option<Action> {
    if let Some(job) = slot {
        let (action, think_ms) = job.ready.get()?;
        if now >= job.started + *think_ms as i64 {
            return Some(action.clone());
        }
    } else {
        let job = Job {
            started: now,
            ready: Arc::new(OnceLock::new()),
        };
        if workers()
            .try_send(Request {
                job: job.clone(),
                game: game.bot_position(),
                level,
            })
            .is_ok()
        {
            *slot = Some(job);
        }
    }
    None
}

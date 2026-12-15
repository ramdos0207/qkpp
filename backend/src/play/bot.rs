//! A bot is an in-process client. Its input is a strict subset of the
//! play.room JSON available to its own seat. The policy thread has no
//! reference to the room, database, session, or authoritative game.
use qk_engine::{Action, Game, Settings, View};
use serde::Deserialize;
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
    snapshot: Value,
    level: u8,
    job: Job,
}

#[derive(Deserialize)]
struct Observation {
    me: usize,
    config: Config,
    previous: Vec<usize>,
    view: View,
}

#[derive(Deserialize)]
struct Config {
    settings: Settings,
}

/// Drop chat, profile data, invitations and other unrelated metadata before
/// crossing the thread boundary. Move fields instead of cloning long games.
pub(super) fn snapshot(mut room: Value) -> Value {
    let mut data = json!({"config": {}});
    for field in ["id", "me", "previous", "view"] {
        data[field] = room[field].take();
    }
    data["config"]["settings"] = room["config"]["settings"].take();
    data
}

pub(super) fn think(snapshot: Value, level: u8) -> Result<(Action, u64), String> {
    let view: Observation = serde_json::from_value(snapshot).map_err(|e| e.to_string())?;
    if view.me != view.view.turn || view.view.finished {
        return Err("botの手番ではありません。".into());
    }
    let position = Game::from_public(view.config.settings, view.view, &view.previous)?;
    Ok(position.bot(level))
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
                        snapshot,
                        level,
                        job,
                    }) = msg
                    else {
                        return;
                    };
                    // Bind the proposal to the exact revision originally seen
                    // by this client, even if play continues during search.
                    let id = snapshot["id"].clone();
                    let index = snapshot["view"]["log"].as_array().map(Vec::len);
                    let (action, delay) = catch_unwind(AssertUnwindSafe(|| think(snapshot, level)))
                        .ok()
                        .and_then(Result::ok)
                        .unwrap_or((Action::Pass, 1000));
                    let request = json!({
                        "id":1, "op":"play.action","data":{"id":id,"index":index,"action":action}
                    });
                    let _ = job.ready.set((request, delay));
                }
            });
        }
        sender
    })
}

pub fn start(room: Value, level: u8, now: i64) -> Option<Job> {
    let job = Job {
        started: now,
        ready: Arc::new(OnceLock::new()),
    };
    workers()
        .try_send(Request {
            job: job.clone(),
            snapshot: snapshot(room),
            level,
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

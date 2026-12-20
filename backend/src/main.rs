//! QK++ game server. Only data projected for the requesting identity is exposed.
mod auth;
mod compiler;
mod events;
mod learning;
mod play;
mod shared;
mod social;
mod stats;
mod storage;
pub use shared::Shared;
mod transport;

pub use auth::User;
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use social::{friends, member, notify};
pub use stats::{encounter, finish};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{RwLock, Semaphore, watch};

type Reply = Result<Value, String>;

pub fn now() -> i64 {
    let time = chrono::Utc::now().timestamp_millis();
    #[cfg(all(feature = "test-clock", debug_assertions))]
    {
        static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
        let offset = OFFSET.get_or_init(|| {
            std::env::var("QK_TEST_OFFSET_MS")
                .ok()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or_default()
                .clamp(-86_400_000, 86_400_000)
        });
        time + offset
    }
    #[cfg(not(all(feature = "test-clock", debug_assertions)))]
    time
}
pub fn id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn day(time: i64) -> i64 {
    (time + 9 * 3_600_000).div_euclid(86_400_000)
}
fn field<'a>(data: &'a Value, key: &str) -> &'a str {
    data[key].as_str().unwrap_or_default().trim()
}
fn text(data: &Value, key: &str, limit: usize) -> Result<String, String> {
    let value = field(data, key);
    if value.is_empty() || value.chars().count() > limit || value.chars().any(char::is_control) {
        return Err(format!(
            "入力が不正です。1〜{limit}文字で入力してください。"
        ));
    }
    Ok(value.into())
}
fn registered(db: &Db, uid: &str) -> Result<(), String> {
    if !db.users.get(uid).is_some_and(User::registered) {
        Err("登録者限定の機能です。アカウントを作成するかログインしてください。".into())
    } else {
        Ok(())
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Db {
    #[serde(skip)]
    builds: compiler::Builds,
    #[serde(skip)]
    pending: Option<storage::Pending>,
    pub users: Shared<HashMap<String, User>>,
    sessions: Shared<HashMap<String, auth::Session>>,
    pub play: play::Play,
    pub learning: Shared<learning::Learning>,
    social: Shared<social::Social>,
    stats: Shared<stats::Stats>,
    #[serde(skip)]
    site_book: Arc<tokio::sync::OnceCell<stats::BookIndex>>,
    #[serde(skip)]
    site_numbers: Arc<tokio::sync::OnceCell<Value>>,
    events: Shared<events::Events>,
    #[serde(skip)]
    pub online: Shared<HashSet<String>>,
    #[serde(skip)]
    peers: Shared<HashMap<String, watch::Sender<u64>>>,
}

impl Db {
    fn refresh_user(&self, uid: &str) {
        if let Some(peer) = self.peers.get(uid) {
            peer.send_modify(|n| *n = n.wrapping_add(1));
        }
    }

    fn revoke(&mut self, uid: &str) {
        self.sessions.retain(|_, s| s.uid != uid);
        if let Some(batch) = &mut self.pending {
            batch.revoke = Some(uid.into());
        }
    }
    fn read(&self, uid: &str, op: &str, data: &Value) -> Reply {
        match op {
            "me" => Ok(auth::me(self, uid)),
            x if x.starts_with("play.") => play::read(self, uid, op, data),
            x if x.starts_with("math.") || x.starts_with("learn.") => {
                learning::read(self, uid, op, data)
            }
            x if x.starts_with("events.") => events::read(self, uid, op, data),
            x if x.starts_with("stats.") => stats::read(self, uid, op, data),
            _ => social::read(self, uid, op, data),
        }
    }
    fn write(&mut self, uid: &str, op: &str, data: &Value) -> Reply {
        match op {
            "guest.name" if self.users[uid].handle.is_empty() => {
                let name = auth::display_name(data)?;
                self.users.get_mut(uid).unwrap().name = name;
                Ok(auth::me(self, uid))
            }
            x if x.starts_with("play.") => play::write(self, uid, op, data),
            x if x.starts_with("math.") || x.starts_with("learn.") => {
                learning::write(self, uid, op, data)
            }
            x if x.starts_with("events.") => events::write(self, uid, op, data),
            _ => social::write(self, uid, op, data),
        }
    }
}
struct Server {
    store: storage::Store,
    db: RwLock<Db>,
    traq: Option<auth::traq::Provider>,
    changed: watch::Sender<u64>,
    activity: tokio::sync::broadcast::Sender<Arc<play::Activity>>,
    revocations: tokio::sync::broadcast::Sender<transport::Revocation>,
    compute: Arc<Semaphore>,
    seed: std::sync::Mutex<play::seed::Progress>,
    passwords: Arc<Semaphore>,
    limiter: transport::Limiter,
    compiler: Semaphore,
}
type App = Arc<Server>;
impl Server {
    fn new(store: storage::Store, db: Db, traq: Option<auth::traq::Provider>) -> App {
        let (changed, _) = watch::channel(0u64);
        Arc::new(Self {
            store,
            db: RwLock::new(db),
            traq,
            changed,
            activity: tokio::sync::broadcast::channel(64).0,
            revocations: tokio::sync::broadcast::channel(64).0,
            compute: Arc::new(Semaphore::new(4)),
            seed: Default::default(),
            passwords: Arc::new(Semaphore::new(2)),
            limiter: Default::default(),
            compiler: Semaphore::new(1),
        })
    }
    fn refresh(&self) {
        self.changed.send_modify(|n| *n = n.wrapping_add(1))
    }
    async fn commit(
        &self,
        current: &mut Db,
        change: storage::Change<'_>,
        updated: Db,
        private: Option<&str>,
    ) -> Result<(), String> {
        let invalidated = if updated.sessions.same(&change.before.sessions) {
            vec![]
        } else {
            change
                .before
                .sessions
                .keys()
                .filter(|key| !updated.sessions.contains_key(*key))
                .cloned()
                .collect()
        };
        let revoked = updated.pending.as_ref().and_then(|p| p.revoke.clone());
        let activity = if change.play_only {
            updated.play.activity(&change.before.play)
        } else {
            None
        };
        self.store
            .save(current, change, updated)
            .await
            .map_err(|error| {
                eprintln!("Failed to save state: {error}");
                "記録を保存できませんでした。時間をおいて再度お試しください。".to_string()
            })?;
        if revoked.is_some() || !invalidated.is_empty() {
            let _ = self.revocations.send((revoked, invalidated));
        }
        if let Some(uid) = private {
            current.refresh_user(uid);
        } else if let Some(activity) = activity {
            let _ = self.activity.send(Arc::new(activity));
        } else {
            self.refresh();
        }
        Ok(())
    }
    async fn tick(&self) {
        let mut db = self.db.write().await;
        db.builds.expire();
        if let Some(next) = play::tick(&mut db) {
            let mut writer = self.store.writer().await;
            if let Ok(mut change) = writer.begin(&db).await {
                change.play_only = true;
                let _ = self.commit(&mut db, change, next, None).await;
            }
        }
    }
}
async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {},
                _ = tokio::signal::ctrl_c() => {},
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (store, db) = storage::Store::open().await?;
    let server = Server::new(store, db, auth::traq::Provider::configured());
    let ticker = server.clone();
    tokio::spawn(async move {
        let mut clock = tokio::time::interval(std::time::Duration::from_millis(500));
        clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            clock.tick().await;
            ticker.tick().await;
        }
    });
    let addr = std::env::var("QK_BIND").unwrap_or_else(|_| "127.0.0.1:34157".into());
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("QK++ listening on {}", listener.local_addr()?);
    // If our advisory lock was lost, stop serving stale data. Compose will
    // restart the process and load the last committed transaction.
    let watchdog = server.clone();
    let serving = axum::serve(
        listener,
        transport::router(server).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown());
    tokio::select! {
        result = serving => { result?; Ok(()) },
        _ = async {
            while !watchdog.store.disconnected() {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        } => Err("Lost database session".into())
    }
}

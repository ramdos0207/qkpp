//! PostgreSQL is authoritative. Only live rooms and transient connection state
//! survive a request. Each operation gets a private working set; only changes
//! to rows actually loaded (or created) by that operation can be persisted.
mod accounts;
mod migrate;

use crate::{Db, Reply, Server, events, learning, play, social, stats};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{
    env,
    error::Error,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    fs,
    io::AsyncWriteExt,
    sync::{Mutex, MutexGuard},
};
use tokio_postgres::{Client, IsolationLevel, NoTls, Transaction};

pub(crate) use accounts::{handles, users};
// tokio-postgres requires Debug on its SQL parameters. Never format a
// private document (hands, source code, etc.) as part of a diagnostic.
#[derive(serde::Serialize)]
#[serde(transparent)]
pub(crate) struct Document<T>(T);
impl<T> std::fmt::Debug for Document<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<private>")
    }
}
pub(crate) fn document<T>(value: T) -> tokio_postgres::types::Json<Document<T>> {
    tokio_postgres::types::Json(Document(value))
}

pub(crate) type Failure = Box<dyn Error + Send + Sync>;
pub(crate) type Result<T = ()> = std::result::Result<T, Failure>;

#[derive(Clone, Default)]
pub(crate) struct Pending {
    pub finished: Vec<String>,
    pub notices: Vec<social::postgres::Delivery>,
    pub revoke: Option<String>,
    pub transfer: Option<String>,
}

pub enum Store {
    Postgres(Box<Postgres>),
    File(PathBuf),
    #[cfg(test)]
    Memory,
}

pub struct Postgres {
    writer: Mutex<Client>,
    readers: [Mutex<Client>; 4],
    closed: Arc<AtomicBool>,
}

async fn connect(url: &str, closed: Arc<AtomicBool>) -> Result<Client> {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await?;
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            eprintln!("Database disconnected: {e}");
        }
        closed.store(true, Ordering::Release);
    });
    Ok(client)
}

impl Postgres {
    async fn open(url: &str) -> Result<(Self, Db)> {
        let closed = Arc::new(AtomicBool::new(false));
        let mut writer = connect(url, closed.clone()).await?;
        if !writer
            .query_one("SELECT pg_try_advisory_lock(81139017)", &[])
            .await?
            .get::<_, bool>(0)
        {
            return Err("Another QK++ instance is already running on this database".into());
        }
        let tx = writer.transaction().await?;
        migrate::initialize(&tx).await?;
        let mut live = Db::default();
        play::postgres::live(&tx, &mut live).await?;
        live.pending = Some(Pending::default());
        tx.commit().await?;
        let (a, b, c, d) = tokio::try_join!(
            connect(url, closed.clone()),
            connect(url, closed.clone()),
            connect(url, closed.clone()),
            connect(url, closed.clone())
        )?;
        let readers = [a, b, c, d].map(Mutex::new);
        Ok((
            Self {
                writer: Mutex::new(writer),
                readers,
                closed,
            },
            live,
        ))
    }

    async fn reader(&self) -> MutexGuard<'_, Client> {
        let [a, b, c, d] = &self.readers;
        tokio::select! {
            client = a.lock() => client,
            client = b.lock() => client,
            client = c.lock() => client,
            client = d.lock() => client,
        }
    }
}

pub(crate) fn unavailable(error: Failure) -> String {
    eprintln!("Failed to read state: {error}");
    "記録を読み込めませんでした。時間をおいて再度お試しください。".into()
}

impl Server {
    pub(crate) async fn has_traq_account(&self, subject: &str) -> Result<bool> {
        if let Store::Postgres(pg) = &self.store {
            return Ok(pg
                .reader()
                .await
                .query_opt("SELECT 1 FROM qk_users WHERE traq_id=$1", &[&subject])
                .await?
                .is_some());
        }
        let db = self.db.read().await;
        Ok(db
            .users
            .values()
            .any(|u| u.traq_id.as_deref() == Some(subject)))
    }

    pub(crate) async fn icon(&self, uid: &str, version: &str) -> Result<Option<Vec<u8>>> {
        if let Store::Postgres(pg) = &self.store {
            let row = pg
                .reader()
                .await
                .query_opt(
                    "SELECT icon_png FROM qk_users WHERE id=$1 AND icon_id=$2
                    AND handle<>'' AND NOT deleted AND NOT suspended",
                    &[&uid, &version],
                )
                .await?;
            return Ok(row.and_then(|r| r.get(0)));
        }
        let db = self.db.read().await;
        let image = db
            .users
            .get(uid)
            .filter(|u| u.registered() && !u.suspended && u.icon_id.as_deref() == Some(version))
            .and_then(|u| u.icon_png.as_deref());
        Ok(image.map(|s| STANDARD.decode(s)).transpose()?)
    }

    pub(crate) async fn identify(&self, token: &str) -> Option<String> {
        self.session(token).await.map(|s| s.uid)
    }

    pub(crate) async fn session(&self, token: &str) -> Option<crate::auth::Session> {
        match &self.store {
            Store::Postgres(pg) => accounts::identify(&*pg.reader().await, token)
                .await
                .unwrap_or_else(|err| {
                    unavailable(err);
                    None
                }),
            _ => {
                let db = self.db.read().await;
                crate::auth::identify(&db, token)?;
                db.sessions.get(token).cloned()
            }
        }
    }

    // Establish the repeatable-read snapshot while holding the read lock so
    // the active rooms agree with the SQL rows. Release it before projections.
    pub(crate) async fn snapshot(
        &self,
        token: &str,
        uid: Option<&str>,
        op: &str,
        data: &Value,
    ) -> std::result::Result<(Db, Option<Reply>), String> {
        let Store::Postgres(pg) = &self.store else {
            return Ok((self.db.read().await.clone(), None));
        };
        let mut client = pg.reader().await;
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|e| unavailable(e.into()))?;
        let live = self.db.read().await;
        let mut db = live.clone();
        if !op.starts_with("play.") {
            // A long aggregate should not pin all in-progress games.
            db.play = Default::default();
        }
        accounts::session(&tx, &mut db, token)
            .await
            .map_err(unavailable)?;
        drop(live);
        let projected = if let Some(uid) = uid {
            if crate::auth::identify(&db, token).as_deref() != Some(uid) {
                return Err("再度ログインしてください。".into());
            }
            load(&tx, &mut db, uid, op, data)
                .await
                .map_err(unavailable)?
        } else {
            accounts::prepare(&tx, &mut db, token, data, None)
                .await
                .map_err(unavailable)?;
            None
        };
        tx.commit().await.map_err(|e| unavailable(e.into()))?;
        Ok((db, projected))
    }
}

async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result<Option<Reply>> {
    match op {
        "trial.run" | "rules.get" | "rules.save" | "rules.list" | "rules.delete" => {
            social::postgres::rules(tx, db, uid, op, data).await?
        }
        "me" | "guest.name" => social::postgres::summary(tx, db, uid).await?,
        "feedback.list" if db.users[uid].admin() => {
            return Ok(Some(Ok(social::postgres::feedback(tx, data).await?)));
        }
        "admin.seed" | "admin.seedStatus" if db.users[uid].admin() => {
            play::postgres::seed(tx, db, op == "admin.seed").await?
        }
        "users.profile" | "users.search" | "users.follow" | "notices.read" | "notices.list" => {
            social::postgres::load(tx, db, uid, op, data).await?
        }
        _ if op.starts_with("clubs.") => social::postgres::clubs(tx, db, uid, op, data).await?,
        _ if op.starts_with("events.") => events::postgres::load(tx, db, uid, op, data).await?,
        _ if op.starts_with("play.") => play::postgres::load(tx, db, uid, op, data).await?,
        _ if op.starts_with("learn.") => learning::postgres::load(tx, db, uid, op, data).await?,
        _ if op.starts_with("stats.") => return stats::postgres::load(tx, db, uid, op, data).await,
        _ => {}
    }
    Ok(None)
}

impl Store {
    pub async fn open() -> Result<(Self, Db)> {
        if let Ok(url) = env::var("DATABASE_URL") {
            let (pg, db) = Postgres::open(&url).await?;
            return Ok((Self::Postgres(Box::new(pg)), db));
        }
        let path = PathBuf::from(env::var_os("QK_DATA").unwrap_or_else(|| "data/qk.json".into()));
        let db = match fs::read(&path).await {
            Ok(bytes) => decode_snapshot(serde_json::from_slice(&bytes)?)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Db::default(),
            Err(e) => return Err(e.into()),
        };
        Ok((Self::File(path), db))
    }

    pub fn disconnected(&self) -> bool {
        matches!(self, Self::Postgres(pg) if pg.closed.load(Ordering::Acquire))
    }

    pub async fn writer(&self) -> Writer<'_> {
        Writer(match self {
            Self::Postgres(pg) => Some(pg.writer.lock().await),
            _ => None,
        })
    }

    pub async fn save(&self, current: &mut Db, mut change: Change<'_>, mut db: Db) -> Result {
        match self {
            Self::Postgres(_) => {
                change.finish_games(&mut db).await?;
                let tx = change.tx.take().ok_or("Missing writer transaction")?;
                persist(&tx, &change.before, &db).await?;
                tx.commit().await?;
                play::postgres::publish(current, db.play);
                return Ok(());
            }
            Self::File(path) => {
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir).await?;
                }
                let temp = path.with_extension("tmp");
                let mut options = fs::OpenOptions::new();
                options.create(true).truncate(true).write(true);
                #[cfg(unix)]
                options.mode(0o600);
                let mut file = options.open(&temp).await?;
                file.write_all(&serde_json::to_vec(&db)?).await?;
                file.sync_all().await?;
                fs::rename(temp, path).await?;
            }
            #[cfg(test)]
            Self::Memory => {}
        }
        *current = db;
        Ok(())
    }
}

// Hold the same transaction from session validation through the final write.
// Dropping a rejected operation rolls it back without publishing staged data.
pub(crate) struct Writer<'a>(Option<MutexGuard<'a, Client>>);
pub(crate) struct Change<'a> {
    pub before: Db,
    tx: Option<Transaction<'a>>,
}
impl Writer<'_> {
    pub async fn begin(&mut self, live: &Db) -> std::result::Result<Change<'_>, String> {
        let tx = match &mut self.0 {
            Some(client) => Some(
                client
                    .transaction()
                    .await
                    .map_err(|e| unavailable(e.into()))?,
            ),
            None => None,
        };
        Ok(Change {
            before: live.clone(),
            tx,
        })
    }
}

impl Change<'_> {
    pub async fn finish_games(&mut self, db: &mut Db) -> Result {
        if let Some(tx) = &self.tx {
            play::postgres::conclude(tx, &mut self.before, db).await?;
        }
        Ok(())
    }

    pub async fn load(
        &mut self,
        token: &str,
        uid: &str,
        op: Option<&str>,
        data: &Value,
    ) -> std::result::Result<(), String> {
        if let Some(tx) = &self.tx {
            accounts::session(tx, &mut self.before, token)
                .await
                .map_err(unavailable)?;
        }
        if op.is_some() && crate::auth::identify(&self.before, token).as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        if let Some(tx) = &self.tx {
            if let Some(op) = op {
                load(tx, &mut self.before, uid, op, data)
                    .await
                    .map_err(unavailable)?;
            } else {
                accounts::prepare(tx, &mut self.before, token, data, Some(uid))
                    .await
                    .map_err(unavailable)?;
            }
        }
        Ok(())
    }
}

async fn persist(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    accounts::save(tx, before, db).await?;
    play::postgres::save(tx, before, db).await?;
    stats::postgres::save(tx, before, db).await?;
    social::postgres::save(tx, before, db).await?;
    events::postgres::save(tx, before, db).await?;
    learning::postgres::save(tx, before, db).await
}

// Earlier builds serialized empty extension slots even on stock tables.
// Strip only inert storage fields. Never accept old executables over the
// wire or silently turn a modified game into a rated official one.
fn decode_snapshot(mut root: serde_json::Value) -> Result<Db> {
    fn visit(v: &mut serde_json::Value) {
        use serde_json::Value;
        match v {
            Value::Array(rows) => rows.iter_mut().for_each(visit),
            Value::Object(row) => {
                if let Some(s) = row.get_mut("settings").and_then(Value::as_object_mut)
                    && s.contains_key("preset")
                    && s.contains_key("handSize")
                    && s.get("modules")
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
                    && s.get("firstWin") == Some(&Value::Bool(false))
                    && !s.contains_key("systemRules")
                    && ["params", "lists"].iter().all(|&k| {
                        s.get(k)
                            .and_then(Value::as_object)
                            .is_some_and(|o| o.is_empty())
                    })
                    && s.get("lockPass").and_then(Value::as_bool)
                        == Some(s.get("preset").and_then(Value::as_str) == Some("classic"))
                {
                    for k in ["firstWin", "modules", "params", "lists", "lockPass"] {
                        s.remove(k);
                    }
                }
                row.values_mut().for_each(visit)
            }
            _ => (),
        }
    }
    visit(&mut root);
    let mut db = serde_json::from_value(root)?;
    stats::restore_field_plays(&mut db);
    Ok(db)
}

#[cfg(test)]
mod tests;

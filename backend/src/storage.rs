//! PostgreSQL is authoritative. Live rooms, transient connection state and
//! anonymous site aggregates survive a request. Each operation gets a
//! private working set and can only persist rows it loaded or created.
mod accounts;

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
        initialize(&tx, SQL_MIGRATIONS).await?;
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
        let (store, mut db) = if let Ok(url) = env::var("DATABASE_URL") {
            let (pg, db) = Postgres::open(&url).await?;
            (Self::Postgres(Box::new(pg)), db)
        } else {
            let path =
                PathBuf::from(env::var_os("QK_DATA").unwrap_or_else(|| "data/qk.json".into()));
            let db = match fs::read(&path).await {
                Ok(bytes) => read_snapshot(&bytes, FILE_MIGRATIONS)?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Db::default(),
                Err(e) => return Err(e.into()),
            };
            (Self::File(path), db)
        };
        store.upgrade_rooms(&mut db).await?;
        Ok((store, db))
    }

    async fn upgrade_rooms(&self, db: &mut Db) -> Result {
        let mut staged = db.clone();
        if staged.play.upgrade_rooms(crate::now()) {
            let mut writer = self.writer().await;
            let change = writer.begin(db).await?;
            self.save(db, change, staged).await?;
        }
        Ok(())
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
                stats::postgres::invalidate(current, &change.before, &db);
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
                file.write_all(&serde_json::to_vec(&Snapshot {
                    format: SNAPSHOT_FORMAT,
                    version: 1 + FILE_MIGRATIONS.len() as i32,
                    data: &db,
                })?)
                .await?;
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
    pub play_only: bool,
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
            play_only: false,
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

// Append only. Entry 0 upgrades v1 to v2, entry 1 upgrades v2 to v3, etc.
// SQL steps also migrate JSON columns. File steps run before typed decoding.
const SQL_MIGRATIONS: &[&str] = &[include_str!("storage/auth_v2.sql")];
type FileMigration = fn(&mut Value) -> Result;
const FILE_MIGRATIONS: &[FileMigration] = &[|db| {
    let mut retired = std::collections::HashSet::new();
    for (uid, user) in db["users"].as_object_mut().ok_or("Missing users")? {
        if user
            .as_object_mut()
            .ok_or("Invalid user")?
            .remove("traq_id")
            .is_some_and(|v| !v.is_null())
        {
            retired.insert(uid.clone());
        }
    }
    db["sessions"]
        .as_object_mut()
        .ok_or("Missing sessions")?
        .retain(|_, s| !s["uid"].as_str().is_some_and(|uid| retired.contains(uid)));
    Ok(())
}];

fn pending<T>(version: i32, steps: &[T]) -> Result<&[T]> {
    if version < 1 || version as usize > steps.len() + 1 {
        return Err(format!("Unsupported QK++ storage version {version}").into());
    }
    Ok(&steps[version as usize - 1..])
}

const SNAPSHOT_FORMAT: &str = "QK++/snapshot";

#[derive(serde::Serialize, serde::Deserialize)]
struct Snapshot<'a, T> {
    format: &'a str,
    version: i32,
    data: T,
}

fn read_snapshot(bytes: &[u8], steps: &[FileMigration]) -> Result<Db> {
    let snapshot: Snapshot<&serde_json::value::RawValue> =
        serde_json::from_slice(bytes).map_err(|err| format!("Invalid QK++ data file ({err})"))?;
    if snapshot.format != SNAPSHOT_FORMAT {
        return Err("Unsupported QK++ file format".into());
    }
    let steps = pending(snapshot.version, steps)?;
    if steps.is_empty() {
        return Ok(serde_json::from_str(snapshot.data.get())?);
    }
    let mut data = serde_json::from_str(snapshot.data.get())?;
    for step in steps {
        step(&mut data)?;
    }
    // The original file stays intact until the next successful atomic save.
    Ok(serde_json::from_value(data)?)
}

// The writer holds the database lock and one transaction through live-room loading.
async fn initialize(tx: &Transaction<'_>, steps: &[&str]) -> Result {
    let tables = tx
        .query_one(
            "SELECT to_regclass('qk_schema') IS NOT NULL,
                EXISTS (SELECT FROM pg_tables WHERE schemaname=current_schema()
                        AND left(tablename,3)='qk_')",
            &[],
        )
        .await?;
    if !tables.get::<_, bool>(0) {
        if tables.get::<_, bool>(1) {
            return Err("Unversioned QK++ schema".into());
        }
        tx.batch_execute(include_str!("storage/schema.sql")).await?;
    }
    // Pre-release builds used overlapping version numbers without a format ID.
    let schema = tx
        .query_one("SELECT * FROM qk_schema FOR UPDATE", &[])
        .await?;
    if schema.try_get::<_, &str>("format").ok() != Some("QK++/postgres") {
        return Err("Unsupported QK++ database format".into());
    }
    let mut version: i32 = schema.try_get("version")?;
    for sql in pending(version, steps)? {
        tx.batch_execute(sql).await?;
        version += 1;
        tx.query_one(
            "UPDATE qk_schema SET version=$1 RETURNING version",
            &[&version],
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;

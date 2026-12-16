//! Single-writer persistence. The server is authoritative and acknowledges a
//! mutation only after its changes are durable. The local store is for development.
mod changes;
use crate::Db;
pub(crate) use changes::Changes;
use std::{env, error::Error, path::PathBuf};
use tokio::{fs, io::AsyncWriteExt};
use tokio_postgres::{Client, GenericClient, NoTls};

type Failure = Box<dyn Error + Send + Sync>;

pub enum Store {
    Postgres(Client),
    File(PathBuf),
    #[cfg(test)]
    Memory,
}

// The database performs every mutation (including deletion of rooms and
// revoked sessions) in one statement. bytea keeps all valid UTF-8 JSON,
// including escaped NUL and arbitrary-precision numeric strings, lossless.
async fn apply(client: &impl GenericClient, diff: Changes) -> Result<(), Failure> {
    if diff.sections.is_empty() {
        return Ok(());
    }
    client
        .execute(
            "MERGE INTO qk_items AS dest
        USING unnest($1::text[], $2::text[], $3::bytea[]) AS src(section,id,payload)
        ON dest.section = src.section AND dest.id = src.id
        WHEN MATCHED AND src.payload IS NULL THEN DELETE
        WHEN MATCHED THEN UPDATE SET payload=src.payload, updated_at=now()
        WHEN NOT MATCHED AND src.payload IS NOT NULL
          THEN INSERT(section,id,payload) VALUES(src.section,src.id,src.payload)",
            &[&diff.sections, &diff.keys, &diff.bytes],
        )
        .await?;
    Ok(())
}

async fn initialize(client: &mut Client) -> Result<Db, Failure> {
    if !client
        .query_one("SELECT pg_try_advisory_lock(81139017)", &[])
        .await?
        .get::<_, bool>(0)
    {
        return Err("Another QK++ instance is already running on this database".into());
    }
    let tx = client.transaction().await?;
    tx.batch_execute(
        "CREATE TABLE IF NOT EXISTS qk_items (
        section text NOT NULL, id text NOT NULL, payload bytea NOT NULL,
        updated_at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY (section,id)
    )",
    )
    .await?;
    // Transactional conversion from the first single-snapshot format.
    let legacy = tx
        .query_one("SELECT to_regclass('qk_state') IS NOT NULL", &[])
        .await?
        .get::<_, bool>(0);
    if legacy
        && let Some(row) = tx
            .query_opt("SELECT payload FROM qk_state WHERE id=1", &[])
            .await?
    {
        if tx
            .query_opt("SELECT 1 FROM qk_items LIMIT 1", &[])
            .await?
            .is_some()
        {
            return Err("Conflicting storage versions, refusing to overwrite existing data".into());
        }
        let old = decode_snapshot(row.get(0))?;
        apply(&tx, Changes::between(&Db::default(), &old)?).await?;
        tx.execute("DELETE FROM qk_state WHERE id=1", &[]).await?;
    }
    let rows = tx
        .query("SELECT section,id,payload FROM qk_items", &[])
        .await?;
    let db = changes::restore(
        rows.into_iter()
            .map(|row| (row.get(0), row.get(1), row.get(2))),
    )?;
    tx.commit().await?;
    Ok(db)
}
impl Store {
    pub async fn open() -> Result<(Self, Db), Failure> {
        if let Ok(url) = env::var("DATABASE_URL") {
            let (mut client, connection) = tokio_postgres::connect(&url, NoTls).await?;
            tokio::spawn(async move {
                if let Err(e) = connection.await {
                    eprintln!("Database disconnected: {e}")
                }
            });
            let db = initialize(&mut client).await?;
            return Ok((Store::Postgres(client), db));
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
        matches!(self, Self::Postgres(client) if client.is_closed())
    }
    pub async fn save(&self, current: &Db, db: &Db) -> Result<(), Failure> {
        match self {
            Self::Postgres(client) => apply(client, Changes::between(current, db)?).await?,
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
                file.write_all(&serde_json::to_vec(db)?).await?;
                file.sync_all().await?;
                fs::rename(temp, path).await?;
            }
            #[cfg(test)]
            Self::Memory => {}
        }
        Ok(())
    }
}

// Earlier builds serialized empty extension slots even on stock tables.
// Strip only inert storage fields. Never accept old executables over the
// wire or silently turn a modified game into a rated official one.
fn decode_snapshot(mut root: serde_json::Value) -> Result<Db, Failure> {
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
    Ok(serde_json::from_value(root)?)
}

//! Single-writer persistence. The server is authoritative and acknowledges a
//! mutation only after its snapshot is durable. The local store is for development.
use crate::Db;
use std::{env, error::Error, path::PathBuf};
use tokio::{fs, io::AsyncWriteExt};
use tokio_postgres::{Client, NoTls};

type Failure = Box<dyn Error + Send + Sync>;

pub enum Store {
    Postgres(Client),
    File(PathBuf),
    #[cfg(test)]
    Memory,
}

impl Store {
    pub async fn open() -> Result<(Self, Db), Failure> {
        if let Ok(url) = env::var("DATABASE_URL") {
            let (client, connection) = tokio_postgres::connect(&url, NoTls).await?;
            tokio::spawn(async move {
                if let Err(e) = connection.await {
                    eprintln!("Database disconnected: {e}")
                }
            });
            client
                .batch_execute(
                    "CREATE TABLE IF NOT EXISTS qk_state (
                    id integer PRIMARY KEY CHECK (id=1),
                    payload jsonb NOT NULL,
                    updated_at timestamptz NOT NULL DEFAULT now()
                )",
                )
                .await?;
            if !client
                .query_one("SELECT pg_try_advisory_lock(81139017)", &[])
                .await?
                .get::<_, bool>(0)
            {
                return Err("Another QK++ instance is already running on this database".into());
            }
            let row = client
                .query_opt("SELECT payload FROM qk_state WHERE id=1", &[])
                .await?;
            let db = match row {
                Some(row) => serde_json::from_value(row.get(0))?,
                None => Db::default(),
            };
            return Ok((Store::Postgres(client), db));
        }
        let path = PathBuf::from(env::var_os("QK_DATA").unwrap_or_else(|| "data/qk.json".into()));
        let db = match fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Db::default(),
            Err(e) => return Err(e.into()),
        };
        Ok((Self::File(path), db))
    }

    pub async fn save(&self, db: &Db) -> Result<(), Failure> {
        match self {
            Self::Postgres(client) => {
                let payload = serde_json::to_value(db)?;
                client
                    .execute(
                        "INSERT INTO qk_state(id,payload) VALUES (1,$1)
                 ON CONFLICT (id) DO UPDATE SET payload=EXCLUDED.payload,updated_at=now()",
                        &[&payload],
                    )
                    .await?;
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

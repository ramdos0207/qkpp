//! The compiler socket is private to the server. Network clients can select
//! server-owned artifacts by ID, but never supply a module or a parsed preset.
use crate::{Db, Shared, field, id, social};
use qk_engine::events::{Bundle, bot::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const UNAVAILABLE: &str = "ビルドサービスに接続できません。時間をおいてお試しください。";
const EXPIRED: &str = "ビルドが見つかりません。もう一度ビルドしてください。";
const TTL: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Serialize, Deserialize)]
pub struct Build {
    pub project: Value,
    // PostgreSQL loads publication metadata separately from compiled artifacts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<Artifact>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub hash: String,
    #[serde(flatten)]
    pub output: Output,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Output {
    Rules(Bundle),
    Bot(String),
}

impl Build {
    pub fn hash(&self) -> Option<&str> {
        self.artifact.as_ref().map(|a| a.hash.as_str())
    }
    pub fn rules(&self) -> Result<&Bundle, String> {
        match self.artifact.as_ref().map(|a| &a.output) {
            Some(Output::Rules(bundle)) => Ok(bundle),
            _ => Err("ルールのビルドを指定してください。".into()),
        }
    }
    pub fn bot(&self) -> Result<&str, String> {
        match self.artifact.as_ref().map(|a| &a.output) {
            Some(Output::Bot(wasm)) => Ok(wasm),
            _ => Err("botのビルドを指定してください。".into()),
        }
    }
}

#[derive(Clone)]
struct Entry {
    owner: String,
    key: String,
    expires: Instant,
    build: Shared<Build>,
}

#[derive(Clone, Default)]
pub struct Builds(Shared<VecDeque<Entry>>);

impl Builds {
    pub fn expire(&mut self) {
        while self.0.front().is_some_and(|e| e.expires <= Instant::now()) {
            self.0.pop_front();
        }
    }
    pub fn insert(&mut self, uid: &str, build: Build) -> String {
        self.expire();
        let hash = build.hash();
        let key = if let Some(index) = self
            .0
            .iter()
            .position(|e| e.owner == uid && e.build.hash() == hash)
        {
            self.0.remove(index).unwrap().key
        } else {
            if self.0.iter().filter(|e| e.owner == uid).count() >= 12 {
                let index = self.0.iter().position(|e| e.owner == uid).unwrap();
                self.0.remove(index);
            }
            id()
        };
        if self.0.len() >= 96 {
            self.0.pop_front();
        }
        self.0.push_back(Entry {
            owner: uid.into(),
            key: key.clone(),
            expires: Instant::now() + TTL,
            build: build.into(),
        });
        key
    }
}

impl Db {
    pub fn build(&self, uid: &str, data: &Value) -> Result<&Build, String> {
        let key = field(data, "buildId");
        if key.len() != 32 {
            return Err(EXPIRED.into());
        }
        self.builds
            .0
            .iter()
            .find(|e| e.owner == uid && e.key == key && e.expires > Instant::now())
            .map(|e| &*e.build)
            .or_else(|| social::rules::published(self, key))
            .ok_or_else(|| EXPIRED.into())
    }

    // Only the trusted engine command, built here after authentication, has bytecode.
    pub fn prepare_trial(&self, uid: &str, cmd: &mut Value) -> Result<(), String> {
        if ["bundle", "wasm", "botWasm", "eventBundle"]
            .iter()
            .any(|k| cmd.get(k).is_some())
        {
            return Err("ビルドIDを指定してください。".into());
        }
        match field(cmd, "op") {
            "events.start" | "events.validate" => {
                cmd["bundle"] = json!(self.build(uid, cmd)?.rules()?);
                if let Some(key) = cmd.get("botBuildId") {
                    cmd["wasm"] = json!(self.build(uid, &json!({"buildId":key}))?.bot()?);
                }
            }
            "events.reference" => cmd["wasm"] = json!(self.build(uid, cmd)?.bot()?),
            _ => {}
        }
        Ok(())
    }
}

fn check_project(p: &Value) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(p).map_err(|_| UNAVAILABLE)?;
    if p.get("bot").is_some() {
        if p.as_object().is_none_or(|o| o.len() != 1)
            || field(p, "bot").is_empty()
            || bytes.len() > 96 * 1024
        {
            return Err("botのソースを96KiB以内で指定してください。".into());
        }
    } else {
        let sources = p["sources"]
            .as_object()
            .ok_or("ルールのファイルを確認してください。")?;
        if bytes.len() > 160 * 1024
            || p.as_object().is_none_or(|o| o.len() != 2)
            || field(p, "toml").is_empty()
            || !(1..=32).contains(&sources.len())
            || sources.iter().any(|(key, value)| {
                key.is_empty()
                    || key.len() > 64
                    || key == "__proto__"
                    || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || !value.is_string()
            })
        {
            return Err("TOMLと配置ごとのソースを160KiB以内で指定してください。".into());
        }
    }
    Ok(bytes)
}

#[cfg(unix)]
async fn request(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let path =
        std::env::var_os("QK_COMPILER_SOCKET").unwrap_or_else(|| "data/compiler.sock".into());
    let mut stream = tokio::net::UnixStream::connect(path).await?;
    stream.write_all(bytes).await?;
    stream.shutdown().await?;
    let mut response = Vec::new();
    stream
        .take(320 * 1024 + 1)
        .read_to_end(&mut response)
        .await?;
    Ok(response)
}

#[cfg(not(unix))]
async fn request(_: &[u8]) -> std::io::Result<Vec<u8>> {
    Err(std::io::ErrorKind::Unsupported.into())
}

pub async fn compile(mut data: Value) -> Result<Build, String> {
    if data
        .as_object()
        .is_none_or(|o| o.len() != 1 || !o.contains_key("project"))
    {
        return Err("ビルドするソースを指定してください。".into());
    }
    let project = data["project"].take();
    let bytes = check_project(&project)?;
    let response = tokio::time::timeout(Duration::from_secs(13), request(&bytes))
        .await
        .map_err(|_| "ビルド時間を超えました。")?
        .map_err(|_| UNAVAILABLE)?;
    if response.len() > 320 * 1024 {
        return Err("ビルド結果が大きすぎます。".into());
    }
    tokio::task::spawn_blocking(move || {
        let reply: Value = serde_json::from_slice(&response).map_err(|_| UNAVAILABLE)?;
        if let Some(error) = reply["error"].as_str() {
            return Err(error.chars().take(3000).collect());
        }
        let artifact: Artifact = serde_json::from_value(reply).map_err(|_| UNAVAILABLE)?;
        if artifact.hash.len() != 64 || !artifact.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(UNAVAILABLE.into());
        }
        match &artifact.output {
            Output::Bot(wasm) if project.get("bot").is_some() => {
                Policy::Custom(wasm.clone()).validate()?
            }
            Output::Rules(bundle) if project.get("toml").is_some() => bundle.validate()?,
            _ => return Err(UNAVAILABLE.into()),
        }
        Ok(Build {
            project,
            artifact: Some(artifact),
        })
    })
    .await
    .map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(n: usize) -> Build {
        Build {
            project: json!({"bot": format!("unpublished source {n}")}),
            artifact: Some(Artifact {
                hash: format!("{n:064x}"),
                output: Output::Bot(format!("bytecode {n}")),
            }),
        }
    }

    #[test]
    fn private_builds_are_bounded_by_author_and_time_and_never_serialized() {
        let mut db = Db::default();
        let alice = json!({"buildId":db.builds.insert("alice", bot(1))});
        let bob = json!({"buildId":db.builds.insert("bob", bot(1))});
        assert_ne!(alice, bob);
        assert!(db.build("bob", &alice).is_err());
        assert_eq!(db.builds.insert("alice", bot(1)), alice["buildId"]);
        assert!(
            !serde_json::to_string(&db)
                .unwrap()
                .contains("unpublished source")
        );
        for i in 2..=13 {
            db.builds.insert("alice", bot(i));
        }
        assert!(db.build("alice", &alice).is_err());
        assert!(db.build("bob", &bob).is_ok());
        db.builds.0.front_mut().unwrap().expires = Instant::now();
        assert!(db.build("bob", &bob).is_err());
        db.builds.expire();
        assert_eq!(db.builds.0.len(), 12);
    }

    #[test]
    fn publication_metadata_cannot_be_used_as_a_build() {
        let key = "a".repeat(32);
        let mut db = Db::default();
        db.users.insert(
            "alice".into(),
            crate::User {
                id: "alice".into(),
                name: "Alice".into(),
                handle: "alice".into(),
                ..Default::default()
            },
        );
        let mut saved = json!(db);
        saved["social"]["rules"] = json!([{
            "owner":"alice","name":"sample","id":key,"at":123,"version":1,"summary":"",
            "project":{"bot":""},"bot_target":"standard","bot_level":3
        }]);
        let db: Db = serde_json::from_value(saved).unwrap();
        let list = db.read("alice", "rules.list", &json!({})).unwrap();
        assert_eq!(list[0]["format"], "bot");
        assert!(list[0].get("buildId").is_none());
        assert!(db.build("alice", &json!({"buildId":key})).is_err());
    }

    #[test]
    fn invalid_inputs_are_rejected_before_the_compiler() {
        for project in [
            json!({"toml":"a","sources":{"../sdk":"x"}}),
            json!({"toml":"a","sources":{"__proto__":"x"}}),
            json!({"toml":"a","sources":{"x":"a".repeat(160*1024)}}),
            json!({"bot":"x","wasm":"AA=="}),
            json!({"bot":"x","options":["--transform"]}),
            json!({"bot":"x".repeat(96*1024)}),
        ] {
            assert!(check_project(&project).is_err());
        }
    }
}

//! Public rule names point at a particular revision. Retain immutable older
//! settings outside the lobby response so an old link keeps its meaning.
use super::*;
use crate::Shared;

const MAX_REVISIONS: usize = 10;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Rule {
    pub(super) owner: String,
    name: String,
    #[serde(flatten)]
    current: Version,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    earlier: Vec<Shared<Version>>,
}

fn initial_version() -> u32 {
    1
}

#[derive(Clone, Serialize, Deserialize)]
struct Version {
    id: String,
    project: Value,
    // Rules from the first storage format have no publication timestamp.
    #[serde(default)]
    at: i64,
    #[serde(default = "initial_version")]
    version: u32,
    #[serde(default)]
    summary: String,
}

impl Rule {
    fn view(&self, db: &Db, uid: &str, item: &Version) -> Value {
        let mut row = json!(item);
        row["name"] = json!(self.name);
        row["author"] = json!(db.users[&self.owner].name);
        row["own"] = json!(uid == self.owner);
        row["latest"] = json!(self.current.id);
        row["versions"] = json!(self.earlier.len() + 1);
        row
    }
    fn revisions(&self) -> impl Iterator<Item = &Version> {
        std::iter::once(&self.current).chain(self.earlier.iter().rev().map(|v| &**v))
    }
}

pub(super) fn list(db: &Db, uid: &str) -> Value {
    Value::Array(
        db.social
            .rules
            .iter()
            .rev()
            .map(|rule| {
                let mut row = rule.view(db, uid, &rule.current);
                row.as_object_mut().unwrap().remove("project");
                row["format"] = json!(if rule.current.project.get("bot").is_some() {
                    "bot"
                } else {
                    "toml"
                });
                row
            })
            .collect(),
    )
}

pub(super) fn get(db: &Db, uid: &str, key: &str) -> Reply {
    for rule in db.social.rules.iter().rev() {
        if let Some(item) = rule.revisions().find(|v| v.id == key) {
            let mut row = rule.view(db, uid, item);
            row["history"] = Value::Array(
                rule.revisions()
                    .map(|v| {
                        json!({
                            "id": v.id, "version": v.version, "at": v.at, "summary": v.summary,
                        })
                    })
                    .collect(),
            );
            return Ok(row);
        }
    }
    Err("この版は公開されていません。一覧から最新のルールを選んでください。".into())
}

pub(super) fn save(db: &mut Db, uid: &str, data: &Value) -> Reply {
    let name = text(data, "name", 40)?;

    let summary = field(data, "summary");
    if summary.chars().count() > 160 || summary.chars().any(char::is_control) {
        return Err("説明・変更点は改行せず160文字以内で入力してください。".into());
    }
    // The editable project is the whole publication. Clients compile the
    // exact revision locally, so a second, unrelated binary cannot be attached.
    let project = data["project"].clone();
    let p = &project;
    let bot = p.get("bot").is_some();
    if bot {
        if data.get("settings").is_some()
            || data.get("source").is_some()
            || p.as_object().is_none_or(|o| o.len() != 1)
            || field(p, "bot").is_empty()
            || p.to_string().len() > 96 * 1024
        {
            return Err("botのソースを96KiB以内で指定してください。".into());
        }
    } else {
        let sources = p["sources"]
            .as_object()
            .ok_or("ルールのファイルを確認してください。")?;
        if data.get("settings").is_some()
            || data.get("source").is_some()
            || p.to_string().len() > 160 * 1024
            || p.as_object().is_none_or(|o| o.len() != 2)
            || field(p, "toml").trim().is_empty()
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
    let rules = &db.social.rules;
    let prior = rules.iter().find(|r| {
        r.owner == uid && r.name == name && r.current.project.get("bot").is_some() == bot
    });
    let latest = prior.map_or("", |r| r.current.id.as_str());
    if let Some(id) = data.get("previous")
        && id.as_str() != Some(latest)
    {
        return Err("この名前の作品は別の画面で更新されました。一覧を読み直すか、別の名前で公開してください。".into());
    }
    if prior.is_none() && rules.iter().filter(|r| r.owner == uid).count() >= 30 {
        return Err("共有は30件までです。不要なルールを削除してください。".into());
    }
    let mut earlier = Vec::new();
    let mut version = 1;
    if let Some(rule) = prior {
        let old = &rule.current;
        if old.project == project && old.summary == summary {
            return Ok(json!({"id":old.id}));
        }
        version = old
            .version
            .checked_add(1)
            .ok_or("更新の上限に達しました。別の名前で保存してください。")?;
        earlier.clone_from(&rule.earlier);
        earlier.push(old.clone().into());
        if earlier.len() >= MAX_REVISIONS {
            earlier.remove(0);
        }
    }
    let id = id();
    let current = Version {
        id: id.clone(),
        at: now(),
        project,

        version,
        summary: summary.into(),
    };
    let rules = &mut db.social.rules;
    rules.retain(|r| {
        r.name != name || r.owner != uid || r.current.project.get("bot").is_some() != bot
    });
    rules.push(
        Rule {
            owner: uid.into(),
            name,
            current,
            earlier,
        }
        .into(),
    );
    Ok(json!({"id":id}))
}

pub(super) fn delete(db: &mut Db, uid: &str, data: &Value) -> Reply {
    let key = field(data, "id");
    let list = &mut db.social.rules;
    if let Some(index) = list
        .iter()
        .position(|r| r.owner == uid && r.current.id == key)
    {
        if data
            .get("latest")
            .is_some_and(|latest| latest.as_str() != Some(key))
        {
            return Err("版が変わりました。一覧で削除する作品を確認してください。".into());
        }
        list.remove(index);
    } else if let Some(rule) = list
        .iter_mut()
        .find(|r| r.owner == uid && r.earlier.iter().any(|v| v.id == key))
    {
        if field(data, "latest") != rule.current.id {
            return Err("最新版が変わりました。削除する版を確認してください。".into());
        }
        rule.earlier.retain(|v| v.id != key);
    } else {
        return Err("削除できません。自分の作品を選び直してください。".into());
    }
    Ok(json!({}))
}

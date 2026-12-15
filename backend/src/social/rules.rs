//! Public rule names point at a particular revision. Retain immutable older
//! settings outside the lobby response so an old link keeps its meaning.
use super::*;
use crate::Shared;
use qk_engine::Settings;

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
    settings: Settings,
    source: String,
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
            .map(|rule| rule.view(db, uid, &rule.current))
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
    let source = field(data, "source");
    let summary = field(data, "summary");
    if summary.chars().count() > 160 || summary.chars().any(char::is_control) {
        return Err("説明・変更点は改行せず160文字以内で入力してください。".into());
    }
    let settings: Settings = serde_json::from_value(data["settings"].clone())
        .map_err(|_| "ルールの設定を確認してください。")?;
    if source.len() > 8192 || data["settings"].to_string().len() > 160 * 1024 {
        return Err("ルールが大きすぎます。内容を短くしてください。".into());
    }
    let rules = &db.social.rules;
    let prior = rules.iter().find(|r| r.owner == uid && r.name == name);
    let latest = prior.map_or("", |r| r.current.id.as_str());
    if let Some(id) = data.get("previous")
        && id.as_str() != Some(latest)
    {
        return Err("この名前の作品は別の画面で更新されました。一覧を読み直すか、別の名前で公開してください。".into());
    }
    if prior.is_none() && rules.iter().filter(|r| r.owner == uid).count() >= 30 {
        return Err("共有は30件までです。不要なルールを削除してください。".into());
    }
    settings.validate()?;
    let mut earlier = Vec::new();
    let mut version = 1;
    if let Some(rule) = prior {
        let old = &rule.current;
        if old.settings == settings && old.source == source && old.summary == summary {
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
        settings,
        source: source.into(),
        version,
        summary: summary.into(),
    };
    let rules = &mut db.social.rules;
    rules.retain(|r| r.name != name || r.owner != uid);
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

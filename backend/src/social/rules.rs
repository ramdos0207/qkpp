//! Lists include revision metadata. Only a request for a specific revision
//! includes its source files.
use super::*;
use crate::{Shared, compiler::Build};

const MAX_REVISIONS: usize = 10;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Rule {
    pub(super) owner: String,
    pub(super) name: String,
    #[serde(flatten)]
    pub(super) current: Version,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) earlier: Vec<Shared<Version>>,
}

fn initial_version() -> u32 {
    1
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Version {
    pub(super) id: String,
    #[serde(flatten)]
    pub(super) build: Build,
    // Rules from the first storage format have no publication timestamp.
    #[serde(default)]
    at: i64,
    #[serde(default = "initial_version")]
    pub(super) version: u32,
    #[serde(default)]
    summary: String,
    // A preset key or an immutable published rule revision. Legacy bots
    // without a target are still available as source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bot_target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bot_level: Option<u8>,
}

impl Rule {
    fn view(&self, db: &Db, uid: &str, item: &Version, with_source: bool) -> Value {
        let metadata = |v: &Version| {
            json!({
                "id": v.id, "version": v.version, "at": v.at, "summary": v.summary,
            })
        };
        let mut row = metadata(item);
        row["name"] = json!(self.name);
        row["author"] = json!(db.users[&self.owner].name);
        row["own"] = json!(uid == self.owner);
        row["latest"] = json!(self.current.id);
        row["versions"] = json!(self.earlier.len() + 1);
        let bot = item.build.project.get("bot").is_some();
        if let Some(target) = &item.bot_target {
            row["botTarget"] = json!(target);
            row["botLevel"] = json!(item.bot_level);
        }
        if with_source || !bot {
            row["history"] = Value::Array(self.revisions().map(metadata).collect());
        }
        if with_source {
            row["project"] = item.build.project.clone();
            if item.build.artifact.is_some() {
                row["buildId"] = json!(item.id);
            }
        } else {
            row["format"] = json!(if bot { "bot" } else { "toml" });
        }
        row
    }
    pub(super) fn revisions(&self) -> impl Iterator<Item = &Version> {
        std::iter::once(&self.current).chain(self.earlier.iter().rev().map(|v| &**v))
    }
}

pub(super) fn list(db: &Db, uid: &str) -> Value {
    Value::Array(
        db.social
            .rules
            .iter()
            .rev()
            .map(|rule| rule.view(db, uid, &rule.current, false))
            .collect(),
    )
}

pub(super) fn get(db: &Db, uid: &str, key: &str) -> Reply {
    for rule in db.social.rules.iter().rev() {
        if let Some(item) = rule.revisions().find(|v| v.id == key) {
            return Ok(rule.view(db, uid, item, true));
        }
    }
    Err("この版は公開されていません。一覧から最新のルールを選んでください。".into())
}

pub(crate) fn published<'a>(db: &'a Db, key: &str) -> Option<&'a Build> {
    db.social
        .rules
        .iter()
        .flat_map(|r| r.revisions())
        .find(|v| v.id == key && v.build.artifact.is_some())
        .map(|v| &v.build)
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct PublishedBot {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: u32,
    pub target: String,
    pub level: u8,
}

// Snapshot the attribution along with the executable. A later publication
// or removal cannot replace the opponent in a room, rematch or template.
pub(crate) fn bot_info(db: &Db, key: &str) -> Option<PublishedBot> {
    let (rule, item) = db
        .social
        .rules
        .iter()
        .find_map(|r| r.revisions().find(|v| v.id == key).map(|v| (r, v)))?;
    Some(PublishedBot {
        id: item.id.clone(),
        name: rule.name.clone(),
        author: db.users[&rule.owner].name.clone(),
        version: item.version,
        target: item.bot_target.clone()?,
        level: item.bot_level?,
    })
}

pub(super) fn save(db: &mut Db, uid: &str, data: &Value) -> Reply {
    let name = text(data, "name", 40)?;

    let summary = field(data, "summary");
    if summary.chars().count() > 160 || summary.chars().any(char::is_control) {
        return Err("説明は改行せず160文字以内で入力してください。".into());
    }
    if data.as_object().is_none_or(|o| {
        o.keys().any(|key| {
            !matches!(
                key.as_str(),
                "name" | "summary" | "previous" | "buildId" | "botTarget" | "botLevel"
            )
        })
    }) {
        return Err("公開するビルドIDを指定してください。".into());
    }
    let build = db.build(uid, data)?.clone();
    let bot = build.project.get("bot").is_some();
    let (bot_target, bot_level) = if bot {
        let target = field(data, "botTarget");
        if qk_engine::Settings::preset(target).preset != target
            && !published(db, target).is_some_and(|b| b.rules().is_ok())
        {
            return Err("対象の公式プリセットか公開プリセットの版を選んでください。".into());
        }
        let level = data
            .get("botLevel")
            .map_or(Some(3), Value::as_u64)
            .filter(|n| (1..=5).contains(n))
            .ok_or("botのlevelは1〜5で指定してください。")?;
        (Some(target.to_owned()), Some(level as u8))
    } else {
        if data.get("botTarget").is_some()
            || data.get("botLevel").is_some()
            || build.rules()?.bot_wasm.is_some()
        {
            return Err("ルールとbotは個別にビルドして公開してください。".into());
        }
        (None, None)
    };
    let rules = &db.social.rules;
    let prior = rules.iter().find(|r| {
        r.owner == uid && r.name == name && r.current.build.project.get("bot").is_some() == bot
    });
    let latest = prior.map_or("", |r| r.current.id.as_str());
    if let Some(id) = data.get("previous")
        && id.as_str() != Some(latest)
    {
        if id == "" {
            return Err("同じ名前の作品を公開済みです。別の名前を入力するか、一覧から自分の作品を開いてください。".into());
        }
        return Err("この名前の作品は別の画面で更新されました。一覧を読み直すか、別の名前で公開してください。".into());
    }
    if prior.is_none() && rules.iter().filter(|r| r.owner == uid).count() >= 30 {
        return Err("共有は30件までです。不要なルールを削除してください。".into());
    }
    let mut earlier = Vec::new();
    let mut version = 1;
    if let Some(rule) = prior {
        let old = &rule.current;
        if old.build.hash() == build.hash()
            && old.summary == summary
            && old.bot_target == bot_target
            && old.bot_level == bot_level
        {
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
        build,
        version,
        summary: summary.into(),
        bot_target,
        bot_level,
    };
    let rules = &mut db.social.rules;
    rules.retain(|r| {
        r.name != name || r.owner != uid || r.current.build.project.get("bot").is_some() != bot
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

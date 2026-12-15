use crate::{Db, Reply, User, field, id, now, registered, stats, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Serialize, Deserialize)]
struct Notice {
    id: String,
    kind: String,
    message: String,
    path: String,
    at: i64,
    read: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Club {
    id: String,
    name: String,
    description: String,
    owner: String,
    members: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Rule {
    id: String,
    owner: String,
    name: String,
    settings: qk_engine::Settings,
    source: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Report {
    id: String,
    from: String,
    uid: String,
    room: String,
    reason: String,
    at: i64,
    closed: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Social {
    following: HashMap<String, HashSet<String>>,
    notices: HashMap<String, Vec<Notice>>,
    clubs: Vec<Club>,
    rules: Vec<Rule>,
    reports: Vec<Report>,
}

pub fn notify(db: &mut Db, uid: &str, kind: &str, message: &str, path: &str) {
    if !db.users.get(uid).is_some_and(|u| !u.deleted) {
        return;
    }
    let notices = db.social.notices.entry(uid.to_string()).or_default();
    // Following someone again or receiving a rematch invitation should not
    // bury a tournament call under duplicate notices for the same destination.
    if matches!(kind, "invite" | "follow" | "turn" | "async") {
        notices.retain(|n| n.kind != kind || n.path != path);
    }
    notices.insert(
        0,
        Notice {
            id: id(),
            kind: kind.into(),
            message: message.into(),
            path: path.into(),
            at: now(),
            read: false,
        },
    );
    notices.truncate(200)
}
pub fn clear_turn(db: &mut Db, uid: &str, room: &str) {
    if !db.social.notices.contains_key(uid) {
        return;
    }
    if let Some(notices) = db.social.notices.get_mut(uid) {
        notices.retain(|n| {
            !matches!(n.kind.as_str(), "turn" | "async")
                || n.path.strip_prefix("/room/") != Some(room)
        });
    }
}
pub fn report(db: &mut Db, from: &str, uid: &str, room: &str, reason: &str) {
    db.social.reports.push(Report {
        id: id(),
        from: from.into(),
        uid: uid.into(),
        room: room.into(),
        reason: reason.into(),
        at: now(),
        closed: false,
    })
}
pub fn remove(db: &mut Db, uid: &str) {
    db.social.notices.remove(uid);
    if let Some(user) = db.users.get(uid).filter(|user| user.registered()) {
        // The handle can be reused after withdrawal. Never send an old
        // follower to a different account using that handle.
        let path = format!("/user/{}", user.handle);
        for notices in db.social.notices.values_mut() {
            notices.retain(|n| n.kind != "follow" || n.path != path);
        }
    }
    db.social.following.remove(uid);
    for users in db.social.following.values_mut() {
        users.remove(uid);
    }
    db.social.clubs.retain_mut(|club| {
        club.members.retain(|id| id != uid);
        if club.owner == uid
            && let Some(next) = club.members.first()
        {
            club.owner = next.clone();
        }
        !club.members.is_empty()
    });
}
fn follows(db: &Db, a: &str, b: &str) -> bool {
    db.social
        .following
        .get(a)
        .is_some_and(|list| list.contains(b))
}
pub fn friends(db: &Db, a: &str, b: &str) -> bool {
    follows(db, a, b) && follows(db, b, a)
}
pub fn member(db: &Db, club: &str, uid: &str) -> bool {
    db.social
        .clubs
        .iter()
        .any(|c| c.id == club && c.members.iter().any(|m| m == uid))
}
/// A lineup is signed by the current club manager, not by the event host.
pub fn event_club<'a>(db: &'a Db, id: &str) -> Option<(&'a str, &'a str)> {
    db.social
        .clubs
        .iter()
        .find(|c| c.id == id)
        .map(|c| (c.name.as_str(), c.owner.as_str()))
}
pub fn visible(db: &Db, viewer: &str, user: &str, kind: &str) -> bool {
    if viewer == user {
        return true;
    }
    let Some(u) = db.users.get(user) else {
        return false;
    };
    if !u.registered() {
        return false;
    }
    let default = if kind == "online" {
        "friends"
    } else {
        "public"
    };
    match u.privacy.get(kind).map(String::as_str).unwrap_or(default) {
        "public" if kind != "online" => true,
        "public" | "friends" => friends(db, viewer, user),
        _ => false,
    }
}
pub fn identity(db: &Db, user: &str) -> Value {
    if let Some(u) = db.users.get(user) {
        u.identity()
    } else {
        json!({"id":user,"name":user.strip_prefix("bot:").unwrap_or("ゲスト"),"icon":"","handle":""})
    }
}
pub fn summary(db: &Db, uid: &str) -> (Value, Value, usize, Value) {
    let clubs: Vec<_> = db
        .social
        .clubs
        .iter()
        .filter(|c| c.members.iter().any(|member| member == uid))
        .map(|c| json!({"id":c.id,"name":c.name}))
        .collect();
    let mut friends: Vec<_> = db
        .social
        .following
        .get(uid)
        .into_iter()
        .flatten()
        .filter(|v| friends(db, uid, v))
        .map(|v| identity(db, v))
        .collect();
    friends.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let notices = db
        .social
        .notices
        .get(uid)
        .map(Vec::as_slice)
        .unwrap_or_default();
    (
        json!(clubs),
        json!(friends),
        notices.iter().filter(|n| !n.read).count(),
        json!(notices.first().filter(|n| !n.read)),
    )
}

fn contact(db: &Db, uid: &str, u: &User) -> Value {
    let mut row = u.identity();
    row["following"] = json!(follows(db, uid, &u.id));
    row["follower"] = json!(follows(db, &u.id, uid));
    row["friend"] = json!(friends(db, uid, &u.id));
    if visible(db, uid, &u.id, "online") {
        row["online"] = json!(db.online.contains(&u.id))
    }
    row
}
pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op{
        "users.search"=>{
            let term=field(data,"q").to_lowercase();
            let filter=field(data,"filter");
            let mut users:Vec<_>=db.users.values().filter(|u|u.registered()&&u.id!=uid&&
                (u.name.to_lowercase().contains(&term)||u.handle.contains(&term))&&
                match filter {
                    "following"=>follows(db,uid,&u.id),
                    "followers"=>follows(db,&u.id,uid),
                    "friends"=>friends(db,uid,&u.id),
                    _=>visible(db,uid,&u.id,"profile")||u.handle==term
                }).collect();
            users.sort_by_key(|u|&u.handle);
            Ok(json!(users.into_iter().take(100).map(|u|contact(db,uid,u)).collect::<Vec<_>>()))
        }
        "users.profile"=>{
            let handle=field(data,"handle");
            let u=if handle.is_empty(){&db.users[uid]}else{
                db.users.values().find(|u|u.handle==handle&&u.registered()).ok_or("ユーザーが見つかりません。IDを確認してください。")?
            };
            let mut value=contact(db,uid,u);
            if visible(db,uid,&u.id,"profile"){
                value["bio"]=json!(u.bio);
                value["favorite"]=json!(u.favorite);
                value["profile"]=stats::profile(db,&u.id);
            }
            value["history"]=json!(visible(db,uid,&u.id,"history"));
            value["book"]=json!(visible(db,uid,&u.id,"book"));
            Ok(value)
        }
        "notices.list"=>Ok(json!(db.social.notices.get(uid).map(Vec::as_slice).unwrap_or_default())),
        "clubs.list"=>Ok(json!(db.social.clubs.iter().map(|c|json!({
            "id":c.id,"name":c.name,"description":c.description,"size":c.members.len(),
            "owner":identity(db,&c.owner),"joined":member(db,&c.id,uid)
        })).collect::<Vec<_>>())),
        "clubs.get"=>{
            let c=db.social.clubs.iter().find(|c|c.id==field(data,"id")).ok_or("団体が見つかりません。一覧を確認してください。")?;
            let mut people:Vec<_>=c.members.iter().map(|v|{
                let mut row=identity(db,v);
                row["rating"]=json!(stats::club_rating(db,v));
                row
            }).collect();
            people.sort_by_key(|v|std::cmp::Reverse(v["rating"].as_i64()));
            Ok(json!({"id":c.id,"owner":identity(db,&c.owner),"name":c.name,"description":c.description,"members":people,"joined":member(db,&c.id,uid)}))
        }
        "rules.list"=>Ok(json!(db.social.rules.iter().rev().map(|r|json!({"id":r.id,"name":r.name,
            "settings":r.settings,"source":r.source,"author":db.users[&r.owner].name,"own":uid==r.owner
        })).collect::<Vec<_>>())),
        "reports.list" if db.users[uid].admin()=> Ok(json!(db.social.reports.iter().rev().map(|r|json!({
            "report":r,"from":identity(db,&r.from),"user":identity(db,&r.uid),
            "suspended":db.users.get(&r.uid).is_some_and(|u|u.suspended)
        })).collect::<Vec<_>>())),
        _=>Err("unknown".into())
    }
}

pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let key = field(data, "id");
    match op {
        "notices.read" => {
            let kind = field(data, "kind");
            let read = data["read"].as_bool().unwrap_or(true);
            if !read && key.is_empty() {
                return Err("未読に戻す通知を1件選んでください。".into());
            }
            for n in db.social.notices.entry(uid.into()).or_default() {
                if (key.is_empty() || n.id == key) && (kind.is_empty() || n.kind == kind) {
                    n.read = read;
                }
            }
        }
        "rules.save" => {
            let name = text(data, "name", 40)?;
            let source = field(data, "source");
            let settings: qk_engine::Settings = serde_json::from_value(data["settings"].clone())
                .map_err(|_| "ルールの設定を確認してください。")?;
            if source.len() > 8192 || data["settings"].to_string().len() > 128 * 1024 {
                return Err("ルールが大きすぎます。内容を短くしてください。".into());
            }
            settings.validate()?;
            db.social.rules.retain(|r| r.name != name || r.owner != uid);
            if db.social.rules.iter().filter(|r| r.owner == uid).count() >= 30 {
                return Err("共有は30件までです。不要なルールを削除してください。".into());
            }
            let id = id();
            db.social.rules.push(Rule {
                id: id.clone(),
                name,
                settings,
                source: source.into(),
                owner: uid.into(),
            });
            return Ok(json!({"id":id}));
        }
        "rules.delete" => db.social.rules.retain(|r| r.id != key || r.owner != uid),
        _ => {
            registered(db, uid)?;
            return write_member(db, uid, op, data);
        }
    }
    Ok(json!({}))
}
fn write_member(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let key = field(data, "id");
    match op {
        "prefs.save" => {
            if !data.is_object() || data.to_string().len() > 4096 {
                return Err("設定の内容を確認してください。".into());
            }
            db.users.get_mut(uid).unwrap().prefs = data.clone()
        }
        "users.edit" => {
            let name = crate::auth::display_name(data)?;
            let favorite = field(data, "favorite");
            if !favorite.is_empty() && !valid_prime(favorite) {
                return Err("推し素数は120桁以内の素数を入力してください。".into());
            }
            let icon = field(data, "icon");
            let bio = field(data, "bio");
            if bio.chars().count() > 240 || icon.chars().count() > 2 {
                return Err("アイコンは2文字、自己紹介は240文字以内にしてください。".into());
            }
            let u = db.users.get_mut(uid).unwrap();
            u.name = name;
            u.icon = icon.into();
            u.favorite = favorite.into();
            u.bio = bio.into();
        }
        "users.privacy" => {
            let u = db.users.get_mut(uid).unwrap();
            for kind in ["profile", "book", "history", "online"] {
                let v = field(data, kind);
                if !matches!(v, "public" | "friends" | "private") {
                    return Err("すべての公開範囲を選んでください。".into());
                }
                u.privacy.insert(kind.into(), v.into());
            }
        }
        "users.follow" => {
            if !db.users.get(key).is_some_and(User::registered) || key == uid {
                return Err("相手のIDを確認してください。".into());
            }
            let list = db.social.following.entry(uid.into()).or_default();
            if data["follow"] == true {
                if list.insert(key.into()) {
                    let u = &db.users[uid];
                    let path = format!("/user/{}", u.handle);
                    let message = if friends(db, uid, key) {
                        format!("{}さんとフレンドになりました。", u.name)
                    } else {
                        format!("{}さんにフォローされました。", u.name)
                    };
                    notify(db, key, "follow", &message, &path);
                }
            } else {
                list.remove(key);
            }
        }
        "clubs.save" => {
            let name = text(data, "name", 32)?;
            let description = field(data, "description").to_string();
            if description.chars().count() > 600 {
                return Err("団体の説明は600文字以内で入力してください。".into());
            }
            if key.is_empty() {
                let id = id();
                db.social.clubs.push(Club {
                    id: id.clone(),
                    owner: uid.into(),
                    name,
                    description,
                    members: vec![uid.into()],
                });
                return Ok(json!({"id":id}));
            }
            let c = db
                .social
                .clubs
                .iter_mut()
                .find(|c| c.id == key && c.owner == uid)
                .ok_or("団体の管理者に変更を依頼してください。")?;
            c.name = name;
            c.description = description;
        }
        "clubs.join" | "clubs.leave" | "clubs.transfer" => {
            let c = db
                .social
                .clubs
                .iter_mut()
                .find(|c| c.id == key)
                .ok_or("団体が見つかりません。一覧を確認してください。")?;
            if op == "clubs.join" {
                if !c.members.iter().any(|m| m == uid) {
                    c.members.push(uid.into())
                }
            } else if op == "clubs.transfer" {
                let successor = field(data, "uid");
                if c.owner != uid || !c.members.iter().any(|m| m == successor) {
                    return Err("管理者が団体メンバーを指定してください。".into());
                }
                c.owner = successor.into()
            } else {
                if c.owner == uid && c.members.len() > 1 {
                    return Err("先に別のメンバーへ管理権限を譲ってください。".into());
                }
                c.members.retain(|m| m != uid);
                db.social.clubs.retain(|c| !c.members.is_empty());
            }
        }
        "reports.add" => {
            let reason = text(data, "reason", 500)?;
            if key == uid || !db.users.contains_key(key) {
                return Err("通報する相手を確認してください。".into());
            }
            if db
                .social
                .reports
                .iter()
                .any(|r| r.from == uid && r.uid == key && r.at > now() - 60000)
            {
                return Err("通報を受け付けました。同じ相手の通報は1分待ってください。".into());
            }
            let room = field(data, "room");
            if room.len() > 64 {
                return Err("部屋IDを確認してください。".into());
            }
            report(db, uid, key, room, &reason)
        }
        "reports.resolve" if db.users[uid].admin() => {
            let r = db
                .social
                .reports
                .iter_mut()
                .find(|r| r.id == key)
                .ok_or("通報が見つかりません。再読み込みしてください。")?;
            r.closed = true;
            if let Some(suspended) = data["suspend"].as_bool()
                && r.uid != uid
                && let Some(u) = db.users.get_mut(&r.uid)
            {
                u.suspended = suspended;
                if suspended {
                    db.sessions.retain(|_, s| s.uid != r.uid)
                }
            }
        }
        _ => return Err("この操作は使えません。画面を更新してください。".into()),
    }
    Ok(json!({}))
}
pub fn valid_prime(value: &str) -> bool {
    !value.starts_with('0')
        && value.len() <= 120
        && value.bytes().all(|b| b.is_ascii_digit())
        && value
            .parse::<num_bigint::BigUint>()
            .is_ok_and(|n| qk_math::is_prime(&n))
}

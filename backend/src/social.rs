mod clubs;
pub(crate) mod postgres;
pub(crate) mod rules;
use crate::{Db, Reply, User, field, id, now, registered, stats, text};
use base64::{Engine, engine::general_purpose::STANDARD};
use clubs::Club;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Notice {
    id: String,
    kind: String,
    message: String,
    path: String,
    at: i64,
    read: bool,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Report {
    id: String,
    from: String,
    uid: String,
    room: String,
    reason: String,
    at: i64,
    closed: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Feedback {
    sender: Option<String>,
    message: String,
    at: i64,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Social {
    following: HashMap<String, HashSet<String>>,
    notices: HashMap<String, Vec<Notice>>,
    clubs: Vec<Club>,
    rules: Vec<crate::Shared<rules::Rule>>,
    reports: Vec<Report>,
    feedback: crate::Shared<Vec<Feedback>>,
}

pub fn notify(db: &mut Db, uid: &str, kind: &str, message: &str, path: &str) {
    if let Some(batch) = &mut db.pending {
        if !uid.starts_with("bot:") {
            batch.notices.push(postgres::Delivery::Send(
                uid.into(),
                kind.into(),
                message.into(),
                path.into(),
            ));
        }
        return;
    }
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
    if let Some(batch) = &mut db.pending {
        if !uid.starts_with("bot:") {
            batch
                .notices
                .push(postgres::Delivery::Clear(uid.into(), room.into()));
        }
        return;
    }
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
        club.pending.retain(|id| id != uid);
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

const FEEDBACK_PAGE: usize = 20;

fn feedback_before(data: &Value) -> i64 {
    data["before"].as_i64().unwrap_or(i64::MAX)
}

fn feedback_page<'a>(
    mut rows: impl Iterator<Item = (i64, Option<&'a str>, &'a str, i64)>,
) -> Value {
    let items = rows.by_ref().take(FEEDBACK_PAGE).map(|(id, handle, message, at)| {
        json!({"id":id, "handle":handle, "message":message, "at":at})
    }).collect::<Vec<_>>();
    json!({"items":items, "more":rows.next().is_some()})
}

pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "users.search" => {
            let term = field(data, "q").to_lowercase();
            let filter = field(data, "filter");
            let mut users: Vec<_> = db
                .users
                .values()
                .filter(|u| {
                    u.registered()
                        && u.id != uid
                        && (u.name.to_lowercase().contains(&term) || u.handle.contains(&term))
                        && match filter {
                            "following" => follows(db, uid, &u.id),
                            "followers" => follows(db, &u.id, uid),
                            "friends" => friends(db, uid, &u.id),
                            _ => visible(db, uid, &u.id, "profile") || u.handle == term,
                        }
                })
                .collect();
            users.sort_by_key(|u| &u.handle);
            Ok(json!(
                users
                    .into_iter()
                    .take(100)
                    .map(|u| contact(db, uid, u))
                    .collect::<Vec<_>>()
            ))
        }
        "users.profile" => {
            let handle = field(data, "handle");
            let u = if handle.is_empty() {
                &db.users[uid]
            } else {
                db.users
                    .values()
                    .find(|u| u.handle == handle && u.registered())
                    .ok_or("ユーザーが見つかりません。IDを確認してください。")?
            };
            let mut value = contact(db, uid, u);
            if visible(db, uid, &u.id, "profile") {
                value["bio"] = json!(u.bio);
                value["favorite"] = json!(u.favorite);
                value["profile"] = stats::profile(db, &u.id);
            }
            value["history"] = json!(visible(db, uid, &u.id, "history"));
            value["book"] = json!(visible(db, uid, &u.id, "book"));
            Ok(value)
        }
        "notices.list" => Ok(json!(
            db.social
                .notices
                .get(uid)
                .map(Vec::as_slice)
                .unwrap_or_default()
        )),
        "clubs.list" => Ok(json!(
            db.social
                .clubs
                .iter()
                .map(|club| club.view(db, uid, false))
                .collect::<Vec<_>>()
        )),
        "clubs.get" => {
            let club = db
                .social
                .clubs
                .iter()
                .find(|c| c.id == field(data, "id"))
                .ok_or("団体が見つかりません。一覧を確認してください。")?;
            Ok(club.view(db, uid, true))
        }
        "rules.list" => Ok(rules::list(db, uid)),
        "rules.get" => rules::get(db, uid, field(data, "id")),
        "feedback.list" if db.users[uid].admin() => {
            // The file store is append-only, so positions are stable across new submissions.
            let before = feedback_before(data);
            let rows = db
                .social
                .feedback
                .iter()
                .enumerate()
                .rev()
                .skip_while(|(i, _)| *i as i64 + 1 >= before)
                .map(|(i, f)| {
                    let handle = f
                        .sender
                        .as_ref()
                        .and_then(|id| db.users.get(id))
                        .map(|u| u.handle.as_str());
                    (i as i64 + 1, handle, f.message.as_str(), f.at)
                });
            Ok(feedback_page(rows))
        }
        "feedback.list" => Err("フィードバックの一覧は管理者だけが閲覧できます。".into()),
        "reports.list" if db.users[uid].admin() => Ok(json!(
            db.social
                .reports
                .iter()
                .rev()
                .map(|r| json!({
                    "report":r,"from":identity(db,&r.from),"user":identity(db,&r.uid),
                    "suspended":db.users.get(&r.uid).is_some_and(|u|u.suspended)
                }))
                .collect::<Vec<_>>()
        )),
        _ => Err("unknown".into()),
    }
}

pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let key = field(data, "id");
    match op {
        "feedback.add" => {
            let message = field(data, "message");
            if message.is_empty() || message.chars().count() > 2000 {
                return Err("フィードバックは1〜2000文字で入力してください。".into());
            }
            if message
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            {
                return Err("使用できない文字があります。制御文字を取り除いてください。".into());
            }
            db.social.feedback.push(Feedback {
                sender: db.users[uid].registered().then(|| uid.to_owned()),
                message: message.into(),
                at: now(),
            });
        }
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
        "rules.save" => return rules::save(db, uid, data),
        "rules.delete" => return rules::delete(db, uid, data),
        _ => {
            registered(db, uid)?;
            return write_member(db, uid, op, data);
        }
    }
    Ok(json!({}))
}
// The browser crops and scales locally. Accept only a fixed-size pixel buffer,
// never file headers, metadata, executable content or remote URLs.
fn icon_png(data: &Value) -> Result<String, String> {
    const SIZE: u32 = 128;
    const BYTES: usize = (SIZE * SIZE * 4) as usize;
    const INVALID: &str = "アイコン画像を読み込めませんでした。別の画像を選んでください。";
    let encoded = data
        .as_str()
        .filter(|s| s.len() == BYTES.div_ceil(3) * 4)
        .ok_or(INVALID)?;
    let pixels = STANDARD.decode(encoded).map_err(|_| INVALID)?;
    if pixels.len() != BYTES {
        return Err(INVALID.into());
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|_| INVALID)?;
    writer.write_image_data(&pixels).map_err(|_| INVALID)?;
    writer.finish().map_err(|_| INVALID)?;
    Ok(STANDARD.encode(png))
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
            if let Some(image) = data.get("iconRgba") {
                if image.is_null() {
                    u.icon_id = None;
                    u.icon_png = None;
                } else {
                    u.icon_png = Some(icon_png(image)?.into());
                    u.icon_id = Some(id());
                }
            }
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
        "clubs.save" => return clubs::save(db, uid, key, data),
        "clubs.join" | "clubs.leave" | "clubs.transfer" | "clubs.decide" => {
            return clubs::manage(db, uid, key, op, data);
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
                    let target = r.uid.clone();
                    db.revoke(&target)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_edits_preserve_text_and_only_publish_the_current_url() {
        let mut db: Db = serde_json::from_value(json!({
            "users":{"a":{"id":"a","handle":"alice","icon":"A"}}
        }))
        .unwrap();
        assert!(db.users["a"].identity().get("iconUrl").is_none());
        let mut data =
            json!({"name":"Alice","icon":"A","iconRgba":STANDARD.encode(vec![123; 128 * 128 * 4])});
        db.write("a", "users.edit", &data).unwrap();
        let mut db: Db = serde_json::from_value(json!(&db)).unwrap();
        let profile = db.users["a"].identity();
        let url = profile["iconUrl"].as_str().unwrap();
        assert!(url.starts_with("/api/icons/a/"));
        assert_eq!(
            profile,
            json!({"name":"Alice","icon":"A","handle":"alice","id":"a","iconUrl":url})
        );
        let bytes = STANDARD
            .decode(db.users["a"].icon_png.as_deref().unwrap())
            .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; 128 * 128 * 4];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (128, 128));
        assert!(pixels.iter().all(|&c| c == 123));
        data["name"] = json!("Other");
        for bad in [
            json!("url"),
            json!(false),
            json!("!".repeat(87384)),
            json!(STANDARD.encode(vec![0; 65537])),
        ] {
            data["iconRgba"] = bad;
            assert!(db.write("a", "users.edit", &data).is_err());
            assert_eq!(db.users["a"].identity(), profile);
        }
        data["iconRgba"] = Value::Null;
        db.write("a", "users.edit", &data).unwrap();
        assert!(db.users["a"].icon_png.is_none());
        assert!(db.users["a"].identity().get("iconUrl").is_none());
        assert_eq!(db.users["a"].icon, "A");
    }

    #[test]
    fn feedback_survives_an_upgrade_without_linking_guest_posts() {
        let mut db: Db = serde_json::from_value(json!({"social":{"reports":[]}})).unwrap();
        db.users.insert("guest".into(), User::default());
        for message in [" \n ", "a\0b", &"あ".repeat(2001)] {
            assert!(
                db.write("guest", "feedback.add", &json!({"message":message}))
                    .is_err()
            );
        }
        let message = "🃏".repeat(2000);
        db.write("guest", "feedback.add", &json!({"message":message}))
            .unwrap();
        db.users.get_mut("guest").unwrap().handle = "registered".into();
        let db: Db = serde_json::from_value(json!(db)).unwrap();
        assert_eq!(db.social.feedback.len(), 1);
        assert_eq!(db.social.feedback[0].sender, None);
        assert_eq!(db.social.feedback[0].message, message);
        assert!(db.read("guest", "feedback.list", &json!({})).is_err());
    }
}

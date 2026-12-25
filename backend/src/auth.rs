pub mod mail;
pub mod oauth;
mod services;
pub use services::Services;
const TOO_MANY: &str = "試行回数が多すぎます。1分待ってから再度お試しください。";

use crate::{App, Db, Reply, field, id, now, social, stats, text, transport};
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::SocketAddr};

const SESSION_MS: i64 = 30 * 86_400_000;
// Local development without a mail service must never be a release fallback.
const ALLOW_UNVERIFIED_EMAIL: bool = cfg!(debug_assertions);
const BAD_LOGIN: &str = "メールアドレスまたはパスワードが違います。入力を確認してください。";
// Synthetic PHC with the same cost as Argon2::default(). It never grants access.
const DUMMY_HASH: &str = concat!(
    "$argon2id$v=19$m=19456,t=2,p=1$",
    "AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
);

pub(crate) fn admin_id() -> Option<String> {
    std::env::var("QK_ADMIN_ID")
        .ok()
        .filter(|id| !id.is_empty())
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub handle: String,
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) icon_id: Option<String>,
    // PostgreSQL reads the image separately. Only file snapshots and new uploads need it here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) icon_png: Option<std::sync::Arc<str>>,
    pub email: String,
    pub(crate) password: String,
    #[serde(default)]
    pub(crate) identities: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) email_verified: bool,
    pub prefs: Value,
    pub privacy: HashMap<String, String>,
    pub favorite: String,
    pub bio: String,
    pub created: i64,
    pub deleted: bool,
    pub suspended: bool,
}
impl User {
    pub fn registered(&self) -> bool {
        !self.handle.is_empty() && !self.deleted
    }
    pub fn predates_account(&self, time: i64) -> bool {
        self.registered() && crate::day(time) < crate::day(self.created)
    }
    pub fn admin(&self) -> bool {
        self.registered() && admin_id().is_some_and(|id| id == self.id)
    }
    pub fn identity(&self) -> Value {
        let mut value =
            json!({"id":self.id,"name":self.name,"handle":self.handle,"icon":self.icon});
        self.add_icon_url(&mut value);
        value
    }
    pub(crate) fn set_icon(&mut self, png: Option<String>) {
        self.icon_id = png.as_ref().map(|_| id());
        self.icon_png = png.map(Into::into);
    }
    pub fn add_icon_url(&self, value: &mut Value) {
        if let Some(version) = &self.icon_id
            && self.registered()
            && !self.suspended
        {
            value["iconUrl"] = json!(format!("/api/icons/{}/{version}", self.id));
        }
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub uid: String,
    pub expires: i64,
}
fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
pub fn cookie(headers: &HeaderMap) -> String {
    headers
        .get(header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| {
            h.split(';')
                .find_map(|s| s.trim().strip_prefix("qk_session="))
        })
        .map(digest)
        .unwrap_or_default()
}
pub fn identify(db: &Db, token: &str) -> Option<String> {
    let session = db.sessions.get(token)?;
    let u = db.users.get(&session.uid)?;
    (session.expires > now() && !u.deleted && !u.suspended).then(|| session.uid.clone())
}
pub fn display_name(data: &Value) -> Result<String, String> {
    let name = text(data, "name", 24)?;
    if name.contains(':') || name.starts_with("bot:") || name == "退会したユーザー" {
        return Err("この表示名は使えません。別の名前を入力してください。".into());
    }
    Ok(name)
}
fn handle(data: &Value) -> Result<String, String> {
    let h = field(data, "handle").to_ascii_lowercase();
    if !(3..=24).contains(&h.len())
        || !h.bytes().all(|b| b.is_ascii_alphanumeric())
        || [
            "login", "register", "edit", "admin", "search", "privacy", "settings", "friends",
        ]
        .contains(&h.as_str())
    {
        return Err("ユーザーIDは3〜24文字の英数字で、別のIDを指定してください。".into());
    }
    Ok(h)
}
fn email(data: &Value) -> Result<String, String> {
    let address = field(data, "email").to_ascii_lowercase();
    if address.len() > 254
        || address.contains(|c: char| c.is_whitespace() || c.is_control() || ",;<>".contains(c))
        || !address.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty()
                && !host.contains('@')
                && host.contains('.')
                && !host.starts_with('.')
                && !host.ends_with('.')
        })
    {
        return Err("メールアドレスの形式を確認してください。".into());
    }
    Ok(address)
}
async fn credentials(
    server: &App,
    password: &str,
    old: String,
    new: &str,
) -> Result<String, String> {
    if password.len() > 1024 {
        return Err(BAD_LOGIN.into());
    }
    if !new.is_empty() && (new.chars().count() < 10 || new.len() > 1024) {
        return Err("新しいパスワードは10文字以上、1024バイト以内で設定してください。".into());
    }
    let slot = server
        .passwords
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| "時間をおいてお試しください。")?;
    let password = password.to_owned();
    let new = new.to_owned();
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let kdf = Argon2::default();
        if !old.is_empty() {
            let hash = PasswordHash::new(&old).map_err(|_| BAD_LOGIN)?;
            kdf.verify_password(password.as_bytes(), &hash)
                .map_err(|_| BAD_LOGIN)?;
        }
        if new.is_empty() {
            return Ok(old);
        }
        let salt = SaltString::generate(&mut OsRng);
        Ok(kdf
            .hash_password(new.as_bytes(), &salt)
            .map_err(|_| "登録できません。時間をおいてお試しください。")?
            .to_string())
    })
    .await
    .map_err(|_| "時間をおいてお試しください。")?
}
pub fn me(db: &Db, uid: &str) -> Value {
    let user = &db.users[uid];
    let mut identity = user.identity();
    let (clubs, friends, unread, latest) = social::summary(db, uid);
    identity["guest"] = json!(!user.registered());
    identity["admin"] = json!(user.admin());
    identity["email"] = json!(user.email);
    identity["providers"] = json!(user.identities.keys().collect::<Vec<_>>());
    identity["emailVerified"] = json!(user.email_verified);
    identity["hasPassword"] = json!(!user.password.is_empty());
    identity["prefs"] = user.prefs.clone();
    identity["privacy"] = json!(user.privacy);
    identity["favorite"] = json!(user.favorite);
    identity["bio"] = json!(user.bio);
    identity["clubs"] = clubs;
    identity["friends"] = friends;
    identity["unread"] = json!(unread);
    identity["lastNotice"] = latest;
    identity
}

fn register(db: &mut Db, uid: &str, name: String, handle: String, prefs: &Value) {
    let user = db.users.entry(uid.into()).or_default();
    user.id = uid.into();
    user.created = now();
    user.name = name;
    user.handle = handle;
    if prefs.is_object() && prefs.to_string().len() <= 4096 {
        user.prefs = prefs.clone();
    }
    if let Some(batch) = &mut db.pending {
        batch.transfer = Some(uid.into());
    }
    stats::transfer(db, uid);
    crate::learning::transfer(db, uid);
}

async fn withdraw(
    change: &mut crate::storage::Change<'_>,
    db: &mut Db,
    uid: &str,
) -> Result<(), String> {
    db.revoke(uid);
    crate::play::withdraw(db, uid);
    // Apply resignations before transferring tournament ownership and
    // anonymizing this seat, just as for an ordinary leave command.
    change
        .finish_games(db)
        .await
        .map_err(crate::storage::unavailable)?;
    crate::events::withdraw(db, uid);
    social::remove(db, uid);
    db.users.insert(
        uid.into(),
        User {
            id: uid.into(),
            name: "退会したユーザー".into(),
            deleted: true,
            ..User::default()
        },
    );
    Ok(())
}

fn rotate(db: &mut Db, token: &str, uid: &str) -> String {
    db.users.entry(uid.into()).or_insert_with(|| User {
        id: uid.into(),
        name: "ゲスト".into(),
        created: now(),
        ..Default::default()
    });
    db.sessions
        .retain(|key, s| key != token && s.expires > now());
    let secret = format!("{}{}", id(), id());
    db.sessions.insert(
        digest(&secret),
        Session {
            uid: uid.into(),
            expires: now() + SESSION_MS,
        },
    );
    secret
}

fn session_cookie(secret: &str, https: bool) -> axum::http::HeaderValue {
    let secure = if https || std::env::var("QK_SECURE_COOKIE").as_deref() == Ok("1") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "qk_session={secret}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_MS / 1000,
        secure
    )
    .parse()
    .unwrap()
}

async fn check_owner(
    server: &App,
    token: &str,
    user: &User,
    password: &str,
    new: &str,
) -> Result<String, String> {
    if user.password.is_empty() && !server.auth.as_ref().is_some_and(|s| s.confirmed(token)) {
        return Err("本人確認が必要です。連携済みのアカウントで認証してください。".into());
    }
    credentials(server, password, user.password.clone(), new).await
}

async fn perform(
    server: &App,
    token: &str,
    data: &Value,
) -> Result<(Value, Option<String>), String> {
    let action = field(data, "action");
    // PostgreSQL loads the target account as part of the snapshot.
    let reset = if action == "reset" {
        let new = data["newPassword"].as_str().unwrap_or_default();
        if !(10..=1024).contains(&new.len()) || new.chars().count() < 10 {
            return Err("新しいパスワードは10文字以上、1024バイト以内で設定してください。".into());
        }
        Some((new, mail::verify_reset(server, data)?))
    } else {
        None
    };
    let (snapshot, _) = server.snapshot(token, None, "", data).await?;
    let existing = identify(&snapshot, token);
    if action == "start"
        && let Some(ref uid) = existing
    {
        return Ok((me(&snapshot, uid), None));
    }
    let pwd = data["password"].as_str().unwrap_or_default();
    let (target, old, hash) = match action {
        "register" => {
            if pwd.is_empty() {
                return Err("パスワードを入力してください。".into());
            }
            if existing
                .as_ref()
                .is_some_and(|i| snapshot.users[i].registered())
            {
                return Err("すでに登録済みです。別の登録にはログアウトしてください。".into());
            }
            (
                existing.clone().unwrap_or_else(id),
                None,
                credentials(server, "", String::new(), pwd).await?,
            )
        }
        "login" => {
            let address = email(data)?;
            let account = snapshot.users.values().find(|u| {
                u.registered() && u.email == address && !u.suspended && !u.password.is_empty()
            });
            let hash = account.map_or(DUMMY_HASH, |u| &u.password);
            let verified = credentials(server, pwd, hash.to_owned(), "").await?;
            let u = account.ok_or(BAD_LOGIN)?;
            (u.id.clone(), Some(verified), String::new())
        }
        "change" | "delete" | "unlink" => {
            let uid = existing.as_ref().ok_or(BAD_LOGIN)?;
            crate::registered(&snapshot, uid)?;
            let u = &snapshot.users[uid];
            let new = if action == "change" {
                data["newPassword"].as_str().unwrap_or_default()
            } else {
                ""
            };
            if action == "change" && u.password.is_empty() && new.is_empty() {
                return Err("新しいパスワードを入力してください。".into());
            }
            let hash = check_owner(server, token, u, pwd, new).await?;
            (uid.clone(), Some(u.password.clone()), hash)
        }
        "reset" => {
            let (new, proof) = reset.unwrap();
            let u = proof.user(&snapshot)?;
            (
                u.id.clone(),
                Some(u.password.clone()),
                credentials(server, "", String::new(), new).await?,
            )
        }
        "start" | "logout" => (id(), None, String::new()),
        _ => return Err("操作が不明です。再読み込みしてください。".into()),
    };
    // Verify before loading a potential duplicate, including on PostgreSQL.
    // The write transaction below still checks session validity and uniqueness.
    let address = if matches!(action, "register" | "change") {
        let address = email(data)?;
        let current = (action == "change").then(|| &snapshot.users[&target]);
        let unchanged = current.is_some_and(|u| u.email == address);
        let confirmed = current.is_some_and(|u| u.email_verified);
        let verified = if unchanged && confirmed {
            true
        } else if let Some(sender) = mail::mailer(server) {
            sender.verify(token, &address, data)?;
            true
        } else if unchanged || (ALLOW_UNVERIFIED_EMAIL && !confirmed) {
            false
        } else {
            return Err("メールを確認できません。管理者にお問い合わせください。".into());
        };
        Some((address, verified))
    } else {
        None
    };
    drop(snapshot);
    let mut current = server.db.write().await;
    let mut writer = server.store.writer().await;
    let mut change = writer.begin(&current).await?;
    change.load(token, &target, None, data).await?;
    let before = &change.before;
    if existing != identify(before, token)
        || old.as_ref().is_some_and(|hash| {
            !before.users.get(&target).is_some_and(|u| {
                &u.password == hash
                    && u.registered()
                    && !u.suspended
                    && (action != "reset" || u.email_verified)
                    && (!matches!(action, "login" | "reset")
                        || u.email == field(data, "email").to_ascii_lowercase())
            })
        })
    {
        return Err("認証情報が変わりました。再度ログインしてください。".into());
    }
    let mut db = before.clone();
    let mut uid = target;
    let mut notice = None;
    if let Some((mail, verified)) = address {
        if db.users.values().any(|u| u.id != uid && u.email == mail) {
            return Err("このメールアドレスは使えません。別のアドレスでお試しください。".into());
        }
        if action == "register" {
            let handle = handle(data)?;
            if db.users.values().any(|u| u.handle == handle) {
                return Err("このユーザーIDは使用中です。別のIDを入力してください。".into());
            }
            register(&mut db, &uid, display_name(data)?, handle, &data["prefs"]);
        }
        let user = db.users.get_mut(&uid).unwrap();
        if action == "change" {
            notice = mail::notification(
                &before.users[&uid],
                if user.email != mail {
                    "メールアドレスを変更しました"
                } else {
                    "ログイン情報を更新しました"
                },
            );
        }
        user.email_verified = verified;
        user.email = mail;
        user.password = hash;
    } else if action == "reset" {
        let user = db.users.get_mut(&uid).unwrap();
        user.password = hash;
        notice = mail::notification(user, "パスワードを再設定しました");
    }
    if action == "unlink" {
        let provider = field(data, "provider");
        let u = db.users.get_mut(&uid).unwrap();
        if u.identities.remove(provider).is_none()
            || (u.password.is_empty()
                && !u.identities.keys().any(|name| {
                    server
                        .auth
                        .as_ref()
                        .is_some_and(|s| s.providers.contains_key(name))
                }))
        {
            return Err("他のログイン方法を追加してから解除してください。".into());
        }
        notice = mail::notification(u, "外部アカウントの連携を解除しました");
    }
    if matches!(action, "change" | "unlink" | "reset") {
        db.revoke(&uid);
    }
    if action == "reset" {
        uid = id();
    }
    if action == "delete" {
        notice = mail::notification(&before.users[&uid], "退会が完了しました");
        withdraw(&mut change, &mut db, &uid).await?;
        uid = id();
    }
    let secret = rotate(&mut db, token, &uid);
    let result = me(&db, &uid);
    server.commit(&mut current, change, db, None).await?;
    mail::notify(server, notice);
    Ok((result, Some(secret)))
}
pub async fn session(
    State(server): State<App>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(data): Json<Value>,
) -> Response {
    if !transport::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ip = transport::remote(peer, &headers);
    let allowed = if data["action"] == "start" {
        server.limiter.allow(ip, "start", 240)
    } else {
        server.limiter.allow(ip, "auth", 30)
    };
    let mail_enabled = mail::mailer(&server).is_some();
    let providers = server
        .auth
        .as_ref()
        .map(|s| s.providers.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let confirmed = server
        .auth
        .as_ref()
        .is_some_and(|s| s.confirmed(&cookie(&headers)));
    let reply = if allowed {
        // Once the database commit starts, a cancelled HTTP request must
        // not interrupt the corresponding in-memory update.
        let token = cookie(&headers);
        tokio::spawn(async move { perform(&server, &token, &data).await })
            .await
            .unwrap_or_else(|_| Err("認証を完了できませんでした。再度お試しください。".into()))
    } else {
        Err("試行回数が多すぎます。1分待ってから再度お試しください。".into())
    };
    let mut out = HeaderMap::new();
    out.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    let result: Reply = reply.map(|(user, secret)| {
        if let Some(secret) = secret {
            let https = headers
                .get(header::ORIGIN)
                .is_some_and(|v| v.as_bytes().starts_with(b"https://"));
            out.insert(header::SET_COOKIE, session_cookie(&secret, https));
        }
        user
    });
    let mut reply = transport::response(0, result);
    reply["auth"] = json!({
        "providers": providers,
        "mail": mail_enabled,
        "emailRegistration": mail_enabled || ALLOW_UNVERIFIED_EMAIL,
        "confirmed": confirmed && !out.contains_key(header::SET_COOKIE)
    });
    (out, Json(reply)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Server, storage::Store};

    #[tokio::test]
    async fn missing_login_uses_the_same_password_work_as_a_bad_password() {
        let app = Server::new(Store::Memory, Db::default(), None);
        let password = id();
        let hash = credentials(&app, "", String::new(), &password)
            .await
            .unwrap();
        let real = PasswordHash::new(&hash).unwrap();
        let dummy = PasswordHash::new(DUMMY_HASH).unwrap();
        assert_eq!(dummy.algorithm, real.algorithm);
        assert_eq!(dummy.version, real.version);
        assert_eq!(dummy.params, real.params);
        assert_eq!(dummy.hash.unwrap().len(), real.hash.unwrap().len());
        assert_eq!(
            Argon2::default().verify_password(password.as_bytes(), &dummy),
            Err(argon2::password_hash::Error::Password)
        );
        let address = "member@example.invalid";
        app.db.write().await.users.insert(
            "member".into(),
            User {
                id: "member".into(),
                handle: "member".into(),
                email: address.into(),
                password: hash,
                ..Default::default()
            },
        );
        for email in [address, "unknown@example.invalid"] {
            let data = json!({"action":"login","email":email,"password":"incorrect"});
            // Both paths must wait for the same Argon2 slot. Avoid wall-clock thresholds.
            let slots = app.passwords.available_permits() as u32;
            let permits = app.passwords.acquire_many(slots).await.unwrap();
            let login = perform(&app, "", &data);
            tokio::pin!(login);
            tokio::select! {
                biased;
                _ = &mut login => panic!("login skipped the password worker"),
                _ = std::future::ready(()) => {}
            }
            drop(permits);
            assert_eq!(login.await.unwrap_err(), BAD_LOGIN);
        }
    }

    #[cfg(not(debug_assertions))]
    #[tokio::test]
    async fn registration_requires_mail_in_release_builds() {
        let app = Server::new(Store::Memory, Db::default(), None);
        let data = json!({"action":"register","name":"新規","handle":"user1",
            "email":"guest@example.invalid","password":id()});
        let error = perform(&app, "", &data).await.unwrap_err();
        assert!(error.contains("メールを確認できません"));
        assert!(app.db.read().await.users.is_empty());
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn guest_upgrade_and_revocation() {
        use crate::encounter;
        let app = Server::new(Store::Memory, Db::default(), None);
        let (guest, token) = perform(&app, "", &json!({"action":"start"})).await.unwrap();
        let uid = guest["id"].as_str().unwrap();
        let before = digest(&token.unwrap());
        let password = id();
        let email = "guest@example.invalid";
        let user = json!({"action":"register","name":"新規","handle":"user1","email":email,"password":password});
        {
            let mut db = app.db.write().await;
            encounter(&mut db, uid, "lookup", "23", "23", "/math");
            encounter(&mut db, uid, "play", "47", "47", "/replay/id/1");
            assert_eq!(stats::profile(&db, uid)["count"], 0);
        }
        let (member, member_token) = perform(&app, &before, &user).await.unwrap();
        assert_eq!(member["id"], uid);
        assert_eq!(member["guest"], false);
        let member_token = digest(&member_token.unwrap());
        {
            let db = app.db.read().await;
            assert!(identify(&db, &before).is_none());
            assert_eq!(stats::profile(&db, uid)["count"], 1);
            assert_eq!(stats::profile(&db, uid)["discoveries"], 1);
            assert!(!serde_json::to_string(&*db).unwrap().contains(&password));
        }
        let login = json!({"action":"login","email":email,"password":password});
        let (_, another) = perform(&app, "", &login).await.unwrap();
        perform(
            &app,
            &member_token,
            &json!({"action":"delete","password":password}),
        )
        .await
        .unwrap();
        let db = app.db.read().await;
        assert!(identify(&db, &member_token).is_none());
        assert!(identify(&db, &digest(&another.unwrap())).is_none());
        assert!(db.users[uid].email.is_empty());
        let value = db
            .read(uid, "stats.detail", &json!({"number":"47"}))
            .unwrap();
        assert_eq!(value["first"]["name"], "退会したユーザー");
    }
}

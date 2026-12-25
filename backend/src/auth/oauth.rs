//! Authorization codes, PKCE verifiers and access tokens never enter the store.
use super::*;
use axum::{
    extract::{Path, Query},
    response::Redirect,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::{Client, Url};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(300);
const LOGIN_ERROR: &str = "/#/user/login/auth-error";
const SETTINGS_ERROR: &str = "/#/user/settings/auth-error";

pub struct Provider {
    client: Client,
    name: &'static str,
    authorize_url: Url,
    token_url: String,
    user_url: String,
    issuer: String,
    client_id: String,
    secret: String,
    redirect: String,
    origin: String,
    pending: Mutex<HashMap<String, Attempt>>,
}

#[derive(Deserialize, PartialEq, Copy, Clone)]
#[serde(rename_all = "lowercase")]
enum Action {
    Login,
    Link,
    Confirm,
    Delete,
}

#[derive(Deserialize)]
pub struct Request {
    action: Action,
    #[serde(default)]
    prefs: Value,
    #[serde(default)]
    password: String,
}
impl Request {
    fn allowed(&self, user: &User, provider: &str) -> bool {
        let linked = user.identities.contains_key(provider);
        match self.action {
            Action::Login => !user.registered(),
            Action::Link => user.registered() && !linked,
            Action::Confirm | Action::Delete => user.registered() && linked,
        }
    }
}
struct Attempt {
    started: Instant,
    uid: String,
    state: String,
    nonce: String,
    verifier: String,
    request: Request,
}
#[derive(Deserialize)]
pub struct Callback {
    state: String,
    code: Option<String>,
    error: Option<String>,
}
#[derive(Deserialize)]
struct Claims {
    sub: String,
    nonce: String,
    iat: i64,
    azp: Option<String>,
}

impl Provider {
    pub(super) fn new(
        client: Client,
        name: &'static str,
        client_id: String,
        secret: String,
        origin: &str,
        local: Option<&str>,
    ) -> Self {
        let endpoint = |host: &str, path: &str| format!("{}{path}", local.unwrap_or(host));
        let issuer = local.unwrap_or("https://accounts.google.com").to_owned();
        let (authorize, token_url, user_url) = if name == "google" {
            (
                endpoint(&issuer, "/o/oauth2/v2/auth"),
                endpoint("https://oauth2.googleapis.com", "/token"),
                endpoint("https://www.googleapis.com", "/oauth2/v3/certs"),
            )
        } else {
            (
                endpoint("https://x.com", "/i/oauth2/authorize"),
                endpoint("https://api.x.com", "/2/oauth2/token"),
                endpoint("https://api.x.com", "/2/users/me"),
            )
        };
        Self {
            client,
            name,
            issuer,
            client_id,
            secret,
            authorize_url: Url::parse(&authorize).unwrap(),
            token_url,
            user_url,
            redirect: format!("{origin}/api/auth/{name}/callback"),
            origin: origin.into(),
            pending: Mutex::default(),
        }
    }
    fn authorize(&self, token: String, uid: String, request: Request) -> Reply {
        let attempt = Attempt {
            started: Instant::now(),
            uid,
            state: id(),
            nonce: id(),
            verifier: URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()),
            request,
        };
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&attempt.verifier));
        let mut url = self.authorize_url.clone();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect)
            .append_pair("state", &attempt.state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        if self.name == "google" {
            url.query_pairs_mut()
                .append_pair("scope", "openid email")
                .append_pair("nonce", &attempt.nonce)
                .append_pair("prompt", "select_account");
        } else {
            url.query_pairs_mut()
                .append_pair("scope", "tweet.read users.read");
        }
        let mut pending = self.pending.lock().unwrap();
        pending.retain(|_, a| a.started.elapsed() < TTL);
        if pending.len() >= 1024 {
            return Err("認証が混み合っています。時間をおいてお試しください。".into());
        }
        pending.insert(token, attempt);
        Ok(json!({"url":url.as_str()}))
    }
    fn take(&self, token: &str, state: &str) -> Option<Attempt> {
        let mut pending = self.pending.lock().unwrap();
        if pending.get(token)?.state != state {
            return None;
        }
        pending.remove(token).filter(|a| a.started.elapsed() < TTL)
    }
    async fn exchange(&self, code: &str, attempt: &Attempt) -> Option<String> {
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("redirect_uri", &self.redirect),
            ("code", code),
            ("code_verifier", &attempt.verifier),
        ];
        let mut request = self.client.post(&self.token_url);
        if self.name == "google" {
            form.extend([
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.secret.as_str()),
            ]);
        } else {
            request = request.basic_auth(&self.client_id, Some(&self.secret));
        }
        let tokens: Value = request
            .form(&form)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        if self.name == "x" {
            let profile: Value = self
                .client
                .get(&self.user_url)
                .bearer_auth(tokens["access_token"].as_str()?)
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .json()
                .await
                .ok()?;
            let uid = profile["data"]["id"].as_str()?;
            return (!uid.is_empty() && uid.bytes().all(|b| b.is_ascii_digit()))
                .then(|| uid.to_owned());
        }
        let jwt = tokens["id_token"].as_str()?;
        let kid = decode_header(jwt).ok()?.kid?;
        let keys: JwkSet = self
            .client
            .get(&self.user_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let key = DecodingKey::from_jwk(keys.find(&kid)?).ok()?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_required_spec_claims(&["iss", "aud", "exp", "sub"]);
        if self.issuer == "https://accounts.google.com" {
            validation.set_issuer(&["https://accounts.google.com", "accounts.google.com"]);
        } else {
            validation.set_issuer(&[&self.issuer]);
        }
        validation.set_audience(&[&self.client_id]);
        validation.leeway = 0;
        let claims = decode::<Claims>(jwt, &key, &validation).ok()?.claims;
        let now = chrono::Utc::now().timestamp();
        (claims.nonce == attempt.nonce
            && !claims.sub.is_empty()
            && claims.sub.trim() == claims.sub
            && claims.azp.is_none_or(|azp| azp == self.client_id)
            && (now - 360..=now + 60).contains(&claims.iat))
        .then_some(claims.sub)
    }
}

pub async fn begin(
    State(server): State<App>,
    Path(name): Path<String>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(mut request): Json<Request>,
) -> Response {
    if !transport::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let result = async {
        let provider = server
            .auth
            .as_ref()
            .and_then(|s| s.providers.get(&name))
            .ok_or("このログイン方法は利用できません。別の方法をお試しください。")?;
        if !headers
            .get(header::ORIGIN)
            .is_some_and(|o| o == provider.origin.as_str())
        {
            return Err("認証先が異なります。サイトのURLを確認してください。".into());
        }
        if !server
            .limiter
            .allow(transport::remote(peer, &headers), "auth", 30)
        {
            return Err(TOO_MANY.into());
        }
        let token = cookie(&headers);
        let (db, _) = server.snapshot(&token, None, "", &Value::Null).await?;
        let uid = identify(&db, &token).ok_or(BAD_LOGIN)?;
        let user = &db.users[&uid];
        if !request.allowed(user, &name) {
            return Err("アカウントが変わりました。再読み込みしてください。".into());
        }
        if request.action == Action::Link {
            check_owner(&server, &token, user, &request.password, "").await?;
        }
        request.password = String::new();
        if !request.prefs.is_null()
            && (!request.prefs.is_object() || request.prefs.to_string().len() > 4096)
        {
            return Err("環境設定を読み込めませんでした。設定を確認してください。".into());
        }
        provider.authorize(token, uid, request)
    }
    .await;
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(transport::response(0, result)),
    )
        .into_response()
}

pub async fn callback(
    State(server): State<App>,
    Path(name): Path<String>,
    headers: HeaderMap,
    query: Result<Query<Callback>, axum::extract::rejection::QueryRejection>,
) -> Response {
    let mut response = Redirect::to(LOGIN_ERROR).into_response();
    let out = response.headers_mut();
    out.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    out.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    let token = cookie(&headers);
    let (Some(provider), Ok(Query(query))) = (
        server.auth.as_ref().and_then(|s| s.providers.get(&name)),
        query,
    ) else {
        return response;
    };
    let Some(attempt) = provider.take(&token, &query.state) else {
        return response;
    };
    let action = attempt.request.action;
    if action != Action::Login {
        out.insert(header::LOCATION, SETTINGS_ERROR.parse().unwrap());
    }
    let Some(code) = query
        .code
        .filter(|s| !s.is_empty() && query.error.is_none())
    else {
        return response;
    };
    let Some(subject) = provider.exchange(&code, &attempt).await else {
        return response;
    };
    let secure = provider.origin.starts_with("https://");
    if let Ok(Ok(secret)) =
        tokio::spawn(async move { complete(&server, &token, attempt, name, subject).await }).await
    {
        let dest = match action {
            Action::Link | Action::Confirm => "/#/user/settings",
            _ => "/#/",
        };
        out.insert(header::LOCATION, dest.parse().unwrap());
        out.insert(header::SET_COOKIE, session_cookie(&secret, secure));
    }
    response
}

async fn complete(
    server: &App,
    token: &str,
    attempt: Attempt,
    provider: String,
    subject: String,
) -> Result<String, String> {
    let mut uid = attempt.uid.clone();
    let action = attempt.request.action;
    // Do not publish a real name, email address or provider handle by default.
    let handle = format!("qk{}", &id()[..12]);
    let data = match action {
        Action::Delete => json!({"action":"delete"}),
        _ => json!({"action":"oauth","provider":provider,"sub":subject,"handle":handle}),
    };
    let mut current = server.db.write().await;
    let mut writer = server.store.writer().await;
    let mut change = writer.begin(&current).await?;
    change.load(token, &uid, None, &data).await?;
    let mut db = change.before.clone();
    if identify(&db, token).as_ref() != Some(&uid)
        || !attempt.request.allowed(&db.users[&uid], &provider)
    {
        return Err(BAD_LOGIN.into());
    }
    let owner = db
        .users
        .values()
        .find(|u| u.identities.get(&provider) == Some(&subject));
    let previous = &change.before.users[&uid];
    let mut notice = None;
    match action {
        Action::Login => {
            if let Some(user) = owner {
                if !user.registered() || user.suspended {
                    return Err(BAD_LOGIN.into());
                }
                uid = user.id.clone();
            } else {
                if db.users.values().any(|u| u.handle == handle) {
                    return Err(BAD_LOGIN.into());
                }
                register(
                    &mut db,
                    &uid,
                    handle.clone(),
                    handle,
                    &attempt.request.prefs,
                );
                db.users
                    .get_mut(&uid)
                    .unwrap()
                    .identities
                    .insert(provider, subject);
            }
        }
        Action::Link => {
            if owner.is_some() {
                return Err(BAD_LOGIN.into());
            }
            db.users
                .get_mut(&uid)
                .unwrap()
                .identities
                .insert(provider, subject);
            db.revoke(&uid);
            notice = Some("外部アカウントを連携しました");
        }
        Action::Delete | Action::Confirm => {
            if previous.identities.get(&provider) != Some(&subject) {
                return Err(BAD_LOGIN.into());
            }
            if action == Action::Delete {
                withdraw(&mut change, &mut db, &uid).await?;
                uid = id();
                notice = Some("退会が完了しました");
            }
        }
    }
    let secret = rotate(&mut db, token, &uid);
    let notification =
        notice.and_then(|msg| mail::notification(&change.before.users[&attempt.uid], msg));
    server.commit(&mut current, change, db, None).await?;
    if action == Action::Confirm {
        server.auth.as_ref().unwrap().confirm(digest(&secret));
    }
    mail::notify(server, notification);
    Ok(secret)
}

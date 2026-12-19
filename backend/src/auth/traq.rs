//! traQ OpenID Connect authorization code flow. Only the stable subject
//! identifies an account. Codes, verifiers and tokens never enter the store.
use super::*;
use axum::{extract::Query, response::Redirect};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use image::{ImageReader, Limits, imageops::FilterType};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::{Client, Url};
use std::{
    env,
    sync::Mutex,
    time::{Duration, Instant},
};
use uuid::Uuid;

pub const CALLBACK: &str = "/api/auth/traq/callback";
const TTL: Duration = Duration::from_secs(300);
const LOGIN_ERROR: &str = "/#/user/login/traq-error";
const DELETE_ERROR: &str = "/#/user/settings/traq-error";

pub struct Provider {
    client: Client,
    issuer: String,
    client_id: String,
    secret: String,
    redirect: Url,
    // One in-flight request per qk_session digest, including guest sessions.
    pending: Mutex<HashMap<String, Attempt>>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Action {
    Login,
    Delete,
}

#[derive(Deserialize)]
pub struct Request {
    action: Action,
    #[serde(default)]
    prefs: Value,
}

impl Request {
    fn allowed(&self, user: &User) -> bool {
        match self.action {
            Action::Login => !user.registered(),
            Action::Delete => user.registered() && user.traq_id.is_some(),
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
struct Tokens {
    id_token: String,
}

#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
    preferred_username: String,
    nonce: String,
    iat: i64,
}

impl Provider {
    pub fn configured() -> Option<Self> {
        // Only read traQ settings from the working directory. In particular
        // do not import DATABASE_URL or look in a parent directory.
        let mut file = HashMap::new();
        if let Ok(entries) = dotenvy::from_path_iter(".env") {
            for entry in entries {
                match entry {
                    Ok((key, value)) if key.starts_with("QK_TRAQ_") => {
                        file.insert(key, value);
                    }
                    Ok(_) => {}
                    Err(_) => eprintln!("Could not parse a line in .env"),
                }
            }
        }
        let setting = |name: &str| {
            env::var(name)
                .ok()
                .or_else(|| file.get(name).cloned())
                .unwrap_or_default()
        };
        let client_id = setting("QK_TRAQ_CLIENT_ID");
        let secret = setting("QK_TRAQ_CLIENT_SECRET");
        let uri = setting("QK_TRAQ_REDIRECT_URI");
        if client_id.is_empty() && secret.is_empty() {
            return None;
        }
        let redirect = Url::parse(&uri).ok().filter(|url| {
            (url.scheme() == "https"
                || url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
                && url.path() == CALLBACK
                && url.query().is_none()
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none()
        });
        let Some(redirect) =
            redirect.filter(|_| !client_id.trim().is_empty() && !secret.trim().is_empty())
        else {
            eprintln!(
                "traQ login disabled: check QK_TRAQ_CLIENT_ID, QK_TRAQ_CLIENT_SECRET and QK_TRAQ_REDIRECT_URI"
            );
            return None;
        };
        let issuer = "https://q.trap.jp".to_owned();
        #[cfg(all(feature = "test-traq", debug_assertions))]
        let issuer = match env::var("QK_TEST_TRAQ_PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
        {
            Some(port) if redirect.host_str() == Some("127.0.0.1") => {
                format!("http://127.0.0.1:{port}")
            }
            _ => issuer,
        };
        Some(Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(10))
                .build()
                .ok()?,
            issuer,
            client_id,
            secret,
            redirect,
            pending: Mutex::default(),
        })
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
        let mut url = Url::parse(&format!("{}/api/v3/oauth2/authorize", self.issuer)).unwrap();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("scope", "openid")
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", self.redirect.as_str())
            .append_pair("state", &attempt.state)
            .append_pair("nonce", &attempt.nonce)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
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

    async fn exchange(&self, code: &str, attempt: &Attempt) -> Option<Claims> {
        let tokens: Tokens = self
            .client
            .post(format!("{}/api/v3/oauth2/token", self.issuer))
            .form(&[
                ("grant_type", "authorization_code"),
                ("client_id", &self.client_id),
                ("client_secret", &self.secret),
                ("redirect_uri", self.redirect.as_str()),
                ("code", code),
                ("code_verifier", &attempt.verifier),
            ])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let header = decode_header(&tokens.id_token).ok()?;
        let kid = header.kid?;
        let keys: JwkSet = self
            .client
            .get(format!("{}/api/v3/jwks", self.issuer))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let key = DecodingKey::from_jwk(keys.find(&kid)?).ok()?;
        let mut validation = Validation::new(Algorithm::ES256);
        validation.set_required_spec_claims(&["iss", "aud", "exp", "sub"]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.client_id]);
        validation.leeway = 0;
        let claims = decode::<Claims>(&tokens.id_token, &key, &validation)
            .ok()?
            .claims;
        let now = chrono::Utc::now().timestamp();
        (claims.nonce == attempt.nonce
            && !claims.sub.is_nil()
            && (now - 360..=now + 60).contains(&claims.iat))
        .then_some(claims)
    }

    async fn icon(&self, username: &str) -> Option<String> {
        const MAX_BYTES: usize = 2 * 1024 * 1024;
        if matches!(username, "" | "." | "..") {
            return None;
        }
        let mut url = Url::parse(&format!("{}/api/v3/public/icon", self.issuer)).ok()?;
        url.path_segments_mut().ok()?.push(username);
        let mut response = self
            .client
            .get(url)
            .timeout(Duration::from_secs(3))
            .send()
            .await
            .ok()?;
        if response.status() != StatusCode::OK
            || response
                .content_length()
                .is_some_and(|n| n > MAX_BYTES as u64)
        {
            return None;
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if bytes.len() + chunk.len() > MAX_BYTES {
                return None;
            }
            bytes.extend_from_slice(&chunk);
        }
        tokio::task::spawn_blocking(move || decode_icon(&bytes))
            .await
            .ok()?
    }
}

fn decode_icon(bytes: &[u8]) -> Option<String> {
    use social::ICON_SIZE;
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    // Keep only the centered square of the first frame, like a profile upload.
    let image = reader.decode().ok()?;
    let (w, h) = (image.width(), image.height());
    let side = w.min(h);
    let square = image.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    let pixels = square
        .resize_exact(ICON_SIZE, ICON_SIZE, FilterType::Triangle)
        .into_rgba8();
    social::encode_icon(&pixels).ok()
}

pub async fn begin(
    State(server): State<App>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(request): Json<Request>,
) -> Response {
    if !transport::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let result = async {
        let provider = server
            .traq
            .as_ref()
            .ok_or("traQでの認証は現在利用できません。時間をおいてお試しください。")?;
        if !headers.get(header::ORIGIN).is_some_and(|origin| {
            origin == provider.redirect.origin().ascii_serialization().as_str()
        }) {
            return Err(
                "traQの認証先とサイトのURLが異なります。管理者にお問い合わせください。".into(),
            );
        }
        if !server
            .limiter
            .allow(transport::remote(peer, &headers), "auth", 30)
        {
            return Err("試行回数が多すぎます。1分待ってから再度お試しください。".into());
        }
        let token = cookie(&headers);
        let (db, _) = server.snapshot(&token, None, "", &Value::Null).await?;
        let uid =
            identify(&db, &token).ok_or("セッションが切れました。再読み込みしてください。")?;
        if !request.allowed(&db.users[&uid]) {
            return Err("アカウントが変わりました。再読み込みしてください。".into());
        }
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
    headers: HeaderMap,
    query: Result<Query<Callback>, axum::extract::rejection::QueryRejection>,
) -> Response {
    let mut response = Redirect::to(LOGIN_ERROR).into_response();
    let out = response.headers_mut();
    out.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    out.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    let token = cookie(&headers);
    let (Some(provider), Ok(Query(query))) = (&server.traq, query) else {
        return response;
    };
    let Some(attempt) = provider.take(&token, &query.state) else {
        return response;
    };
    if attempt.request.action == Action::Delete {
        out.insert(header::LOCATION, DELETE_ERROR.parse().unwrap());
    }
    let Some(code) = query
        .code
        .filter(|s| !s.is_empty() && query.error.is_none())
    else {
        return response;
    };
    let Some(claims) = provider.exchange(&code, &attempt).await else {
        return response;
    };
    let secure = provider.redirect.scheme() == "https";
    if let Ok(Ok(secret)) =
        tokio::spawn(async move { complete(&server, &token, attempt, claims).await }).await
    {
        out.insert(header::LOCATION, "/#/".parse().unwrap());
        out.insert(header::SET_COOKIE, session_cookie(&secret, secure));
    }
    response
}

async fn complete(
    server: &App,
    token: &str,
    attempt: Attempt,
    claims: Claims,
) -> Result<String, String> {
    let subject = claims.sub.to_string();
    let mut uid = attempt.uid;
    let delete = attempt.request.action == Action::Delete;
    let profile = json!({"name":claims.preferred_username, "handle":claims.preferred_username});
    let preferred = handle(&profile).unwrap_or_default();
    let data = if delete {
        json!({"action":"delete"})
    } else {
        json!({"action":"traq", "sub":subject, "handle":preferred})
    };
    // Avoid network I/O under the write lock. The transaction below checks
    // the subject again, so concurrent logins cannot overwrite an existing icon.
    let icon = if !delete
        && let Some(provider) = &server.traq
        && matches!(server.has_traq_account(&subject).await, Ok(false))
    {
        provider.icon(&claims.preferred_username).await
    } else {
        None
    };
    let mut current = server.db.write().await;
    let mut writer = server.store.writer().await;
    let mut change = writer.begin(&current).await?;
    change.load(token, &uid, None, &data).await?;
    let mut db = change.before.clone();
    if identify(&db, token).as_ref() != Some(&uid) || !attempt.request.allowed(&db.users[&uid]) {
        return Err(BAD_LOGIN.into());
    }
    if delete {
        if db.users[&uid].traq_id.as_ref() != Some(&subject) {
            return Err(BAD_LOGIN.into());
        }
        withdraw(&mut change, &mut db, &uid).await?;
        uid = id();
    } else if let Some(user) = db
        .users
        .values()
        .find(|u| u.traq_id.as_ref() == Some(&subject))
    {
        if !user.registered() || user.suspended {
            return Err(BAD_LOGIN.into());
        }
        uid = user.id.clone();
    } else {
        let handle = if preferred.is_empty() || db.users.values().any(|u| u.handle == preferred) {
            format!("qk{}", &id()[..12])
        } else {
            preferred
        };
        let name = display_name(&profile).unwrap_or_else(|_| handle.clone());
        register(&mut db, &uid, name, handle, &attempt.request.prefs);
        let user = db.users.get_mut(&uid).unwrap();
        user.traq_id = Some(subject);
        user.set_icon(icon);
    }
    let secret = rotate(&mut db, token, &uid);
    server.commit(&mut current, change, db, None).await?;
    Ok(secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use image::{Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};

    #[test]
    fn animated_icon_uses_the_first_frame() {
        let mut gif = Vec::new();
        let frames = [Rgba([255, 0, 0, 255]), Rgba([0, 0, 255, 255])]
            .map(|color| Frame::new(RgbaImage::from_pixel(2, 2, color)));
        GifEncoder::new(&mut gif).encode_frames(frames).unwrap();

        let png = STANDARD.decode(decode_icon(&gif).unwrap()).unwrap();
        let icon = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(icon.dimensions(), (128, 128));
        assert!(icon.pixels().all(|p| p.0 == [255, 0, 0, 255]));
    }

    #[test]
    fn invalid_or_oversized_icons_are_skipped() {
        assert!(decode_icon(b"not an image").is_none());
        let mut png = std::io::Cursor::new(Vec::new());
        RgbaImage::new(1025, 1)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        assert!(decode_icon(png.get_ref()).is_none());
    }
}

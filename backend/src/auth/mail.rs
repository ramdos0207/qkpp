//! Address verification binds the code to the browser, password resets to the account.
//! Keep only digests, with a short lifetime and bounded attempts per issue.
use super::*;
use rand::Rng;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const INVALID: &str = "確認コードが無効か期限切れです。コードを確認するか、再送してください。";
const TTL: Duration = Duration::from_secs(600);
const MAX_CODES: usize = 4096;

struct Code {
    issued: Instant,
    hash: String,
    remaining: u8,
    reset_binding: Option<String>,
}

pub struct Mailer {
    client: reqwest::Client,
    key: String,
    from: String,
    url: String,
    codes: Mutex<HashMap<String, Code>>,
}

pub(super) fn mailer(server: &App) -> Option<&Mailer> {
    server.auth.as_ref()?.mail.as_ref()
}

impl Mailer {
    pub(super) fn new(
        client: reqwest::Client,
        key: String,
        from: String,
        local: Option<&str>,
    ) -> Self {
        Self {
            client,
            key,
            from,
            url: format!("{}/emails", local.unwrap_or("https://api.resend.com")),
            codes: Mutex::default(),
        }
    }
    async fn send(&self, to: &str, subject: &str, text: &str) -> Result<(), String> {
        let body = json!({
            "from": self.from,
            "to": [to],
            "subject": format!("【QK++】{subject}"),
            "text": text,
        });
        let result = self
            .client
            .post(&self.url)
            .bearer_auth(&self.key)
            .json(&body)
            .send()
            .await;
        if !result.is_ok_and(|r| r.status().is_success()) {
            eprintln!("Resend delivery failed");
            return Err("メールを送信できませんでした。時間をおいて再送してください。".into());
        }
        Ok(())
    }
    fn issue(&self, key: String, reset_binding: Option<String>) -> Result<String, String> {
        let mut codes = self.codes.lock().unwrap();
        codes.retain(|_, entry| entry.issued.elapsed() < TTL);
        if codes.len() >= MAX_CODES {
            return Err(TOO_MANY.into());
        }
        let code = format!("{:08}", rand::thread_rng().gen_range(0..100_000_000u32));
        codes.insert(
            key,
            Code {
                issued: Instant::now(),
                hash: digest(&code),
                remaining: 5,
                reset_binding,
            },
        );
        Ok(code)
    }
    fn consume(&self, key: &str, input: &str) -> Result<Code, String> {
        let hash = digest(input);
        let mut codes = self.codes.lock().unwrap();
        let entry = codes.get_mut(key).ok_or(INVALID)?;
        if entry.issued.elapsed() < TTL && entry.hash == hash {
            return Ok(codes.remove(key).unwrap());
        }
        entry.remaining -= 1;
        if entry.remaining == 0 {
            codes.remove(key);
        }
        Err(INVALID.into())
    }
    pub(super) fn verify(&self, token: &str, address: &str, data: &Value) -> Result<(), String> {
        self.consume(&verify_key(token, address), field(data, "code"))
            .map(|_| ())
    }
}

fn verify_key(token: &str, address: &str) -> String {
    digest(&format!("verify:{token}:{address}"))
}
fn reset_key(address: &str) -> String {
    digest(&format!("reset:{address}"))
}
fn reset_binding(user: &User) -> String {
    digest(&format!(
        "reset:{}:{}:{}",
        user.id, user.password, user.email
    ))
}
fn eligible<'a>(db: &'a Db, address: &str) -> Option<&'a User> {
    db.users.values().find(|u| {
        u.registered()
            && !u.suspended
            && u.email_verified
            && u.email == address
            && !u.password.is_empty()
    })
}
// Check the code before querying an account. A subsequent account or password
// change must still invalidate a code issued to the previous credentials.
pub(super) struct ResetProof {
    address: String,
    binding: String,
}
impl ResetProof {
    pub(super) fn user<'a>(&self, db: &'a Db) -> Result<&'a User, String> {
        eligible(db, &self.address)
            .filter(|user| reset_binding(user) == self.binding)
            .ok_or_else(|| INVALID.into())
    }
}
pub(super) fn verify_reset(server: &App, data: &Value) -> Result<ResetProof, String> {
    let address = email(data)?;
    let binding = mailer(server)
        .ok_or(INVALID)?
        .consume(&reset_key(&address), field(data, "code"))?
        .reset_binding
        .ok_or(INVALID)?;
    Ok(ResetProof { address, binding })
}

fn body(code: &str, subject: &str) -> String {
    format!(
        "QK++ の{subject}用の確認コードです。\n\n{code}\n\n10分以内に元の画面で入力してください。コードを他の人に渡さないでください。\n心当たりがない場合はこのメールを破棄してください。"
    )
}

async fn send_reset(server: App, address: String) {
    let request = json!({"action":"reset", "email":address});
    let Ok((db, _)) = server.snapshot("", None, "", &request).await else {
        return;
    };
    let Some(user) = eligible(&db, &address) else {
        return;
    };
    let mail = mailer(&server).unwrap();
    let Ok(code) = mail.issue(reset_key(&address), Some(reset_binding(user))) else {
        return;
    };
    drop(db);
    let _ = mail
        .send(
            &address,
            "パスワード再設定",
            &body(&code, "パスワード再設定"),
        )
        .await;
}
async fn issue(server: &App, token: &str, data: &Value, peer: std::net::IpAddr) -> Reply {
    let mail =
        mailer(server).ok_or("メール送信が設定されていません。管理者にお問い合わせください。")?;
    let address = email(data)?;
    let action = field(data, "action");
    if !server.limiter.allow(peer, "send", 10)
        || !server.limiter.allow(digest(&address), "recipient", 3)
    {
        return Err(TOO_MANY.into());
    }
    server
        .identify(token)
        .await
        .ok_or("セッションが切れました。再読み込みしてください。")?;
    match action {
        "verify" => {
            let code = mail.issue(verify_key(token, &address), None)?;
            mail.send(
                &address,
                "メールアドレスの確認",
                &body(&code, "メールアドレス確認"),
            )
            .await?;
        }
        "reset" => {
            // Neither lookup nor code capacity may affect the HTTP response.
            tokio::spawn(send_reset(server.clone(), address));
        }
        _ => return Err("操作が不明です。再読み込みしてください。".into()),
    }
    Ok(json!({}))
}

pub async fn request(
    State(server): State<App>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(data): Json<Value>,
) -> Response {
    if !transport::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let result = issue(
        &server,
        &cookie(&headers),
        &data,
        transport::remote(peer, &headers),
    )
    .await;
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(transport::response(0, result)),
    )
        .into_response()
}

pub(super) fn notification(user: &User, msg: &'static str) -> Option<(String, &'static str)> {
    user.email_verified.then(|| (user.email.clone(), msg))
}
pub(super) fn notify(server: &App, notice: Option<(String, &'static str)>) {
    if let Some((address, msg)) = notice
        && mailer(server).is_some()
    {
        let app = server.clone();
        tokio::spawn(async move {
            let _ = mailer(&app)
                .unwrap()
                .send(
                    &address,
                    msg,
                    &format!("QK++ で{msg}。\n心当たりがない場合は管理者にお問い合わせください。"),
                )
                .await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Server, storage::Store};

    fn test_server() -> App {
        let mut services = Services::default();
        services.mail = Some(Mailer::new(
            reqwest::Client::new(),
            String::new(),
            String::new(),
            Some("http://127.0.0.1:0"),
        ));
        let mut db = Db::default();
        db.users.insert(
            "member".into(),
            User {
                id: "member".into(),
                handle: "member".into(),
                email: "member@example.invalid".into(),
                email_verified: true,
                password: id(),
                ..Default::default()
            },
        );
        db.sessions.insert(
            "session".into(),
            Session {
                uid: "member".into(),
                expires: now() + SESSION_MS,
            },
        );
        Server::new(Store::Memory, db, Some(services))
    }

    #[tokio::test]
    async fn full_code_store_does_not_disclose_reset_eligibility() {
        let app = test_server();
        let mail = mailer(&app).unwrap();
        mail.codes.lock().unwrap().extend((0..MAX_CODES).map(|i| {
            (
                i.to_string(),
                Code {
                    issued: Instant::now(),
                    hash: String::new(),
                    remaining: 5,
                    reset_binding: None,
                },
            )
        }));
        assert!(mail.issue("extra".into(), None).is_err());
        let peer = std::net::Ipv4Addr::LOCALHOST.into();
        for address in ["member@example.invalid", "unknown@example.invalid"] {
            let request = json!({"action":"reset", "email": address});
            assert_eq!(
                issue(&app, "session", &request, peer).await.unwrap(),
                json!({})
            );
            assert!(issue(&app, "expired", &request, peer).await.is_err());
        }
        tokio::task::yield_now().await;
        assert_eq!(mail.codes.lock().unwrap().len(), MAX_CODES);
    }

    #[tokio::test]
    async fn reset_code_requires_the_original_account_and_password() {
        let app = test_server();
        let mut db = app.db.write().await;
        let address = "member@example.invalid";
        let binding = reset_binding(&db.users["member"]);
        let code = mailer(&app)
            .unwrap()
            .issue(reset_key(address), Some(binding))
            .unwrap();
        let data = json!({"email":address,"code":code});
        let proof = verify_reset(&app, &data).unwrap();
        assert!(verify_reset(&app, &data).is_err());
        assert!(proof.user(&db).is_ok());
        db.users.get_mut("member").unwrap().password = id();
        assert!(proof.user(&db).is_err());
    }

    #[test]
    fn codes_expire_are_single_use_and_stop_after_five_mistakes() {
        let mail = Mailer::new(reqwest::Client::new(), String::new(), String::new(), None);
        let email = "player@example.invalid";
        let key = verify_key("cookie", email);
        let code = mail.issue(key.clone(), None).unwrap();
        let data = json!({"code":code});
        assert!(mail.verify("other", email, &data).is_err());
        assert!(
            mail.verify("cookie", "other@example.invalid", &data)
                .is_err()
        );
        assert!(mail.verify("cookie", email, &data).is_ok());
        assert!(mail.verify("cookie", email, &data).is_err());
        let second = mail.issue(key.clone(), None).unwrap();
        for _ in 0..5 {
            assert!(mail.consume(&key, "wrong").is_err());
        }
        assert!(mail.consume(&key, &second).is_err());
        let expired = mail.issue(key.clone(), None).unwrap();
        mail.codes.lock().unwrap().get_mut(&key).unwrap().issued -= TTL;
        assert!(mail.consume(&key, &expired).is_err());
    }
}

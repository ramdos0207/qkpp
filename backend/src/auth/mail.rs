//! Verification is completed by entering a code in the requesting browser.
//! Keep only digests, with a short lifetime and bounded attempts per issue.
use super::*;
use rand::Rng;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const INVALID: &str = "確認コードが無効か期限切れです。コードを確認するか、再送してください。";
const TTL: Duration = Duration::from_secs(600);

struct Code {
    issued: Instant,
    hash: String,
    remaining: u8,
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
    fn issue(&self, key: String) -> Result<String, String> {
        let mut codes = self.codes.lock().unwrap();
        codes.retain(|_, entry| entry.issued.elapsed() < TTL);
        if codes.len() >= 4096 {
            return Err(TOO_MANY.into());
        }
        let code = format!("{:08}", rand::thread_rng().gen_range(0..100_000_000u32));
        codes.insert(
            key,
            Code {
                issued: Instant::now(),
                hash: digest(&code),
                remaining: 5,
            },
        );
        Ok(code)
    }
    fn consume(&self, key: &str, input: &str) -> Result<(), String> {
        let mut codes = self.codes.lock().unwrap();
        let entry = codes.get_mut(key).ok_or(INVALID)?;
        let valid = entry.issued.elapsed() < TTL && entry.hash == digest(input);
        entry.remaining -= 1;
        if valid || entry.remaining == 0 {
            codes.remove(key);
        }
        valid.then_some(()).ok_or_else(|| INVALID.into())
    }
    pub(super) fn verify(&self, token: &str, address: &str, data: &Value) -> Result<(), String> {
        self.consume(&verify_key(token, address), field(data, "code"))
    }
}

fn verify_key(token: &str, address: &str) -> String {
    digest(&format!("verify:{token}:{address}"))
}
fn reset_key(user: &User) -> String {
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
pub(super) fn reset<'a>(server: &App, db: &'a Db, data: &Value) -> Result<&'a User, String> {
    let user = eligible(db, &email(data)?).ok_or(INVALID)?;
    mailer(server)
        .ok_or(INVALID)?
        .consume(&reset_key(user), field(data, "code"))?;
    Ok(user)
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
    let (db, _) = server.snapshot(token, None, "", data).await?;
    identify(&db, token).ok_or("セッションが切れました。再読み込みしてください。")?;
    let body = |code: &str, subject: &str| {
        format!(
            "QK++ の{subject}用の確認コードです。\n\n{code}\n\n10分以内に元の画面で入力してください。コードを他の人に渡さないでください。\n心当たりがない場合はこのメールを破棄してください。"
        )
    };
    match action {
        "verify" => {
            let code = mail.issue(verify_key(token, &address))?;
            mail.send(
                &address,
                "メールアドレスの確認",
                &body(&code, "メールアドレス確認"),
            )
            .await?;
        }
        "reset" => {
            // Do not wait for the provider or expose whether an account exists.
            if let Some(user) = eligible(&db, &address) {
                let code = mail.issue(reset_key(user))?;
                let text = body(&code, "パスワード再設定");
                let app = server.clone();
                tokio::spawn(async move {
                    let _ = mailer(&app)
                        .unwrap()
                        .send(&address, "パスワード再設定", &text)
                        .await;
                });
            }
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

    #[test]
    fn codes_expire_are_single_use_and_stop_after_five_mistakes() {
        let mail = Mailer::new(reqwest::Client::new(), String::new(), String::new(), None);
        let email = "player@example.invalid";
        let key = verify_key("cookie", email);
        let code = mail.issue(key.clone()).unwrap();
        let data = json!({"code":code});
        assert!(mail.verify("other", email, &data).is_err());
        assert!(
            mail.verify("cookie", "other@example.invalid", &data)
                .is_err()
        );
        assert!(mail.verify("cookie", email, &data).is_ok());
        assert!(mail.verify("cookie", email, &data).is_err());
        let second = mail.issue(key.clone()).unwrap();
        for _ in 0..5 {
            assert!(mail.consume(&key, "wrong").is_err());
        }
        assert!(mail.consume(&key, &second).is_err());
        let expired = mail.issue(key.clone()).unwrap();
        mail.codes.lock().unwrap().get_mut(&key).unwrap().issued -= TTL;
        assert!(mail.consume(&key, &expired).is_err());
    }
}

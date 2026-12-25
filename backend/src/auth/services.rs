//! Only authentication settings are loaded from the working directory's .env.
//! Never let a local .env select a database or a test endpoint.
use super::{mail::Mailer, oauth::Provider};
use reqwest::{Client, Url};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    sync::Mutex,
    time::{Duration, Instant},
};

#[cfg_attr(test, derive(Default))]
pub struct Services {
    pub(super) providers: BTreeMap<String, Provider>,
    pub(super) mail: Option<Mailer>,
    confirmed: Mutex<HashMap<String, Instant>>,
}

impl Services {
    pub fn configured() -> Result<Option<Self>, String> {
        let mut file = HashMap::new();
        if let Ok(entries) = dotenvy::from_path_iter(".env") {
            for entry in entries {
                let (key, value) = entry.map_err(|_| "Invalid .env entry")?;
                file.insert(key, value);
            }
        }
        let setting = |name: &str| {
            env::var(name)
                .ok()
                .or_else(|| file.get(name).cloned())
                .unwrap_or_default()
        };
        let origin = setting("QK_ORIGIN");
        let client = Client::builder()
            .user_agent(concat!("QK++/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| "Cannot initialize authentication client")?;
        let local: Option<String> = None;
        #[cfg(all(feature = "test-auth", debug_assertions))]
        let local = env::var("QK_TEST_AUTH_PORT")
            .ok()
            .and_then(|port| port.parse::<u16>().ok())
            .filter(|_| origin.starts_with("http://127.0.0.1:"))
            .map(|port| format!("http://127.0.0.1:{port}"))
            .or(local);
        let mut providers = BTreeMap::new();
        for name in ["google", "x"] {
            let prefix = format!("QK_{}", name.to_ascii_uppercase());
            let id = setting(&format!("{prefix}_CLIENT_ID"));
            let secret = setting(&format!("{prefix}_CLIENT_SECRET"));
            if id.is_empty() && secret.is_empty() {
                continue;
            }
            if id.trim().is_empty() || secret.trim().is_empty() {
                return Err(format!("Incomplete {prefix} credentials"));
            }
            if !Url::parse(&origin).is_ok_and(|url| {
                url.origin().ascii_serialization() == origin
                    && (url.scheme() == "https"
                        || url.scheme() == "http"
                            && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
            }) {
                return Err(
                    "Set QK_ORIGIN to the public HTTPS origin without a trailing slash".into(),
                );
            }
            providers.insert(
                name.into(),
                Provider::new(client.clone(), name, id, secret, &origin, local.as_deref()),
            );
        }
        let key = setting("QK_RESEND_API_KEY");
        let from = setting("QK_MAIL_FROM");
        let mail = if key.is_empty() && from.is_empty() {
            None
        } else if key.trim().is_empty() || from.trim().is_empty() {
            return Err("Configure both QK_RESEND_API_KEY and QK_MAIL_FROM".into());
        } else {
            Some(Mailer::new(client, key, from, local.as_deref()))
        };
        Ok((mail.is_some() || !providers.is_empty()).then(|| Self {
            providers,
            mail,
            confirmed: Mutex::default(),
        }))
    }

    pub(super) fn confirm(&self, session: String) {
        let mut proofs = self.confirmed.lock().unwrap();
        proofs.retain(|_, time| time.elapsed().as_secs() < 300);
        proofs.insert(session, Instant::now());
    }
    pub(super) fn confirmed(&self, session: &str) -> bool {
        self.confirmed
            .lock()
            .unwrap()
            .get(session)
            .is_some_and(|time| time.elapsed().as_secs() < 300)
    }
}

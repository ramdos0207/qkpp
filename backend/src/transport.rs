use crate::{App, Reply, auth, compute, storage::Store};
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

pub fn router(state: App) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({"ok":true})) }))
        .route("/api/session", post(auth::session))
        .route("/api/icons/{uid}/{version}", get(icon))
        .route("/api/mail", post(auth::mail::request))
        .route("/api/auth/{provider}", post(auth::oauth::begin))
        .route("/api/auth/{provider}/callback", get(auth::oauth::callback))
        .route("/api/ws", get(upgrade))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(state)
}

#[derive(Default)]
pub struct Limiter(Mutex<RequestWindows>);
type RequestWindows = HashMap<(String, &'static str), (Instant, usize)>;
impl Limiter {
    pub fn allow(&self, who: impl ToString, kind: &'static str, limit: usize) -> bool {
        self.record(who, kind) <= limit
    }
    fn record(&self, who: impl ToString, kind: &'static str) -> usize {
        let mut map = self.0.lock().unwrap();
        if map.len() > 2048 {
            map.retain(|_, v| v.0.elapsed().as_secs() < 60);
        }
        let entry = map
            .entry((who.to_string(), kind))
            .or_insert((Instant::now(), 0));
        if entry.0.elapsed().as_secs() >= 60 {
            *entry = (Instant::now(), 0)
        }
        entry.1 += 1;
        entry.1
    }

    fn room_attempt(&self, uid: &str, ip: IpAddr) -> Result<usize, String> {
        let count = self.record(uid, "room-user");
        if count > 10 || !self.allow(ip, "room-ip", 60) {
            return Err(ROOM_RATE_ERROR.into());
        }
        Ok(count)
    }
}
const ROOM_RATE_ERROR: &str = "部屋の作成回数が上限に達しました。1分待ってからお試しください。";
pub fn remote(peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    if std::env::var("QK_BEHIND_PROXY").as_deref() == Ok("1")
        && let Some(ip) = headers
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok()?.parse().ok())
    {
        return ip;
    }
    peer.ip()
}
pub fn allowed(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    if let Ok(required) = std::env::var("QK_ORIGIN")
        && !required.is_empty()
    {
        return origin == required;
    }
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    origin == format!("https://{host}") || origin == format!("http://{host}")
}
pub fn response(id: u64, result: Reply) -> Value {
    match result {
        Ok(data) => json!({"id":id,"ok":true,"data":data}),
        Err(error) => json!({"id":id,"ok":false,"error":error}),
    }
}

async fn icon(
    State(state): State<App>,
    Path((uid, version)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if !allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if state.session(&auth::cookie(&headers)).await.is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state.icon(&uid, &version).await {
        Ok(Some(bytes)) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "private, max-age=300"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (
                    header::HeaderName::from_static("cross-origin-resource-policy"),
                    "same-origin",
                ),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(err) => {
            crate::storage::unavailable(err);
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

// Account-wide revocation and individual token rotation are rare. Ordinary
// game broadcasts must not issue one SQL query per open socket.
pub(crate) type Revocation = (Option<String>, Vec<String>);
async fn upgrade(
    State(state): State<App>,
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if !allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ip = remote(peer, &headers);
    if !state.limiter.allow(ip, "connect", 240) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let token = auth::cookie(&headers);
    let revocations = state.revocations.subscribe();
    let Some(session) = state.session(&token).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    ws.max_message_size(192 * 1024)
        .max_frame_size(192 * 1024)
        .on_upgrade(move |socket| run(state, socket, session, token, ip, revocations))
}

#[derive(Deserialize)]
struct Request {
    id: u64,
    op: String,
    #[serde(default)]
    data: Value,
}

// A tab can have a board and independent analyses open at once. Slots are
// local to this socket, including when two tabs share a session cookie.
type Trials = HashMap<u32, qk_engine::Trial>;

async fn trial(
    trials: &mut Trials,
    op: &str,
    mut data: Value,
    slot: Option<compute::Permit>,
) -> Reply {
    let id = data["slot"]
        .as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .ok_or("試し対局の番号を確認してください。")?;
    if op == "trial.close" {
        trials.remove(&id);
        return Ok(json!(true));
    }
    if trials.len() >= 4 && !trials.contains_key(&id) {
        return Err("試し対局を閉じてから新しい卓を開いてください。".into());
    }
    let command = data["command"].take();
    let permit = slot.expect("trial.run requires a compute permit");
    let mut table = trials.remove(&id).unwrap_or_default();
    let (table, reply) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let reply = table.execute(command);
        (table, reply)
    })
    .await
    .map_err(|_| "試し対局を続けられません。配り直してください。")?;
    // A rejected move leaves the last confirmed position available.
    if table.active() {
        trials.insert(id, table);
    }
    reply
}

async fn dispatch(
    server: &App,
    uid: &str,
    token: &str,
    ip: IpAddr,
    request: Request,
    trials: &mut Trials,
) -> Value {
    use compute::Kind;
    let id = request.id;
    let kind = match request.op.as_str() {
        op if op.starts_with("stats.") && matches!(server.store, Store::Postgres(_)) => {
            Some(Kind::Aggregate)
        }
        "trial.run" | "play.review" | "play.estimates" | "play.decisions" | "stats.book"
        | "stats.detail" | "stats.history" | "stats.leaders" | "stats.numbers"
        | "stats.replies" | "learn.verify" | "learn.move" => Some(Kind::Compute),
        _ => None,
    };
    // Only admission failures carry this code. A trial can safely resend
    // the identical command because no snapshot or trial has been touched.
    let slot = if let Some(kind) = kind {
        let Some(slot) = server.compute.acquire(uid, kind).await else {
            return json!({"id":id, "ok":false, "code":"compute_busy",
                "error":"計算が混み合っています。少し待ってからもう一度お試しください。"});
        };
        Some(slot)
    } else {
        None
    };
    response(
        id,
        process(server, uid, token, ip, request, trials, slot).await,
    )
}

async fn process(
    server: &App,
    uid: &str,
    token: &str,
    ip: IpAddr,
    request: Request,
    trials: &mut Trials,
    slot: Option<compute::Permit>,
) -> Reply {
    if request.op.len() > 64 {
        return Err("操作を確認できません。再読み込みしてください。".into());
    }
    let Request { op, mut data, .. } = request;
    if matches!(op.as_str(), "admin.seed" | "admin.seedStatus") {
        return crate::play::seed::request(server, uid, token, &op).await;
    }
    if op == "users.edit" && !data["iconRgba"].is_null() && !server.limiter.allow(uid, "icon", 15) {
        return Err(
            "アイコン画像の変更回数が上限に達しました。1分待ってからお試しください。".into(),
        );
    }
    if op == "rules.build" {
        if server.identify(token).await.as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        if !server.limiter.allow(ip, "build", 90) || !server.limiter.allow(uid, "author", 45) {
            return Err("ビルドの間隔を空けてください。".into());
        }
        let _permit = server
            .compiler
            .try_acquire()
            .map_err(|_| "ビルドが混み合っています。少し待ってからお試しください。")?;
        let build = crate::compiler::compile(data).await?;
        let mut current = server.db.write().await;
        let mut writer = server.store.writer().await;
        let mut change = writer.begin(&current).await?;
        change.load(token, uid, Some(&op), &Value::Null).await?;
        return Ok(json!({"buildId": current.builds.insert(uid, build)}));
    }
    // Writes load their inputs once, after taking the writer lock. A read
    // snapshot can outlive that lock and never triggers a broadcast.
    if !matches!(
        op.as_str(),
        "me" | "trial.run"
            | "trial.close"
            | "play.room"
            | "play.lobby"
            | "play.templates"
            | "play.review"
            | "play.estimates"
            | "play.decisions"
            | "stats.profile"
            | "stats.history"
            | "stats.numbers"
            | "stats.replies"
            | "stats.awards"
            | "stats.book"
            | "stats.detail"
            | "stats.leaders"
            | "math.cast"
            | "math.screen"
            | "learn.catalog"
            | "learn.verify"
            | "learn.poll"
            | "learn.move"
            | "learn.scores"
            | "events.list"
            | "events.get"
            | "events.table"
            | "clubs.list"
            | "clubs.get"
            | "users.search"
            | "users.profile"
            | "notices.list"
            | "rules.list"
            | "rules.get"
            | "feedback.list"
    ) {
        // Reject bursts before loading builds and replays. Only after loading
        // the account do we know whether the lower guest limit applies.
        let mut attempts = 0;
        if matches!(
            op.as_str(),
            "play.create" | "play.solo" | "play.practice" | "play.branch"
        ) {
            attempts = server.limiter.room_attempt(uid, ip)?;
        }
        let mut current = server.db.write().await;
        let mut writer = server.store.writer().await;
        let mut change = writer.begin(&current).await?;
        change.load(token, uid, Some(&op), &data).await?;
        if op == "play.rematch" && !change.before.play.has_rematch(&data) {
            attempts = server.limiter.room_attempt(uid, ip)?;
        }
        if attempts > 5 && !change.before.users[uid].registered() {
            return Err(ROOM_RATE_ERROR.into());
        }
        let mut db = change.before.clone();
        let result = db.write(uid, &op, &data)?;
        change.play_only = matches!(op.as_str(), "play.action" | "play.chat" | "play.resume");
        let admin;
        let private = match op.as_str() {
            "feedback.add" => {
                if !server.limiter.allow(uid, "feedback", 3)
                    || !server.limiter.allow(ip, "feedback", 30)
                {
                    return Err(
                        "フィードバックの送信回数が上限に達しました。1分待ってからお試しください。"
                            .into(),
                    );
                }
                // Refresh the inbox without broadcasting a private submission to every table.
                admin = auth::admin_id();
                Some(admin.as_deref().unwrap_or(uid))
            }
            "learn.start" | "learn.race" | "learn.draw" => Some(uid),
            "learn.apply" if result["finished"] == false => Some(uid),
            "learn.play" if result["record"] == false => Some(uid),
            "math.mark"
            | "play.saveTemplate"
            | "play.deleteTemplate"
            | "notices.read"
            | "prefs.save" => Some(uid),
            _ => None,
        };
        server.commit(&mut current, change, db, private).await?;
        return Ok(result);
    }
    let (view, projected) = server.snapshot(token, Some(uid), &op, &data).await?;
    if auth::identify(&view, token).as_deref() != Some(uid) {
        return Err("再度ログインしてください。".into());
    }
    if let Some(reply) = projected {
        if server.identify(token).await.as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return reply;
    }
    if matches!(op.as_str(), "trial.run" | "trial.close") {
        if op == "trial.run" {
            view.prepare_trial(
                uid,
                data.get_mut("command").ok_or("操作を指定してください。")?,
            )?;
        }
        drop(view);
        let result = trial(trials, &op, data, slot).await;
        if server.identify(token).await.as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return result;
    }
    // Expensive projections such as move analysis run on an immutable
    // snapshot. No other table has to wait for a reader to finish searching.
    if let Some(slot) = slot {
        let snapshot = view;
        let who = uid.to_owned();
        let result = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            snapshot.read(&who, &op, &data)
        })
        .await
        .map_err(|_| "計算に失敗しました。時間をおいてお試しください。")?;
        if server.identify(token).await.as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return result;
    }
    view.read(uid, &op, &data)
}

async fn send(ws: &mut WebSocket, msg: Message) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(8), ws.send(msg)).await,
        Ok(Ok(()))
    )
}
async fn run(
    server: App,
    mut socket: WebSocket,
    session: auth::Session,
    token: String,
    ip: IpAddr,
    mut revocations: tokio::sync::broadcast::Receiver<Revocation>,
) {
    let uid = session.uid;
    let mut trials = Trials::new();
    let mut changes = server.changed.subscribe();
    let mut activity = server.activity.subscribe();
    let mut table = None;
    let mut personal = {
        let mut db = server.db.write().await;
        if db.online.insert(uid.clone()) {
            server.refresh()
        }
        db.peers
            .entry(uid.clone())
            .or_insert_with(|| tokio::sync::watch::channel(0).0)
            .subscribe()
    };
    let mut ping = tokio::time::interval(Duration::from_secs(20));
    let mut last = Instant::now();
    let mut window = Instant::now();
    let mut count = 0;
    loop {
        tokio::select! {
            received=socket.recv()=>{
                let Some(Ok(message))=received else{break};
                last=Instant::now();
                match message{
                    Message::Text(bytes)=>{
                        if window.elapsed().as_secs()>=1{count=0;window=Instant::now();}
                        count+=1;
                        if count>60{break}
                        let Ok(req)=serde_json::from_str::<Request>(&bytes) else{break};
                        let room = req.op == "play.room" && req.data.get("form").is_none()
                            && req.data.get("replayIndex").is_none();
                        let result=dispatch(&server,&uid,&token,ip,req,&mut trials).await;
                        if room {
                            table = result.get("data")
                                .filter(|view| view["phase"] == "playing")
                                .and_then(|view| view["id"].as_str()).map(str::to_owned);
                        }
                        if !send(&mut socket,Message::Text(result.to_string().into())).await {break}
                    }
                    Message::Close(_)=>break,
                    _=>{}
                }
            }
            _=async {tokio::select! { _=changes.changed()=>{}, _=personal.changed()=>{} }}=>{
                if session.expires<=crate::now(){break}
                if !send(&mut socket,Message::Text(r#"{"changed":true}"#.into())).await {break}
            }
            update=activity.recv()=>{
                if session.expires<=crate::now(){break}
                // A slow socket may miss several turns. Fall back to a complete refresh.
                let message = match update {
                    Ok(update) => {
                        let watching = table.as_ref().is_some_and(|id| update.rooms.contains(id));
                        let participant = update.players.contains(&uid);
                        if !watching && !participant && !update.paused_changed {
                            continue;
                        }
                        json!({"changed":true,"play":{
                            "table":watching,
                            "notices":participant,
                            "lobby":update.paused_changed || participant,
                        }})
                    }
                    Err(_) => json!({"changed":true}),
                };
                if !send(&mut socket, Message::Text(message.to_string().into())).await {break}
            }
            revoked=revocations.recv()=>match revoked {
                Ok((user,tokens)) if user.as_ref()==Some(&uid) || tokens.contains(&token)=>break,
                Ok(_)=>{},
                Err(_) => if server.identify(&token).await.as_deref()!=Some(&uid){break}
            },
            _=ping.tick()=>{
                if session.expires<=crate::now() || last.elapsed().as_secs()>55 || !send(&mut socket,Message::Ping(Default::default())).await{break}
            }
        }
    }
    let mut db = server.db.write().await;
    drop(personal);
    if db
        .peers
        .get(&uid)
        .is_some_and(|sender| sender.receiver_count() == 0)
    {
        db.peers.remove(&uid);
        db.online.remove(&uid);
        server.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Db, Server, User, now};
    use std::task::{Context, Waker};

    #[tokio::test]
    async fn busy_is_only_reported_before_execution_and_preserves_the_trial() {
        let mut db = Db::default();
        db.users.insert("a".into(), User::default());
        db.sessions.insert(
            "token".into(),
            auth::Session {
                uid: "a".into(),
                expires: now() + 60_000,
            },
        );
        let server = Server::new(Store::Memory, db, None);
        let ip = IpAddr::from([127, 0, 0, 1]);
        let mut trials = Trials::new();
        let request = |op: &str, command: Value| Request {
            id: 7,
            op: op.into(),
            data: json!({"slot":1, "command":command}),
        };
        let start = request(
            "trial.run",
            json!({"op":"start","players":2,"first":0,"seed":57,"settings":{}}),
        );
        assert_eq!(
            dispatch(&server, "a", "token", ip, start, &mut trials).await["ok"],
            true
        );
        let draw = || {
            request(
                "trial.run",
                json!({"op":"action","index":0,"action":{"type":"draw"}}),
            )
        };
        {
            let pool = &server.compute;
            let _first = pool.acquire("a", compute::Kind::Compute).await.unwrap();
            let _second = pool.acquire("a", compute::Kind::Compute).await.unwrap();
            let mut waiting = [0, 1].map(|_| Box::pin(pool.acquire("a", compute::Kind::Compute)));
            for slot in &mut waiting {
                assert!(
                    slot.as_mut()
                        .poll(&mut Context::from_waker(Waker::noop()))
                        .is_pending()
                );
            }
            for req in [draw(), request("play.review", Value::Null)] {
                let busy = dispatch(&server, "a", "token", ip, req, &mut trials).await;
                assert_eq!(busy["id"], 7);
                assert_eq!(busy["ok"], false);
                assert_eq!(busy["code"], "compute_busy");
                assert!(busy["error"].is_string());
            }
            let close = request("trial.close", Value::Null);
            assert_eq!(
                dispatch(&server, "a", "token", ip, close, &mut Trials::new()).await["ok"],
                true
            );
        }
        assert_eq!(
            dispatch(&server, "a", "token", ip, draw(), &mut trials).await["ok"],
            true
        );
        let stale = dispatch(&server, "a", "token", ip, draw(), &mut trials).await;
        assert_eq!(stale["ok"], false);
        assert!(stale.get("code").is_none());
    }

    #[test]
    fn room_attempts_share_user_and_ip_windows_across_connections() {
        let limiter = Limiter::default();
        let ip = IpAddr::from([192, 0, 2, 1]);
        let other = IpAddr::from([192, 0, 2, 2]);
        for n in 1..=10 {
            assert_eq!(limiter.room_attempt("alice", ip), Ok(n));
        }
        assert!(limiter.room_attempt("alice", other).is_err());
        for n in 0..50 {
            assert_eq!(limiter.room_attempt(&format!("user{n}"), ip), Ok(1));
        }
        assert!(limiter.room_attempt("bob", ip).is_err());
        assert!(limiter.room_attempt("bob", other).is_ok());
        for window in limiter.0.lock().unwrap().values_mut() {
            window.0 -= Duration::from_secs(60);
        }
        assert_eq!(limiter.room_attempt("alice", ip), Ok(1));
    }
}

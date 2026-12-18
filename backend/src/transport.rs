use crate::{App, Reply, auth};
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, State,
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
        .route("/api/ws", get(upgrade))
        .route("/api/math", post(math))
        .route("/api/bot", post(bot))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(state)
}

#[derive(Default)]
pub struct Limiter(Mutex<RequestWindows>);
type RequestWindows = HashMap<(String, &'static str), (Instant, usize)>;
impl Limiter {
    pub fn allow(&self, who: impl ToString, kind: &'static str, limit: usize) -> bool {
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
        entry.1 <= limit
    }
}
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
    if let Ok(required) = std::env::var("QK_ORIGIN") {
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

async fn bot(
    State(server): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(data): Json<Value>,
) -> Json<Value> {
    if !server.limiter.allow(remote(peer, &headers), "bot", 600) {
        return Json(response(0, Err("接続の間隔を空けてください。".into())));
    }
    if data.get("action").is_none() {
        let current = server.db.read().await;
        return Json(response(0, crate::play::remote_view(&current, &data)));
    }
    let result = async {
        let mut current = server.db.write().await;
        let mut next = current.clone();
        let reply = crate::play::remote_action(&mut next, &data)?;
        if reply["status"] == "accepted" {
            server.commit(&mut current, next, None).await?
        }
        Ok(reply)
    }
    .await;
    Json(response(0, result))
}

async fn math(State(state): State<App>, Json(data): Json<Value>) -> Json<Value> {
    let Ok(slot) = state.compute.clone().try_acquire_owned() else {
        return Json(response(
            0,
            Err("判定が混み合っています。少し待ってからお試しください。".into()),
        ));
    };
    let reply = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        qk_math::evaluate(&data)
    })
    .await
    .unwrap_or_else(|_| Err("計算に失敗しました。入力を短くしてお試しください。".into()));
    Json(response(0, reply))
}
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
    let Some(uid) = auth::identify(&*state.db.read().await, &token) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    ws.max_message_size(192 * 1024)
        .max_frame_size(192 * 1024)
        .on_upgrade(move |socket| run(state, socket, uid, token, ip))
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

async fn trial(server: &App, trials: &mut Trials, op: &str, mut data: Value) -> Reply {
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
    let permit = server
        .compute
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| "計算を続けられません。再接続してください。")?;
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

async fn process(
    server: &App,
    uid: &str,
    token: &str,
    ip: IpAddr,
    request: Request,
    trials: &mut Trials,
) -> Reply {
    if request.op.len() > 64 {
        return Err("操作を確認できません。再読み込みしてください。".into());
    }
    let Request { op, mut data, .. } = request;
    // A read never triggers a broadcast. A write revalidates the session after
    // lock promotion so a revoked identity cannot mutate state.
    let view = server.db.read().await;
    if auth::identify(&view, token).as_deref() != Some(uid) {
        return Err("再度ログインしてください。".into());
    }
    if op == "rules.build" {
        drop(view);
        if !server.limiter.allow(ip, "build", 90) || !server.limiter.allow(uid, "author", 45) {
            return Err("ビルドの間隔を空けてください。".into());
        }
        let _permit = server
            .compiler
            .try_acquire()
            .map_err(|_| "ビルドが混み合っています。少し待ってからお試しください。")?;
        let build = crate::compiler::compile(data).await?;
        let mut current = server.db.write().await;
        if auth::identify(&current, token).as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return Ok(json!({"buildId": current.builds.insert(uid, build)}));
    }
    if matches!(op.as_str(), "trial.run" | "trial.close") {
        if op == "trial.run" {
            view.prepare_trial(
                uid,
                data.get_mut("command").ok_or("操作を指定してください。")?,
            )?;
        }
        drop(view);
        let result = trial(server, trials, &op, data).await;
        if auth::identify(&*server.db.read().await, token).as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return result;
    }
    // Expensive projections such as move analysis run on an immutable
    // snapshot. No other table has to wait for a reader to finish searching.
    if matches!(
        op.as_str(),
        "play.review"
            | "play.decisions"
            | "play.hint"
            | "stats.book"
            | "stats.history"
            | "stats.notes"
            | "stats.leaders"
            | "stats.numbers"
            | "math.preview"
            | "learn.verify"
            | "learn.move"
    ) {
        let snapshot = view.clone();
        drop(view);
        let who = uid.to_owned();
        let slot = server
            .compute
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| "計算を続けられません。再接続してください。")?;
        let result = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            snapshot.read(&who, &op, &data)
        })
        .await
        .map_err(|_| "計算に失敗しました。時間をおいてお試しください。")?;
        if auth::identify(&*server.db.read().await, token).as_deref() != Some(uid) {
            return Err("再度ログインしてください。".into());
        }
        return result;
    }
    let result = view.read(uid, &op, &data);
    if result.as_ref().err().map(String::as_str) != Some("unknown") {
        return result;
    }
    drop(view);
    let mut current = server.db.write().await;
    if auth::identify(&current, token).as_deref() != Some(uid) {
        return Err("再度ログインしてください。".into());
    }
    let mut db = current.clone();
    let result = db.write(uid, &op, &data)?;
    let private = matches!(
        op.as_str(),
        "math.mark"
            | "math.import"
            | "stats.note"
            | "play.saveTemplate"
            | "play.deleteTemplate"
            | "notices.read"
            | "prefs.save"
    )
    .then_some(uid);
    server.commit(&mut current, db, private).await?;
    Ok(result)
}

async fn send(ws: &mut WebSocket, msg: Message) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(8), ws.send(msg)).await,
        Ok(Ok(()))
    )
}
async fn run(server: App, mut socket: WebSocket, uid: String, token: String, ip: IpAddr) {
    let mut trials = Trials::new();
    let mut changes = server.changed.subscribe();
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
                        let id=req.id;
                        let result=process(&server,&uid,&token,ip,req,&mut trials).await;
                        if !send(&mut socket,Message::Text(response(id,result).to_string().into())).await {break}
                    }
                    Message::Close(_)=>break,
                    _=>{}
                }
            }
            _=async {tokio::select! { _=changes.changed()=>{}, _=personal.changed()=>{} }}=>{
                if auth::identify(&*server.db.read().await,&token).as_deref()!=Some(&uid){break}
                if !send(&mut socket,Message::Text(r#"{"changed":true}"#.into())).await {break}
            }
            _=ping.tick()=>{
                if last.elapsed().as_secs()>55 || !send(&mut socket,Message::Ping(Default::default())).await{break}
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

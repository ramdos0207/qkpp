use crate::{Reply, field, id, now};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

// Unlisted, ephemeral projector channels. Only the owner can update a screen.
// Keep the last public verdict and clocks only, never the score sheet or names.
struct Screen {
    owner: String,
    changed: i64,
    frame: Value,
}
static SCREENS: LazyLock<Mutex<HashMap<String, Screen>>> = LazyLock::new(Default::default);

pub(super) fn cast(uid: &str, write: bool, data: &Value) -> Reply {
    let mut all = SCREENS
        .lock()
        .map_err(|_| "ミラーが停止しました。やり直してください。")?;
    let time = now();
    all.retain(|_, s| s.changed + 3_600_000 > time);
    let key = field(data, "key");
    if !write {
        let screen = all
            .get(key)
            .ok_or("ミラーが見つかりません。卓のリンクを確認してください。")?;
        return Ok(json!({"frame":screen.frame,"age":time-screen.changed}));
    }
    if data["close"] == true {
        if all.get(key).is_some_and(|s| s.owner == uid) {
            all.remove(key);
        }
        return Ok(json!({}));
    }
    let frame = &data["frame"];
    if !frame.is_object() || frame.to_string().len() > 4096 {
        return Err("表示データが大きすぎます。入力を短くしてください。".into());
    }
    let channel = if key.is_empty() {
        all.retain(|_, s| s.owner != uid);
        if all.len() >= 256 {
            return Err("ミラーが混雑しています。少し待ってからお試しください。".into());
        }
        id()
    } else if all.get(key).is_some_and(|s| s.owner == uid) {
        key.to_string()
    } else {
        return Err("ミラーの期限が切れました。リンクを作り直してください。".into());
    };
    all.insert(
        channel.clone(),
        Screen {
            owner: uid.into(),
            frame: frame.clone(),
            changed: time,
        },
    );
    Ok(json!({"key":channel}))
}

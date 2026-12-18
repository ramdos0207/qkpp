//! Private bookmarks on completed games. Only store the reference and the
//! author's text and optional, validated variations. Never copy invitation
//! keys, seat names, hidden cards or analysis.
use super::*;

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Note {
    pub(super) id: String,
    pub(super) index: usize,
    state: String,
    memo: String,
    at: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lines: Vec<Vec<Action>>,
}

pub(super) fn transfer(stats: &mut Stats, uid: &str, today: i64) {
    if let Some(notes) = stats.notes.get_mut(uid) {
        notes.retain(|n| day(n.at) == today);
    }
}

pub(super) fn list(db: &Db, uid: &str, data: &Value) -> Reply {
    let id = field(data, "id");
    let today = day(now());
    let guest = !db.users[uid].registered();
    let mut rows = Vec::new();
    if let Some(notes) = db.stats.notes.get(uid) {
        for note in notes.iter().rev() {
            if (!id.is_empty() && note.id != id) || (guest && day(note.at) != today) {
                continue;
            }
            let mut row = json!({
                "id": note.id, "index": note.index, "at": note.at,
                "state": note.state, "memo": note.memo,
            });
            // Re-evaluate club membership and name visibility every time.
            // A note stays removable after the underlying replay is hidden.
            row["game"] =
                play::replay_context(db, uid, &note.id, note.index).unwrap_or(Value::Null);
            if !row["game"].is_null() && !note.lines.is_empty() {
                row["lineCount"] = json!(note.lines.len());
                if !id.is_empty() {
                    row["lines"] = json!(note.lines);
                }
            }
            rows.push(row);
        }
    }
    Ok(Value::Array(rows))
}

pub(super) fn save(db: &mut Db, uid: &str, data: &Value) -> Reply {
    let id = field(data, "id");
    let index = data["index"]
        .as_u64()
        .and_then(|i| usize::try_from(i).ok())
        .ok_or("局面を確認できません。手数を選び直してください。")?;
    let at = now();
    let guest = !db.users[uid].registered();
    let original = db.stats.notes.get(uid).and_then(|notes| {
        notes
            .iter()
            .find(|n| n.id == id && n.index == index && (!guest || day(n.at) == day(at)))
    });
    let previous = original.map_or(0, |n| n.at);
    if data["previous"].as_i64() != Some(previous) {
        return Err(
            "しおりはすでに更新されています。最新の内容を確認してから保存してください。".into(),
        );
    }
    let state = field(data, "state");
    if state == "delete" {
        if let Some(notes) = db.stats.notes.get_mut(uid) {
            notes.retain(|n| n.id != id || n.index != index);
        }
        return Ok(json!({}));
    }
    if play::replay_context(db, uid, id, index).is_none() {
        return Err(
            "しおりを付けられません。招待リンクを使わずに開ける終局済みの対局を選んでください。"
                .into(),
        );
    }
    let memo = field(data, "memo");
    if !matches!(state, "later" | "reviewed" | "keep")
        || memo.chars().count() > 400
        || memo.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err("しおりの種類とメモを確認してください。メモは400文字までです。".into());
    }
    let mut lines = original.map(|n| n.lines.clone()).unwrap_or_default();
    if let Some(value) = data.get("removeLine") {
        let i = value
            .as_u64()
            .filter(|&i| i < lines.len() as u64 && data.get("line").is_none())
            .ok_or("外す手順を選び直してください。")?;
        lines.remove(i as usize);
    } else if data.get("line").is_some() {
        if lines.len() >= 4 {
            return Err("1局面につき4件までです。不要な手順を外してください。".into());
        }
        let line = play::checked_line(db, uid, id, index, data)?;
        if line.is_empty() || lines.contains(&line) {
            return Err("同じ手順は保存済みです。ほかの手を選んでください。".into());
        }
        if serde_json::to_vec(&line).map_or(true, |v| v.len() > 8192) {
            return Err("手順の保存容量を超えました。手数を減らしてください。".into());
        }
        lines.push(line);
    }
    let notes = db.stats.notes.entry(uid.into()).or_default();
    let limit = if guest { 24 } else { 500 };
    let retain = |n: &Note| (!guest || day(n.at) == day(at)) && (n.id != id || n.index != index);
    if notes.iter().filter(|n| retain(n)).count() >= limit {
        return Err(format!(
            "しおりは{limit}件までです。不要なしおりを外してください。"
        ));
    }
    if data.get("line").is_some() {
        let bytes = |v: &Vec<Vec<Action>>| serde_json::to_vec(v).map_or(usize::MAX, |s| s.len());
        let used = notes
            .iter()
            .filter(|n| retain(n) && !n.lines.is_empty())
            .map(|n| bytes(&n.lines))
            .fold(bytes(&lines), usize::saturating_add);
        if used > 256 * 1024 {
            return Err("手順の保存容量がいっぱいです。不要な手順を外してください。".into());
        }
    }
    notes.retain(retain);
    notes.push(Note {
        id: id.into(),
        index,
        state: state.into(),
        memo: memo.into(),
        lines,
        at: at.max(previous.saturating_add(1)),
    });
    Ok(json!({}))
}

//! Private bookmarks on completed games. Only store the reference and the
//! author's text. Never copy invitation keys, seat names, cards or analysis.
use super::*;

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Note {
    id: String,
    index: usize,
    state: String,
    memo: String,
    at: i64,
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
            let mut row = json!(note);
            // Re-evaluate club membership and name visibility every time.
            // A note stays removable after the underlying replay is hidden.
            row["game"] =
                play::replay_context(db, uid, &note.id, note.index).unwrap_or(Value::Null);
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
    let previous = db
        .stats
        .notes
        .get(uid)
        .and_then(|notes| {
            notes
                .iter()
                .find(|n| n.id == id && n.index == index && (!guest || day(n.at) == day(at)))
                .map(|n| n.at)
        })
        .unwrap_or(0);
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
    let notes = db.stats.notes.entry(uid.into()).or_default();
    let limit = if guest { 24 } else { 500 };
    notes.retain(|n| (!guest || day(n.at) == day(at)) && (n.id != id || n.index != index));
    if notes.len() >= limit {
        return Err(format!(
            "しおりは{limit}件までです。不要なしおりを外してください。"
        ));
    }
    notes.push(Note {
        id: id.into(),
        index,
        state: state.into(),
        memo: memo.into(),
        at: at.max(previous.saturating_add(1)),
    });
    Ok(json!({}))
}

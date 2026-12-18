use crate::{Db, Reply, encounter, field, id, notify, now, registered};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{LazyLock, Mutex},
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Records {
    pub(super) sheets: Vec<Sheet>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Sheet {
    pub(super) id: String,
    at: i64,
    pub(super) recorder: String,
    text: String,
    title: String,
    pub(super) offline: bool,
    pub(super) parties: BTreeMap<String, Party>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Party {
    pub(super) uid: String,
    pub(super) decision: String,
}

#[derive(Default, Serialize)]
struct Summary {
    moves: usize,
    numbers: Vec<(String, String)>,
}

// Unlisted, ephemeral projector channels. Only the owner can update a screen.
// Keep the last public verdict and clocks only, never the score sheet or names.
struct Screen {
    owner: String,
    changed: i64,
    frame: Value,
}
static SCREENS: LazyLock<Mutex<HashMap<String, Screen>>> = LazyLock::new(Default::default);

fn cast(uid: &str, write: bool, data: &Value) -> Reply {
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

fn valid_cards(s: &str) -> bool {
    s.len() <= 128 && s.bytes().all(|b| b"A123456789TJQKX".contains(&b))
}
fn rank(s: &str) -> Option<u8> {
    match s {
        "A" => Some(1),
        "T" => Some(10),
        "J" => Some(11),
        "Q" => Some(12),
        "K" => Some(13),
        _ => s.parse().ok().filter(|&v| v <= 13),
    }
}

fn parse_move(input: &str) -> Result<Option<(String, String)>, String> {
    let invalid = "札か宣言が不正です。数譜形式を確認してください。";
    let raw = input.trim_end_matches('#').trim();
    if raw.is_empty() || matches!(raw, "%LEAVE" | "%TIMEOUT" | "%") {
        return Ok(None);
    }
    if let Some(cards) = raw.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        return if valid_cards(cards) {
            Ok(None)
        } else {
            Err(invalid.into())
        };
    }
    let raw = if let Some(draw) = raw.strip_prefix("D(") {
        let (draw, rest) = draw.split_once(')').ok_or(invalid)?;
        if draw.len() != 1 || !valid_cards(draw) {
            return Err(invalid.into());
        }
        rest
    } else {
        raw
    };
    if raw.is_empty() || matches!(raw, "%LEAVE" | "%TIMEOUT" | "%") {
        return Ok(None);
    }
    if let Some(action) = raw.strip_prefix("G(").or_else(|| raw.strip_prefix("S(")) {
        let card = action.strip_suffix(')').ok_or(invalid)?;
        if !valid_cards(card) || card.len() != 1 {
            return Err(invalid.into());
        }
        return Ok(None);
    }
    let (raw, penalty) = if let Some((left, right)) = raw.split_once(",P(") {
        let (draw, tail) = right.split_once(')').ok_or(invalid)?;
        if !valid_cards(draw) {
            return Err(invalid.into());
        }
        (format!("{left}{tail}"), true)
    } else {
        (raw.to_string(), false)
    };
    let mut parts = raw.split('|');
    let formula = parts.next().unwrap_or("");
    let cards = formula.split('=').next().unwrap_or("");
    if !valid_cards(cards) || cards.is_empty() || formula.len() > 192 {
        return Err(invalid.into());
    }
    if formula == "X" && !raw.contains('|') {
        return Ok(None);
    }
    let mut values = parts.map(|s| s.strip_prefix("X=").and_then(rank));
    let mut expanded = String::new();
    for c in formula.chars() {
        if c == 'X' {
            expanded.push_str(&values.next().flatten().ok_or(invalid)?.to_string())
        } else if "A123456789TJQK=*^".contains(c) {
            expanded.push(c)
        } else {
            return Err(invalid.into());
        }
    }
    if values.next().is_some() {
        return Err(invalid.into());
    }
    if penalty {
        return Ok(None);
    }
    let op = if formula.contains('=') {
        "check"
    } else {
        "prime"
    };
    let result = qk_math::evaluate(&json!({"op":op,"input":expanded}))?;
    let n = expanded
        .split('=')
        .next()
        .unwrap()
        .replace('A', "1")
        .replace('T', "10")
        .replace('J', "11")
        .replace('Q', "12")
        .replace('K', "13");
    if result["prime"] == true
        || result["valid"] == true
        || (op == "prime" && matches!(n.as_str(), "57" | "1729"))
    {
        Ok(Some((n, cards.replace('1', "A"))))
    } else {
        Ok(None)
    }
}

fn summarize(text: &str) -> Result<BTreeMap<String, Summary>, String> {
    if text.is_empty() || text.len() > 32768 || text.lines().count() > 512 {
        return Err("数譜の長さが範囲外です。1〜512行、32KB以内にしてください。".into());
    }
    let mut people = BTreeMap::<String, Summary>::new();
    for (idx, line) in text.lines().enumerate() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let err = || format!("{}行目を「名前:内容」の形式に直してください。", idx + 1);
        let (name, raw) = line.split_once([':', '：']).ok_or_else(err)?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
            return Err(err());
        }
        let person = people.entry(name.to_string()).or_default();
        person.moves += 1;
        let body: String = raw
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if let Some(pair) = parse_move(&body).map_err(|e| format!("{}行目　{e}", idx + 1))? {
            person.numbers.push(pair)
        }
    }
    if people.is_empty() {
        return Err("記録が空です。数譜を入力してください。".into());
    }
    Ok(people)
}

pub(super) fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "math.cast" | "math.screen" => cast(uid, op == "math.cast", data),
        "math.preview" => Ok(json!(summarize(field(data, "text"))?)),
        _ => {
            // Book entries and notifications can link to sheets older than
            // the list's first page. Apply the same visibility rules to both.
            let requested = match (op, data.get("id")) {
                ("math.records", Some(_)) => Some(field(data, "id")),
                _ => None,
            };
            let rows: Vec<_> = db
                .learning
                .records
                .sheets
                .iter()
                .rev()
                .filter(|sheet| requested.is_none_or(|id| id == sheet.id))
                .filter_map(|sheet| {
                    let party = sheet.parties.iter().find(|(_, p)| p.uid == uid);
                    let mine = sheet.recorder == uid;
                    if !mine && party.is_none() {
                        return None;
                    }
                    if op == "math.inbox" && !party.is_some_and(|(_, p)| p.decision == "pending") {
                        return None;
                    }
                    let decisions = sheet
                        .parties
                        .iter()
                        .map(|(name, p)| (name, &p.decision))
                        .collect::<BTreeMap<_, _>>();
                    let recorder = db
                        .users
                        .get(&sheet.recorder)
                        .map(|u| u.name.as_str())
                        .unwrap_or("退会したユーザー");
                    Some(json!({
                        "id":sheet.id, "at":sheet.at, "title":sheet.title, "offline":sheet.offline,
                        "recorder":recorder, "text":sheet.text, "decisions":decisions,
                        "mine":mine, "participant":party.map(|(name,_)|name)
                    }))
                })
                .take(if requested.is_some() { 1 } else { 50 })
                .collect();
            Ok(json!(rows))
        }
    }
}

fn approve(db: &mut Db, uid: &str, kind: &str, person: &Summary, sheet: &str) {
    let path = format!("/math/import/{sheet}");
    for (n, cards) in &person.numbers {
        encounter(db, uid, kind, n, cards, &path)
    }
}

pub(super) fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    registered(db, uid)?;
    if op == "math.decide" {
        let sheet = db
            .learning
            .records
            .sheets
            .iter_mut()
            .find(|s| s.id == field(data, "id"))
            .ok_or("記録が見つかりません。再読み込みしてください。")?;
        let (name, party) = sheet
            .parties
            .iter_mut()
            .find(|(_, p)| p.uid == uid && p.decision == "pending")
            .ok_or("未承認の記録がありません。一覧を確認してください。")?;
        if data["approve"] == true {
            party.decision = "approved".into();
            let id = sheet.id.clone();
            let stats = summarize(&sheet.text)?;
            let row = stats
                .get(name)
                .ok_or("名前がありません。記録係に確認してください。")?;
            approve(db, uid, "offline", row, &id);
            return Ok(json!({"count":row.numbers.len()}));
        }
        party.decision = "declined".into();
        return Ok(json!({"count":0}));
    }
    let text = field(data, "text");
    let stats = summarize(text)?;
    let title = field(data, "title").chars().take(60).collect();
    let record = op == "math.record";
    let mut sheet = Sheet {
        id: id(),
        at: now(),
        title,
        text: text.into(),
        offline: record,
        parties: BTreeMap::new(),
        recorder: uid.into(),
    };
    if db
        .learning
        .records
        .sheets
        .iter()
        .any(|s| s.text == text && s.recorder == uid && s.offline == record)
    {
        return Err("同じ数譜が登録済みです。保存した記録を確認してください。".into());
    }
    if record {
        let members = data["members"]
            .as_object()
            .ok_or("参加者を指定してください。")?;
        for (name, handle) in members {
            let handle = handle.as_str().unwrap_or("").trim().trim_start_matches('@');
            if handle.is_empty() {
                continue;
            }
            let user = db
                .users
                .values()
                .find(|u| u.registered() && u.handle.eq_ignore_ascii_case(handle))
                .ok_or_else(|| {
                    format!("「{name}」のアカウントが見つかりません。IDを確認してください。")
                })?;
            if !stats.contains_key(name) || sheet.parties.values().any(|p| p.uid == user.id) {
                return Err("参加者が不正か重複しています。名前とIDを確認してください。".into());
            }
            sheet.parties.insert(
                name.clone(),
                Party {
                    uid: user.id.clone(),
                    decision: "pending".into(),
                },
            );
        }
        if sheet.parties.is_empty() {
            return Err("参加者が空欄です。少なくとも1人のIDを入力してください。".into());
        }
        let message = format!("{}さんから対面対局の記録が届きました。", db.users[uid].name);
        for party in sheet.parties.values() {
            notify(
                db,
                &party.uid,
                "other",
                &message,
                &format!("/math/import/{}", sheet.id),
            );
        }
    } else {
        let name = field(data, "name");
        let person = stats
            .get(name)
            .ok_or("対局者が見つかりません。自分の名前を選んでください。")?;
        sheet.parties.insert(
            name.into(),
            Party {
                uid: uid.into(),
                decision: "approved".into(),
            },
        );
        approve(db, uid, "import", person, &sheet.id)
    }
    let response = json!({"id":sheet.id,"count":sheet.parties.len()});
    db.learning.records.sheets.push(sheet);
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_links_retain_access_beyond_recent_records_for_authorized_people_only() {
        let mut db = Db::default();
        for i in 0..51 {
            db.learning.records.sheets.push(Sheet {
                id: i.to_string(),
                at: i,
                offline: true,
                text: "東:QK".into(),
                recorder: "recorder".into(),
                title: String::new(),
                parties: BTreeMap::from([(
                    "東".into(),
                    Party {
                        uid: "east".into(),
                        decision: "pending".into(),
                    },
                )]),
            });
        }
        let records = |uid: &str, data| read(&db, uid, "math.records", &data).unwrap();
        for uid in ["east", "recorder"] {
            let list = records(uid, json!({}));
            assert_eq!(list.as_array().unwrap().len(), 50);
            assert_eq!(list[49]["id"], "1");
            let item = records(uid, json!({"id":"0"}));
            assert_eq!(item.as_array().unwrap().len(), 1);
            assert_eq!(item[0]["id"], "0");
            assert_eq!(records(uid, json!({"id":"absent"})), json!([]));
        }
        assert_eq!(records("stranger", json!({"id":"0"})), json!([]));
    }

    #[test]
    fn guest_cannot_preload_an_on_site_record_for_later_publication() {
        let mut db = Db::default();
        let uid = "referee";
        db.users.insert(
            uid.into(),
            crate::User {
                id: uid.into(),
                ..Default::default()
            },
        );
        let sheet = json!({"text":"A:QK","members":{"A":"member"}});
        assert!(write(&mut db, uid, "math.record", &sheet).is_err());
        assert!(
            write(
                &mut db,
                uid,
                "math.import",
                &json!({"text":"A:QK","name":"A"})
            )
            .is_err()
        );
        db.users.get_mut(uid).unwrap().handle = "member".into();
        crate::learning::transfer(&mut db, uid);
        assert!(db.learning.records.sheets.is_empty());
        write(&mut db, uid, "math.record", &sheet).unwrap();
        assert_eq!(
            db.learning.records.sheets[0].parties["A"].decision,
            "pending"
        );
    }

    #[test]
    fn parsed_and_checked() {
        let scores =
            summarize("a:(XQK)\nb:(82)\na:D(5)QK\nb:9T7,P(422)\na:QX|X=K#\nb:6=2*3\na:8=2^3\nb:%")
                .unwrap();
        assert_eq!(
            scores["a"]
                .numbers
                .iter()
                .map(|x| x.0.as_str())
                .collect::<Vec<_>>(),
            ["1213", "1213", "8"]
        );
        assert_eq!(scores["b"].numbers.len(), 1);
        assert!(summarize("a:XJ\nb:57").is_err());
        assert!(summarize("a:XX|X=0|X=1").is_err());
        assert!(summarize("a:Q=3*4").unwrap()["a"].numbers.is_empty());
        assert!(summarize("a:１").is_err());
        let ignored = summarize("a:% leave\na:D(5)% leave\na:4,P()\na:% timeout").unwrap();
        assert_eq!(ignored["a"].moves, 4);
        assert!(ignored["a"].numbers.is_empty());
        let transfers = summarize("a:G(2)\na:D(5)S(3)\na:D(X)G(X)\na:S(K)").unwrap();
        assert_eq!(transfers["a"].moves, 4);
        assert!(transfers["a"].numbers.is_empty());
        for text in ["a:G()", "a:S(?)", "a:D(3)G(5)X"] {
            assert!(summarize(text).is_err());
        }
    }
}

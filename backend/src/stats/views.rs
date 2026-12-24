use super::*;
use crate::social::{identity, visible};

pub(super) fn target<'a>(
    db: &'a Db,
    uid: &'a str,
    data: &Value,
    kind: &str,
) -> Result<&'a str, String> {
    let handle = field(data, "handle");
    if handle.is_empty() {
        return Ok(uid);
    }
    let u = db
        .users
        .values()
        .find(|u| u.handle == handle && u.registered())
        .ok_or("ユーザーが見つかりません。IDを確認してください。")?;
    if !visible(db, uid, &u.id, kind) {
        return Err("非公開です。別のユーザーを選択してください。".into());
    }
    Ok(&u.id)
}
pub(super) fn at_match(db: &Db, uid: &str, when: i64) -> Value {
    if db
        .users
        .get(uid)
        .is_some_and(|user| user.predates_account(when))
    {
        json!({"name":"ゲスト","id":"","handle":"","icon":""})
    } else {
        identity(db, uid)
    }
}

fn discovery(db: &Db, n: &str) -> Value {
    db.stats
        .first
        .get(n)
        .map(|uid| identity(db, uid))
        .unwrap_or_default()
}
pub(super) const DETAIL_PAGE: usize = 50;

pub(super) fn detail_offset(data: &Value) -> Result<usize, String> {
    match &data["offset"] {
        Value::Null => Ok(0),
        value => value
            .as_u64()
            .filter(|n| *n <= i32::MAX as u64)
            .map(|n| n as usize)
            .ok_or_else(|| "表示する範囲を確認してください。".into()),
    }
}

pub(super) fn encounter_row(db: &Db, uid: &str, subject: &str, e: &Encounter) -> Value {
    let mut row = json!(e);
    if let Some(room) = e
        .link
        .strip_prefix("/replay/")
        .and_then(|s| s.split('/').next())
    {
        if uid == subject || play::public(db, room) {
            if let Some(g) = db.stats.games.iter().find(|g| g.id == room) {
                row["opponents"] = json!(
                    g.players
                        .iter()
                        .filter(|u| u.as_str() != subject)
                        .map(|u| at_match(db, u, g.at)["name"].clone())
                        .collect::<Vec<_>>()
                );
            }
        } else {
            row["link"] = Value::Null;
        }
    } else if uid != subject {
        row["link"] = Value::Null;
    }
    row
}

fn details(db: &Db, uid: &str, data: &Value) -> Reply {
    let value = field(data, "number");
    let subject = target(db, uid, data, "book")?;
    let offset = detail_offset(data)?;
    let mut recipes = std::collections::BTreeSet::new();
    let mut total = 0;
    let mut earliest = None;
    let mut personal = vec![];
    for e in logs(db, subject).iter().rev().filter(|e| {
        e.number == value && (uid == subject || matches!(e.kind.as_str(), "play" | "seen" | "miss"))
    }) {
        if total >= offset && personal.len() < DETAIL_PAGE {
            personal.push(encounter_row(db, uid, subject, e));
        }
        if e.kind == "play" && !e.cards.is_empty() {
            recipes.insert(e.cards.as_str());
        }
        total += 1;
        earliest = Some(e);
    }
    Ok(detail_page(
        db,
        uid,
        subject,
        value,
        &personal,
        earliest,
        json!({"total":total,"recipes":recipes}),
    ))
}

pub(super) fn detail_page(
    db: &Db,
    uid: &str,
    subject: &str,
    value: &str,
    personal: &[Value],
    earliest: Option<&Encounter>,
    mut reply: Value,
) -> Value {
    let mut site = vec![];
    for g in db
        .stats
        .games
        .iter()
        .rev()
        .filter(|g| play::public(db, &g.id))
    {
        for h in g
            .hands
            .iter()
            .filter(|h| h.number == value && !h.penalty && h.number != "X")
        {
            let person = if g.ranked || visible(db, uid, &h.uid, "history") {
                at_match(db, &h.uid, g.at)
            } else {
                Value::Null
            };
            site.push(json!({"at":g.at,"user":person,"link":format!("/replay/{}/{}",g.id,h.step),"cards":h.cards}));
        }
        if site.len() >= 100 {
            break;
        }
    }
    site.truncate(100);
    reply["personal"] = json!(personal);
    reply["earliest"] = earliest
        .map(|e| encounter_row(db, uid, subject, e))
        .unwrap_or_default();
    reply["site"] = Value::Array(site);
    reply["first"] = discovery(db, value);
    reply
}

fn numbers(db: &Db, uid: &str, data: &Value, replies: Option<tactics::ReplyQuery>) -> Reply {
    let mut explorer = tactics::Explorer::default();
    let all = data["scope"] == "all";
    let preset = field(data, "preset");
    let people = data["people"].as_u64().unwrap_or_default() as usize;
    let mut freq: [HashMap<&str, usize>; 3] = Default::default();
    let match_type = field(data, "matchType");
    let days = data["days"].as_i64().unwrap_or_default();
    if !matches!(days, 0 | 7 | 30 | 365)
        || !matches!(match_type, "" | "human" | "bot" | "rated" | "casual")
    {
        return Err("成績の対象と期間を選び直してください。".into());
    }
    let since = if days == 0 {
        i64::MIN
    } else {
        day(now()) + 1 - days
    };
    let (mut count, mut wins) = (0, 0);
    let limit = if db.users[uid].registered() {
        day(db.users[uid].created)
    } else {
        day(now())
    };
    for g in db.stats.games.iter() {
        if !all && (!g.players.iter().any(|u| u == uid) || day(g.at) < limit)
            || !preset.is_empty() && g.preset != preset
            || people > 0 && g.players.len() != people
            || day(g.at) < since
            || match match_type {
                "human" => g.players.iter().any(|p| p.starts_with("bot:")),
                "bot" => !g.players.iter().any(|p| p.starts_with("bot:")),
                "rated" => !g.ranked,
                "casual" => g.ranked,
                _ => false,
            }
        {
            continue;
        }
        count += 1;
        wins += usize::from(g.won(uid));
        for h in &g.hands {
            if !all && h.uid != uid || h.uid.starts_with("bot:") {
                continue;
            }
            explorer.count(h, g, replies.as_ref());
            if replies.is_some() {
                continue;
            }
            let group = if h.penalty {
                2
            } else if h.prime {
                0
            } else {
                1
            };
            if h.number != "X" && (h.penalty || !matches!(h.number.as_str(), "0" | "1")) {
                *freq[group].entry(&h.number).or_default() += 1;
            }
        }
    }
    if let Some(query) = replies {
        return Ok(explorer.page(&query));
    }
    let (leads, reply_sizes) = explorer.summary();
    let lists = freq.map(|f| {
        let mut sorted = f.into_iter().collect::<Vec<_>>();
        sorted.sort_by_key(|&(n, c)| (std::cmp::Reverse(c), n.len(), n));
        sorted.truncate(30);
        sorted
    });
    Ok(json!({
        "games": count, "wins": wins, "lists": lists,
        "leads": leads, "replySizes": reply_sizes
    }))
}
pub(super) fn leaderboard_key(data: &Value) -> String {
    field(data, "key")
        .split_once(':')
        .and_then(|(preset, size)| {
            size.parse::<usize>()
                .ok()
                .filter(|n| (2..=16).contains(n))
                .map(|n| rating_key(preset, n))
        })
        .unwrap_or_default()
}
fn leaders(db: &Db, data: &Value) -> Reply {
    let key = leaderboard_key(data);
    let mut largest = vec![];
    let mut counts = vec![];
    let mut ratings = vec![];
    for (uid, user) in db.users.iter() {
        if !user.registered() {
            continue;
        }
        let profile = user.identity();
        let mut found: Vec<_> = logs(db, uid).iter().filter(|e| e.hnp).collect();
        found.sort_by_key(|e| (e.number.len(), e.number.as_str()));
        if let Some(n) = found.last() {
            largest.push((n.number.as_str(), profile.clone()));
            counts.push((found.len(), profile.clone()));
        }
        if let Some(r) = db.stats.ratings.get(uid).and_then(|m| m.get(&key)) {
            ratings.push((r.rating.round() as i64, profile));
        }
    }
    // Preserve an explicit tiebreak across restarts and hash-map seeds.
    counts.sort_by(|a, b| a.1["handle"].as_str().cmp(&b.1["handle"].as_str()));
    largest.sort_by(|a, b| a.1["handle"].as_str().cmp(&b.1["handle"].as_str()));
    ratings.sort_by(|a, b| a.1["handle"].as_str().cmp(&b.1["handle"].as_str()));
    largest.sort_by_key(|(v, _)| std::cmp::Reverse((v.len(), *v)));
    counts.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    ratings.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    largest.truncate(100);
    counts.truncate(100);
    ratings.truncate(100);
    Ok(
        json!({"largest":largest,"counts":counts,"ratings":ratings,"puzzles":crate::learning::ranking(db)}),
    )
}

pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "stats.profile" => {
            // The home preview includes lookups; keep this projection private.
            let mut own = profile(db, uid);
            let mut stars = std::collections::BTreeSet::new();
            for entry in logs(db, uid)
                .iter()
                .filter(|e| e.prime && e.number.len() <= 3)
            {
                if let Ok(n @ 2..=121) = entry.number.parse::<u8>() {
                    stars.insert(n);
                }
            }
            own["sky"] = json!(stars);
            Ok(own)
        }
        "stats.detail" => details(db, uid, data),
        "stats.book" => book::read(db, uid, data),
        "stats.history" => history::history(db, uid, data),
        "stats.numbers" => numbers(db, uid, data, None),
        "stats.replies" => numbers(db, uid, data, Some(tactics::ReplyQuery::parse(data)?)),
        "stats.leaders" => leaders(db, data),
        "stats.awards" => {
            let total = db.users.values().filter(|u| u.registered()).count();
            Ok(awards::list(total as i64, |name| {
                let at = db.stats.awards.get(uid).and_then(|m| m.get(name)).copied();
                let count = db
                    .stats
                    .awards
                    .iter()
                    .filter(|(user, set)| set.contains_key(name) && db.users[*user].registered())
                    .count();
                (count as i64, at)
            }))
        }
        _ => Err("この操作は使えません。画面を更新してください。".into()),
    }
}

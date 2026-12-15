use super::*;
use crate::social::{identity, visible};

fn target<'a>(db: &'a Db, uid: &'a str, data: &Value, kind: &str) -> Result<&'a str, String> {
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
fn at_match(db: &Db, uid: &str, when: i64) -> Value {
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
fn details(db: &Db, uid: &str, data: &Value) -> Reply {
    let value = field(data, "number");
    let subject = target(db, uid, data, "book")?;
    let personal: Vec<_> = logs(db, subject)
        .iter()
        .rev()
        .filter(|e| {
            e.number == value
                && (uid == subject
                    || matches!(e.kind.as_str(), "play" | "offline" | "seen" | "miss"))
        })
        .map(|e| {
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
        })
        .collect();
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
    Ok(json!({"personal":personal,"site":site,"first":discovery(db,value)}))
}

fn book(db: &Db, uid: &str, data: &Value) -> Reply {
    let all = data["scope"] == "all";
    let person = target(db, uid, data, "book")?;
    #[derive(Default, Serialize)]
    struct Item<'a> {
        number: &'a str,
        prime: bool,
        last: i64,
        count: usize,
        hnp: bool,
        discovery: bool,
        kinds: HashSet<&'a str>,
        recipes: HashSet<&'a str>,
    }
    let mut entries = HashMap::new();
    let mut pairs = two_cards();
    let total = pairs.len();
    for user in db.stats.logs.keys() {
        if !all && person != user {
            continue;
        }
        let confirmed = db
            .users
            .get(user)
            .is_some_and(|u| u.registered() || u.deleted);
        for e in logs(db, user) {
            if all && (!matches!(e.kind.as_str(), "play" | "miss") || !confirmed) {
                continue;
            }
            if !all
                && person != uid
                && !matches!(e.kind.as_str(), "play" | "offline" | "seen" | "miss")
            {
                continue;
            }
            let entry = entries.entry(e.number.as_str()).or_insert_with(|| Item {
                number: &e.number,
                prime: e.prime,
                ..Default::default()
            });
            entry.last = entry.last.max(e.at);
            entry.count += 1;
            entry.hnp |= e.hnp;
            entry.discovery |= e.discovery;
            entry.kinds.insert(e.kind.as_str());
            if !e.cards.is_empty() && e.kind == "play" {
                entry.recipes.insert(e.cards.as_str());
                if confirmed && e.cards.len() == 2 && !e.cards.contains('X') && e.prime {
                    pairs.remove(&e.number);
                }
            }
        }
    }
    let mut entries = entries.into_values().collect::<Vec<_>>();
    entries.sort_by_key(|v| std::cmp::Reverse((v.last, v.number.len(), v.number)));
    let mut missing = pairs.into_iter().collect::<Vec<_>>();
    missing.sort_by_key(|s| s.parse::<u32>().unwrap());
    Ok(json!({"entries":entries,"missing":missing,"total":total,"owner":identity(db,person)}))
}
fn history(db: &Db, uid: &str, data: &Value) -> Reply {
    let archive = data["archive"] == true;
    let handle = field(data, "handle");
    let owner = if handle.is_empty() {
        uid
    } else {
        &db.users
            .values()
            .find(|u| u.handle == handle)
            .ok_or("ユーザーIDを確認してください。")?
            .id
    };
    let stars = db.stats.stars.get(uid);
    let mut result = vec![];
    for g in db.stats.games.iter().rev() {
        let public = play::public(db, &g.id);
        let hall = db.stats.hall.contains(&g.id);
        let votes = db
            .stats
            .stars
            .values()
            .filter(|ids| ids.contains(&g.id))
            .count();
        let starred = stars.is_some_and(|s| s.contains(&g.id));
        if archive {
            if !public || (!hall && votes == 0) {
                continue;
            }
        } else {
            let limit = if db.users[owner].registered() {
                day(db.users[owner].created)
            } else {
                day(now())
            };
            if !g.players.iter().any(|p| p == owner) || day(g.at) < limit {
                continue;
            }
            if owner != uid && !g.ranked && (!public || !visible(db, uid, owner, "history")) {
                continue;
            }
        }
        let names = g
            .players
            .iter()
            .map(|u| at_match(db, u, g.at))
            .collect::<Vec<_>>();
        result.push(json!({"id":g.id,"at":g.at,"rank":g.players.iter().position(|u|u==owner).map(|v|v+1),
            "team":g.team,"won":g.won(owner),"players":names,"label":g.label,"preset":g.preset,"ranked":g.ranked,"official":g.official,
            "delta":g.deltas.get(owner),"rating":g.points.get(owner),"public":public,"hall":hall,"votes":votes,
            "stars":starred,"moves":g.plays.unwrap_or(g.hands.len()),"left":g.left.iter().any(|u|u==owner)}));
    }
    Ok(json!(result))
}
fn numbers(db: &Db, uid: &str, data: &Value) -> Reply {
    let all = data["scope"] == "all";
    let preset = field(data, "preset");
    let people = data["people"].as_u64().unwrap_or_default() as usize;
    let mut freq: [HashMap<&str, usize>; 3] = Default::default();
    let mut tactic: HashMap<usize, (usize, usize, usize, usize)> = HashMap::new();
    let mut strategy: HashMap<&str, (usize, usize, usize)> = HashMap::new();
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
    let mut supplemental = [0_usize; 2];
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
        let mut counted = HashSet::new();
        let mut applied = HashSet::new();
        for h in &g.hands {
            if !all && h.uid != uid || h.uid.starts_with("bot:") {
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
            let entry = tactic.entry(h.cards.len()).or_default();
            entry.2 += 1;
            if h.penalty {
                entry.3 += 1;
                continue;
            }
            for (kind, used) in [
                ("cut57", h.cut),
                ("revolution", h.revolution),
                ("joker", h.used_joker || h.cards.contains('X')),
                ("factors", h.factors),
                ("afterDraw", h.after_draw),
                ("out", h.out),
                ("long", h.cards.len() >= 5),
                (
                    "faces",
                    h.cards.len() >= 2
                        && h.cards
                            .bytes()
                            .all(|c| matches!(c, b'T' | b'J' | b'Q' | b'K')),
                ),
            ] {
                if !used {
                    continue;
                }
                let group = strategy.entry(kind).or_default();
                group.2 += 1;
                if applied.insert((&h.uid, kind)) {
                    group.0 += 1;
                    group.1 += usize::from(g.won(&h.uid));
                }
            }
            if counted.insert((&h.uid, h.cards.len())) {
                entry.0 += 1;
                entry.1 += usize::from(g.won(&h.uid))
            }
        }
    }
    // Approved physical records and self-reports affect personal
    // frequencies only. Neither has server-verified finish order or rules.
    if !all && preset.is_empty() && people == 0 && match_type.is_empty() {
        for e in logs(db, uid) {
            if day(e.at) < since {
                continue;
            }
            let index = match e.kind.as_str() {
                "offline" if data["onsite"] == true => 0,
                "import" if data["imports"] == true => 1,
                _ => continue,
            };
            supplemental[index] += 1;
            if !matches!(e.number.as_str(), "0" | "1") {
                *freq[usize::from(!e.prime)].entry(&e.number).or_default() += 1;
            }
        }
    }
    let lists = freq.map(|f| {
        let mut sorted = f.into_iter().collect::<Vec<_>>();
        sorted.sort_by_key(|&(n, c)| (std::cmp::Reverse(c), n.len(), n));
        sorted.truncate(30);
        sorted
    });
    Ok(
        json!({"games":count,"wins":wins,"lists":lists,"tactic":tactic,"strategy":strategy,"supplemental":supplemental}),
    )
}
fn leaders(db: &Db, data: &Value) -> Reply {
    let key = field(data, "key");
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
        if let Some(r) = db.stats.ratings.get(uid).and_then(|m| m.get(key)) {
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
        "stats.book" => book(db, uid, data),
        "stats.history" => history(db, uid, data),
        "stats.notes" => notes::list(db, uid, data),
        "stats.numbers" => numbers(db, uid, data),
        "stats.leaders" => leaders(db, data),
        "stats.awards" => {
            let total = db.users.values().filter(|u| u.registered()).count();
            let awards=BADGES.iter().enumerate().map(|(i,(name,desc))|{
                let at=db.stats.awards.get(uid).and_then(|m|m.get(*name));
                let secret=i>=10&&at.is_none();
                let count=db.stats.awards.iter().filter(|(user,set)|set.contains_key(*name)&&db.users[*user].registered()).count();
                json!({"name":if secret{"？？？"}else{name},"description":if secret{"隠し実績"}else{desc},"at":at,"total":total,"count":count})
            }).collect::<Vec<_>>();
            Ok(json!(awards))
        }
        _ => Err("unknown".into()),
    }
}
pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    if op == "stats.note" {
        return notes::save(db, uid, data);
    }
    registered(db, uid)?;
    let room = field(data, "id");
    if !play::public(db, room) || !db.stats.games.iter().any(|g| g.id == room) {
        return Err("公開対局の終了後に選択してください。".into());
    }
    let list = match op {
        "stats.star" => db.stats.stars.entry(uid.into()).or_default(),
        "stats.hall" if db.users[uid].admin() => &mut db.stats.hall,
        _ => return Err("この操作は使えません。管理者にご相談ください。".into()),
    };
    if data["active"] == true {
        list.insert(room.into());
    } else {
        list.remove(room);
    }
    Ok(json!({}))
}

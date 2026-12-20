use super::views::at_match;
use super::*;
use crate::social::visible;

pub(super) const PAGE: usize = 100;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct Search {
    term: String,
    kind: String,
    by: String,
    min_cards: usize,
    cards: usize,
    numeric_only: bool,
}

impl Search {
    fn parse(value: &Value) -> Result<Option<Self>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let mut search = serde_json::from_value::<Self>(value.clone())
            .map_err(|_| "検索条件を読み取れません。入力し直してください。")?;
        search.term = search.term.trim().to_ascii_uppercase();
        if search.term.len() > 512
            || search.min_cards > 512
            || search.cards > 512
            || !search
                .term
                .bytes()
                .all(|b| b.is_ascii_digit() || b"ATJQKX=|*^".contains(&b))
        {
            return Err(
                "数や札の並びを512文字以内で入力してください。例は1213、QK、6=2*3です。".into(),
            );
        }
        if !matches!(search.by.as_str(), "" | "self" | "other" | "bot" | "winner")
            || !matches!(
                search.kind.as_str(),
                "" | "play"
                    | "prime"
                    | "cut57"
                    | "revolution"
                    | "out"
                    | "joker"
                    | "factors"
                    | "afterDraw"
                    | "miss"
                    | "pass"
                    | "draw"
                    | "timeout"
                    | "transfer"
                    | "clear"
                    | "faces"
                    | "long"
            )
        {
            return Err("手の種類またはプレイヤーを選び直してください。".into());
        }
        Ok(Some(search))
    }

    fn find(&self, game: &Game, record: &Match, owner: &str) -> Option<Value> {
        let mut hits = Vec::new();
        let mut total = 0;
        for (index, m) in game.log.iter().enumerate() {
            let rank = game.rank.iter().position(|&s| s == m.seat)?;
            let player = record.players.get(rank)?;
            let acting = match self.by.as_str() {
                "self" => player == owner,
                "other" => player != owner,
                "bot" => player.starts_with("bot:"),
                "winner" => record.won(player),
                _ => true,
            };
            if !acting {
                continue;
            }
            let prev = index.checked_sub(1).and_then(|i| game.log.get(i));
            let played = match &m.action {
                Action::Play { cards, .. } => Some(cards),
                _ => None,
            };
            if self.min_cards > played.map_or(0, Vec::len)
                || (self.cards != 0 && self.cards != played.map_or(0, Vec::len))
            {
                continue;
            }
            if !self.term.is_empty() {
                let Some(cards) = played else { continue };
                if (m.value != self.term
                    || record
                        .hands
                        .binary_search_by_key(&(index + 1), |h| h.step)
                        .is_err())
                    && !cards
                        .iter()
                        .filter_map(|c| c.chars().next())
                        .eq(self.term.chars())
                    && m.action.notation() != self.term
                {
                    continue;
                }
            }
            let step = index + 1;
            let declared = || {
                record
                    .hands
                    .binary_search_by_key(&step, |h| h.step)
                    .ok()
                    .map(|i| &record.hands[i])
            };
            if self.numeric_only && declared().is_none() {
                continue;
            }
            let matches = match self.kind.as_str() {
                "play" => played.is_some(),
                "out" => m.out && !matches!(m.action, Action::Leave),
                "miss" => m.penalty,
                "draw" => matches!(m.action, Action::Draw),
                "pass" => matches!(m.action, Action::Pass),
                "timeout" => matches!(m.action, Action::Timeout),
                "transfer" => matches!(m.action, Action::Give { .. } | Action::Discard { .. }),
                "clear" => m.clear,
                "prime" => !m.penalty && declared().is_some_and(|h| h.prime),
                "cut57" => !m.penalty && declared().is_some_and(|h| h.cut),
                "revolution" => m.revolution != prev.is_some_and(|p| p.revolution),
                "joker" => {
                    !m.penalty
                        && played.is_some_and(|cards| {
                            cards.iter().any(|c| c.starts_with('X'))
                                || declared().is_some_and(|h| h.used_joker)
                        })
                }
                "factors" => {
                    !m.penalty
                        && matches!(&m.action, Action::Play{factors,..} if !factors.is_empty())
                }
                "afterDraw" => {
                    !m.penalty
                        && played.is_some()
                        && prev
                            .is_some_and(|p| p.seat == m.seat && matches!(p.action, Action::Draw))
                }
                "faces" => {
                    !m.penalty
                        && played.is_some_and(|cards| {
                            cards.len() >= 2
                                && cards.iter().all(|c| c.starts_with(['T', 'J', 'Q', 'K']))
                        })
                }
                "long" => !m.penalty && played.is_some_and(|cards| cards.len() >= 5),
                _ => true,
            };
            if matches {
                total += 1;
                if hits.len() < 20 {
                    hits.push(json!({"step":step,"player":rank,"text":m.text,"number":declared().map(|h|h.number.as_str()).unwrap_or_default(),"penalty":m.penalty}));
                }
            }
        }
        (total > 0).then(|| json!({"total":total,"hits":hits}))
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Filter {
    pub q: String,
    pub preset: String,
    pub players: i32,
    pub ranked: bool,
    pub casual: bool,
    pub against: String,
    pub outcome: String,
    pub custom: String,
    pub sort: String,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

impl Filter {
    pub(super) fn parse(data: &Value) -> Result<Self, String> {
        let mut f = match data.get("filter") {
            None => Self::default(),
            Some(value) => serde_json::from_value::<Self>(value.clone())
                .map_err(|_| "絞り込み条件を確認してください。")?,
        };
        f.q =
            f.q.trim()
                .strip_prefix('@')
                .unwrap_or(f.q.trim())
                .to_lowercase();
        if !matches!(f.sort.as_str(), "" | "old" | "turns")
            || !matches!(f.against.as_str(), "" | "bot" | "human")
            || !matches!(f.outcome.as_str(), "" | "won" | "lost" | "left")
            || !matches!(f.custom.as_str(), "" | "official" | "custom")
            || !(0..=16).contains(&f.players)
        {
            return Err("絞り込み条件を確認してください。".into());
        }
        Ok(f)
    }

    fn accepts(&self, game: &Match, owner: &str) -> bool {
        (self.preset.is_empty() || self.preset == game.preset)
            && (!self.ranked || game.ranked)
            && (!self.casual || !game.ranked)
            && (self.players == 0 || self.players as usize == game.players.len())
            && (self.custom.is_empty() || (self.custom == "official") == game.official)
            && self.start.is_none_or(|start| game.at >= start)
            && self.end.is_none_or(|end| game.at < end)
            && (self.against.is_empty()
                || (self.against == "bot") == game.players.iter().any(|p| p.starts_with("bot:")))
            && match self.outcome.as_str() {
                "won" => game.won(owner),
                "lost" => !game.won(owner) && !game.left.iter().any(|p| p == owner),
                "left" => game.left.iter().any(|p| p == owner),
                _ => true,
            }
    }
}

pub(super) fn history(db: &Db, uid: &str, data: &Value) -> Reply {
    let filter = Filter::parse(data)?;
    let all = data["scope"] == "all";
    let first_cards = match &data["firstCards"] {
        Value::Null => None,
        value => Some(
            value
                .as_u64()
                .filter(|n| (1..=864).contains(n))
                .ok_or("最初の場の枚数を1〜864の整数で入力してください。")? as usize,
        ),
    };
    let handle = field(data, "handle");
    if all && !handle.is_empty() {
        return Err("すべての対局ではユーザーIDを指定できません。".into());
    }
    let owner = if handle.is_empty() {
        uid
    } else {
        &db.users
            .values()
            .find(|u| u.handle == handle)
            .ok_or("ユーザーIDを確認してください。")?
            .id
    };
    let search = Search::parse(&data["search"])?;
    let since = if db.users[owner].registered() {
        day(db.users[owner].created)
    } else {
        day(now())
    };
    let mut result = vec![];
    let mut before = field(data, "before");
    let summary = |g: &Match| {
        db.stats
            .summaries
            .get(&g.id)
            .cloned()
            .or_else(|| play::turn_summary(db, &g.id))
            .unwrap_or_default()
    };
    let mut games: Vec<_> = db
        .stats
        .games
        .iter()
        .rev()
        .filter(|g| {
            let public = play::public(db, &g.id);
            if all {
                public
            } else {
                g.players.iter().any(|p| p == owner)
                    && day(g.at) >= since
                    && (owner == uid || g.ranked || (public && visible(db, uid, owner, "history")))
            }
        })
        .collect();
    match filter.sort.as_str() {
        "old" => games.reverse(),
        "turns" => games.sort_by_cached_key(|g| std::cmp::Reverse(summary(g).turns)),
        _ => {}
    }
    for g in games {
        if !before.is_empty() {
            if g.id == before {
                before = "";
            }
            continue;
        }
        if !filter.accepts(g, owner) {
            continue;
        }
        let public = play::public(db, &g.id);
        let summary = summary(g);
        if first_cards.is_some_and(|n| summary.fields.first().is_none_or(|f| f.cards != n)) {
            continue;
        }
        let place = |i: usize| g.places.get(i).copied().unwrap_or(i + 1);
        let players = g
            .players
            .iter()
            .enumerate()
            .map(|(i, u)| {
                let mut player = at_match(db, u, g.at);
                // A public replay should not turn a restricted personal history
                // into a searchable list of that user's casual games.
                if all
                    && !g.ranked
                    && db.users.get(u).is_some_and(User::registered)
                    && !visible(db, uid, u, "history")
                {
                    player = json!({"name":"非公開","id":"","handle":"","icon":""});
                }
                player["rank"] = json!(place(i));
                player["left"] = json!(g.left.contains(u));
                player["rating"] = json!(g.points.get(u));
                player["delta"] = json!(g.deltas.get(u));
                player
            })
            .collect::<Vec<_>>();
        // Match only the names this viewer may see, including anonymous guests.
        if !filter.q.is_empty()
            && !players.iter().any(|p| {
                ["name", "handle"]
                    .iter()
                    .any(|key| field(p, key).to_lowercase().contains(&filter.q))
            })
        {
            continue;
        }
        let found = if let Some(query) = &search {
            let Some(result) =
                play::finished_record(db, uid, &g.id).and_then(|game| query.find(&game, g, owner))
            else {
                continue;
            };
            result
        } else {
            Value::Null
        };
        result.push(json!({
            "id":g.id, "at":g.at, "rank":g.players.iter().position(|u|u==owner).map(place),
            "team":g.team, "won":g.won(owner), "players":players, "label":g.label,
            "preset":g.preset, "ranked":g.ranked, "official":g.official,
            "delta":g.deltas.get(owner), "rating":g.points.get(owner),
            "public":public,
            "bot":g.players.iter().any(|p|p.starts_with("bot:")), "search":found,
            "turns":summary.turns, "fields":summary.fields, "moreFields":summary.more_fields,
            "moves":g.plays, "left":g.left.iter().any(|u|u==owner)
        }));
        if result.len() == PAGE {
            break;
        }
    }
    Ok(Value::Array(result))
}

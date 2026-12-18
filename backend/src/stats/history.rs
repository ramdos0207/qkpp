use super::views::at_match;
use super::*;
use crate::social::visible;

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

pub(super) fn history(db: &Db, uid: &str, data: &Value) -> Reply {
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
    let search = Search::parse(&data["search"])?;
    let stars = db.stats.stars.get(uid);
    let mut counts: HashMap<&String, usize> = HashMap::new();
    for id in db.stats.stars.values().flatten() {
        *counts.entry(id).or_default() += 1;
    }
    let limit = if db.users[owner].registered() {
        day(db.users[owner].created)
    } else {
        day(now())
    };
    let mut result = vec![];
    for g in db.stats.games.iter().rev() {
        let public = play::public(db, &g.id);
        let hall = db.stats.hall.contains(&g.id);
        let votes = db
            .stats
            .votes
            .get(&g.id)
            .or_else(|| counts.get(&g.id))
            .copied()
            .unwrap_or(0);
        let starred = stars.is_some_and(|s| s.contains(&g.id));
        if archive {
            if !public || (!hall && votes == 0) {
                continue;
            }
        } else {
            if !g.players.iter().any(|p| p == owner) || day(g.at) < limit {
                continue;
            }
            if owner != uid && !g.ranked && (!public || !visible(db, uid, owner, "history")) {
                continue;
            }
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
        let names = g
            .players
            .iter()
            .map(|u| at_match(db, u, g.at))
            .collect::<Vec<_>>();
        result.push(json!({"id":g.id,"at":g.at,"rank":g.players.iter().position(|u|u==owner).map(|v|g.places.get(v).copied().unwrap_or(v+1)),
            "team":g.team,"won":g.won(owner),"players":names,"label":g.label,"preset":g.preset,"ranked":g.ranked,"official":g.official,
            "delta":g.deltas.get(owner),"rating":g.points.get(owner),"public":public,"hall":hall,"votes":votes,
            "bot":g.players.iter().any(|p|p.starts_with("bot:")),"search":found,
            "stars":starred,"moves":g.plays.unwrap_or(g.hands.len()),"left":g.left.iter().any(|u|u==owner)}));
    }
    Ok(json!(result))
}

//! Build filters, totals and short-card progress from the same visible records.
use super::*;
use std::collections::BTreeSet;

pub(super) const PAGE: usize = 36;

static TARGETS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    short_prime_groups()
        .filter_map(|group| group.into_iter().max())
        .collect()
});

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub number: String,
    pub prime: bool,
    pub first: i64,
    pub first_kind: String,
    pub last: i64,
    pub count: i64,
    pub hnp: bool,
    pub discovery: bool,
    pub kinds: BTreeSet<String>,
    pub recipes: BTreeSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Filter {
    digits: String,
    size: usize,
    cards: usize,
    exclude_played: bool,
    kind: String,
    order: String,
    offset: usize,
}

impl Filter {
    fn matches(&self, e: &Entry) -> bool {
        (self.size == 0 || e.number.len() == self.size)
            && (self.cards == 0 || e.recipes.iter().any(|r| r.len() == self.cards))
            && (!self.exclude_played || !e.hnp)
            && e.number.contains(&self.digits)
            && match self.kind.as_str() {
                "" | "all" => true,
                "discoveries" => e.discovery,
                "hnp" => e.hnp,
                "primes" => e.prime,
                "composites" => !e.prime && !matches!(e.number.as_str(), "0" | "1"),
                "missed" => e.prime && e.kinds.contains("seen") && !e.kinds.contains("play"),
                "studied" => e.prime && e.kinds.contains("learn") && !e.kinds.contains("play"),
                kind => e.kinds.contains(kind),
            }
    }
}

pub(crate) struct Index {
    entries: Vec<Entry>,
    missing: Vec<String>,
    total: usize,
}

impl Index {
    pub(super) fn new(mut entries: Vec<Entry>, confirmed: bool) -> Self {
        let mut pairs = TARGETS.clone();
        let total = pairs.len();
        if confirmed {
            for e in &entries {
                if e.prime && e.recipes.iter().any(|r| short_play(r)) {
                    pairs.remove(&e.number);
                }
            }
        }
        let mut missing = pairs.into_iter().collect::<Vec<_>>();
        missing.sort_by_key(|s| s.parse::<u32>().unwrap());
        entries.sort_unstable_by(|a, b| {
            (b.last, b.number.len(), &b.number).cmp(&(a.last, a.number.len(), &a.number))
        });
        Self {
            entries,
            missing,
            total,
        }
    }

    pub(super) fn project(&self, owner: Value, data: &Value) -> Reply {
        let mut out = json!({"owner":owner,"missing":self.missing,"total":self.total});
        match field(data, "view") {
            "" => out["entries"] = json!(self.entries),
            "sky" => {
                out["entries"] = json!([]);
                out["stars"] = Value::Array(
                    self.entries
                        .iter()
                        .filter(|e| !matches!(e.number.as_str(), "0" | "1"))
                        .map(|e| {
                            json!([
                                e.number,
                                e.prime,
                                e.first,
                                e.first_kind,
                                e.count,
                                e.hnp,
                                e.discovery
                            ])
                        })
                        .collect(),
                );
            }
            "summary" => {
                let mut sizes = BTreeSet::new();
                let mut cards = BTreeSet::new();
                let mut played = Vec::new();
                let (mut found, mut discoveries) = (0, 0);
                for e in &self.entries {
                    found += usize::from(e.hnp);
                    discoveries += usize::from(e.discovery);
                    sizes.insert(e.number.len());
                    for r in &e.recipes {
                        cards.insert(r.len());
                        if e.hnp && e.number.len() <= 8 && r.len() <= 4 && !r.contains('X') {
                            played.push((&e.number, r));
                        }
                    }
                }
                out["sizes"] = json!(sizes);
                out["cards"] = json!(cards);
                out["played"] = json!(played);
                out["found"] = json!(found);
                out["discoveries"] = json!(discoveries);
                out["matched"] = json!(self.entries.len());
                out["entries"] = json!(&self.entries[..PAGE.min(self.entries.len())]);
            }
            "page" => {
                let filter: Filter = serde_json::from_value(data["filter"].clone())
                    .map_err(|_| "図鑑の絞り込み条件を確認してください。")?;
                let mut rows: Vec<_> = self.entries.iter().filter(|e| filter.matches(e)).collect();
                match filter.order.as_str() {
                    "largest" => rows
                        .sort_unstable_by_key(|e| std::cmp::Reverse((e.number.len(), &e.number))),
                    "smallest" => rows.sort_unstable_by_key(|e| (e.number.len(), &e.number)),
                    "frequent" => rows.sort_by_key(|e| std::cmp::Reverse(e.count)),
                    _ => {}
                }
                out["matched"] = json!(rows.len());
                out["entries"] = json!(
                    rows.into_iter()
                        .skip(filter.offset)
                        .take(PAGE)
                        .collect::<Vec<_>>()
                );
            }
            _ => return Err("図鑑の表示方法を選び直してください。".into()),
        }
        Ok(out)
    }
}

pub(super) fn read(db: &Db, uid: &str, data: &Value) -> Reply {
    let all = data["scope"] == "all";
    let person = views::target(db, uid, data, "book")?;
    let mut entries = HashMap::new();
    for user in db.stats.logs.keys() {
        if !all && user != person {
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
            if !all && person != uid && !matches!(e.kind.as_str(), "play" | "seen" | "miss") {
                continue;
            }
            let item = entries.entry(&e.number).or_insert_with(|| Entry {
                number: e.number.clone(),
                prime: e.prime,
                first: e.at,
                first_kind: e.kind.clone(),
                ..Default::default()
            });
            if e.at < item.first {
                item.first = e.at;
                item.first_kind.clone_from(&e.kind);
            }
            item.last = item.last.max(e.at);
            item.count += 1;
            item.hnp |= e.hnp;
            item.discovery |= e.discovery;
            item.kinds.insert(e.kind.clone());
            if !e.cards.is_empty() && e.kind == "play" {
                item.recipes.insert(e.cards.clone());
            }
        }
    }
    Index::new(
        entries.into_values().collect(),
        all || db.users[person].registered() || db.users[person].deleted,
    )
    .project(social::identity(db, person), data)
}

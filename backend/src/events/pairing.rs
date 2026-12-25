//! A fixture is one pairing of two players or two clubs. Its tables are always
//! appended together. Derive each score directly from the tables so that
//! corrections, forfeits and server restarts cannot desynchronize totals.
use super::{Event, Table};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

struct Fixture<'a> {
    tables: &'a [Table],
    sides: &'a [String],
    wins: [usize; 2],
    winner: Option<&'a str>,
}

impl<'a> Fixture<'a> {
    fn new(tables: &'a [Table]) -> Self {
        let first = &tables[0];
        let sides = if first.clubs.is_empty() {
            &first.players
        } else {
            &first.clubs
        };
        let mut wins = [0; 2];
        for t in tables {
            if let Some(seat) = t.players.iter().position(|p| p == &t.winner) {
                wins[seat] += 1;
            }
        }
        let mut winner = wins
            .iter()
            .position(|&n| n > tables.len() / 2)
            .map(|idx| sides[idx].as_str());
        // If both players withdrew on the same board, that board awards no point.
        // Resolve equal club scores in draw order when all remaining boards close.
        if winner.is_none() && tables.iter().all(Table::complete) {
            winner = Some(&sides[usize::from(wins[1] > wins[0])]);
        }
        Self {
            tables,
            sides,
            wins,
            winner,
        }
    }
    fn view(&self) -> Value {
        let first = &self.tables[0];
        json!({
            "id":first.id,"round":first.round,"sides":self.sides,
            "tables":self.tables.iter().map(|t|&t.id).collect::<Vec<_>>(),
            "wins":self.wins[..self.sides.len()],"winner":self.winner.unwrap_or(""),
            "complete":self.tables.iter().all(Table::complete)
        })
    }
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Score {
    pub wins: usize,
    pub losses: usize,
    pub tie: usize,
    board_wins: usize,
    board_losses: usize,
    #[serde(skip)]
    reached: usize,
}

impl Event {
    fn fixtures(&self) -> impl Iterator<Item = Fixture<'_>> {
        self.tables
            .chunk_by(|a, b| !a.clubs.is_empty() && a.clubs == b.clubs && a.round == b.round)
            .map(Fixture::new)
    }
    pub(super) fn fixture_views(&self) -> Vec<Value> {
        self.fixtures().map(|f| f.view()).collect()
    }
    /// `players` stores player ids in singles, club ids in team events.
    /// Uncontested Swiss and knockout wins count toward the fixture score
    /// only. No individual board win is awarded for a bye.
    pub(super) fn ranked(&self) -> Vec<(&str, Score)> {
        let mut stats: HashMap<_, _> = self
            .players
            .iter()
            .map(|p| (p.as_str(), Score::default()))
            .collect();
        let fixtures: Vec<_> = self.fixtures().collect();
        for f in &fixtures {
            for (index, p) in f.sides.iter().enumerate() {
                let Some(score) = stats.get_mut(p.as_str()) else {
                    continue;
                };
                if f.sides.len() == 2 {
                    score.board_wins += f.wins[index];
                    score.board_losses += f.wins[1 - index];
                }
                if let Some(winner) = f.winner {
                    if p == winner {
                        score.wins += 1;
                        if self.mode == "knockout" {
                            score.reached = f.tables[0].round
                        }
                    } else {
                        score.losses += 1
                    }
                }
            }
        }
        for f in &fixtures {
            if let [a, b] = f.sides {
                for (p, other) in [(a, b), (b, a)] {
                    let tie = stats.get(other.as_str()).map_or(0, |s| s.wins);
                    if let Some(score) = stats.get_mut(p.as_str()) {
                        score.tie += tie;
                    }
                }
            }
        }
        let mut order: Vec<_> = self
            .players
            .iter()
            .map(|p| (p.as_str(), stats[p.as_str()]))
            .collect();
        // Stable order retains the original draw when every tiebreak is equal.
        order.sort_by_key(|(p, s)| {
            (
                self.withdrawn.iter().any(|u| u == p),
                Reverse((
                    s.reached,
                    s.wins,
                    if self.team_size > 1 { s.board_wins } else { 0 },
                    s.tie,
                )),
            )
        });
        order
    }
    pub(super) fn individual_scores(&self) -> Vec<(&str, Score)> {
        if self.team_size == 1 {
            return self.ranked();
        }
        let mut order: Vec<_> = self
            .players
            .iter()
            .filter_map(|id| self.team(id))
            .flat_map(|t| t.members.iter().map(String::as_str))
            .collect();
        let mut stats: HashMap<_, _> = order.iter().map(|p| (*p, Score::default())).collect();
        for t in self
            .tables
            .iter()
            .filter(|t| t.players.len() == 2 && !t.winner.is_empty())
        {
            for uid in &t.players {
                if let Some(score) = stats.get_mut(uid.as_str()) {
                    if *uid == t.winner {
                        score.wins += 1;
                    } else {
                        score.losses += 1;
                    }
                }
            }
        }
        order.sort_by_key(|p| (Reverse(stats[p].wins), stats[p].losses));
        order.into_iter().map(|p| (p, stats[p])).collect()
    }
    pub(super) fn pairs(&self) -> Vec<Vec<String>> {
        if self.mode == "swiss" {
            return self.swiss_pairs();
        }
        let mut users = if self.mode == "knockout" && self.round > 0 {
            self.fixtures()
                .filter(|f| f.tables[0].round == self.round)
                .filter_map(|f| f.winner.map(str::to_string))
                .collect()
        } else {
            self.players.clone()
        };
        if self.mode == "league" {
            return self.league_pairs(self.round);
        }
        users.retain(|u| !self.withdrawn.contains(u));
        if users.len() < 2 {
            return vec![];
        }
        let mut pairs = vec![];
        // Spread first-round byes across the bracket.
        let slots = users.len().next_power_of_two() / 2;
        let byes = slots * 2 - users.len();
        let mut users = users.into_iter();
        for i in 0..slots {
            let bye = (i + 1) * byes / slots > i * byes / slots;
            pairs.push(users.by_ref().take(if bye { 1 } else { 2 }).collect());
        }
        pairs
    }
    pub(super) fn league_pairs(&self, offset: usize) -> Vec<Vec<String>> {
        let mut users = self.players.clone();
        if users.len() % 2 == 1 {
            users.push(String::new());
        }
        let n = users.len();
        users[1..].rotate_right(offset % (n - 1));
        (0..n / 2)
            .filter_map(|i| {
                let a = &users[i];
                let b = &users[n - 1 - i];
                (!a.is_empty() && !b.is_empty()).then(|| vec![a.clone(), b.clone()])
            })
            .collect()
    }
    fn swiss_pairs(&self) -> Vec<Vec<String>> {
        let mut users: Vec<_> = self
            .ranked()
            .into_iter()
            .map(|(p, _)| p)
            .filter(|p| !self.withdrawn.iter().any(|u| u == p))
            .collect();
        let mut pairs = vec![];
        let mut history = HashSet::new();
        let mut rested = HashSet::new();
        for f in self.fixtures() {
            if let [a, b] = f.sides {
                history.insert((a.as_str(), b.as_str()));
                history.insert((b.as_str(), a.as_str()));
            } else {
                rested.insert(f.sides[0].as_str());
            }
        }
        if users.len() % 2 == 1 {
            let bye = users
                .iter()
                .rposition(|u| !rested.contains(u))
                .unwrap_or(users.len() - 1);
            pairs.push(vec![users.remove(bye).to_string()]);
        }
        while !users.is_empty() {
            let a = users.remove(0);
            let unseen = users.iter().position(|b| !history.contains(&(a, *b)));
            // If the tail of a score group would repeat an earlier match,
            // swap with the nearest earlier pairing when both new ones are fresh.
            if let Some(idx) = unseen {
                pairs.push(vec![a.into(), users.remove(idx).into()]);
            } else {
                let b = users.remove(0);
                let replacement =
                    pairs
                        .iter_mut()
                        .rev()
                        .filter(|p| p.len() == 2)
                        .find_map(|prev| {
                            [(a, b), (b, a)].into_iter().find_map(|(x, y)| {
                                if history.contains(&(prev[0].as_str(), x))
                                    || history.contains(&(prev[1].as_str(), y))
                                {
                                    return None;
                                }
                                let other = std::mem::replace(&mut prev[1], x.to_string());
                                Some(vec![other, y.to_string()])
                            })
                        });
                pairs.push(replacement.unwrap_or_else(|| vec![a.into(), b.into()]));
            }
        }
        pairs
    }
}

mod short;
use crate::Action;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Solution {
    pub best: Action,
    pub winning: Vec<Action>,
    pub line: Vec<Action>,
    pub winner: Option<usize>,
}

use crate::{
    cards::{assemble, rank, suit},
    Factor, Game,
};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const LIMIT: &str =
    "局面が大きく、必勝を証明できませんでした。手札・山札かジョーカーを減らしてください。";
const MAX_CARDS: usize = 16;
const MAX_STATES: usize = 12_000;
const MAX_NODES: usize = 120_000;

// Identities of different suits are interchangeable except in classic mode.
fn key(g: &Game) -> Vec<u8> {
    let encode = |s: &String| rank(s) + 16 * suit(s);
    let mut b = vec![g.turn as u8, g.revolution as u8, g.drew as u8];
    for h in &g.hands {
        let start = b.len();
        b.extend(h.iter().map(encode));
        b[start..].sort_unstable();
        b.push(0);
    }
    // All official presets use FIFO. A discarded card is simply behind
    // every remaining undealt card, even before the physical piles swap.
    b.extend(g.deck.iter().chain(&g.discard).map(encode));
    b.push(0);
    b.extend(g.pile.iter().map(encode));
    b.push(0);
    if let Some(f) = &g.field {
        b.extend(f.cards.iter().map(encode));
        b.extend([0, f.stair as u8]);
        b.extend(f.value.as_bytes());
    }
    b
}

#[derive(Default)]
struct Node {
    seat: usize,
    edges: Vec<(Action, usize)>,
    parents: Vec<usize>,
    finish: Vec<Action>,
    answer: Option<(usize, usize)>, // winner and distance
    losses: usize,
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Node>,
    ids: HashMap<Vec<u8>, usize>,
    frontier: VecDeque<Game>,
}

impl Graph {
    fn add(&mut self, g: Game) -> usize {
        let next = self.nodes.len();
        let id = *self.ids.entry(key(&g)).or_insert(next);
        if id == next {
            self.nodes.push(Node {
                seat: g.turn,
                ..Node::default()
            });
            self.frontier.push_back(g);
        }
        id
    }

    // Retrograde attractor. Starting at one-action wins, a position wins
    // when one successor wins, loses only after *every* successor loses.
    // Directed pass/draw cycles left over at exhaustion are true draws.
    fn propagate(&mut self) {
        let mut todo = VecDeque::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            n.losses = 0;
            n.answer = None;
            if !n.finish.is_empty() {
                n.answer = Some((n.seat, 1));
                todo.push_back(i);
            }
        }
        while let Some(id) = todo.pop_front() {
            let (winner, dist) = self.nodes[id].answer.unwrap();
            for edge in 0..self.nodes[id].parents.len() {
                let p = self.nodes[id].parents[edge];
                let parent = &mut self.nodes[p];
                if parent.answer.is_some() {
                    continue;
                }
                if winner != parent.seat {
                    parent.losses += 1;
                }
                if winner == parent.seat || parent.losses == parent.edges.len() {
                    parent.answer = Some((winner, dist + 1));
                    todo.push_back(p);
                }
            }
        }
    }

    fn answer(&self) -> Solution {
        let root = &self.nodes[0];
        let mut winning = root.finish.clone();
        let mut line = vec![];
        let mut id = 0;
        loop {
            let node = &self.nodes[id];
            if let Some(a) = node.finish.first() {
                line.push(a.clone());
                break;
            }
            let mut next = None;
            for (action, child) in &node.edges {
                let answer = self.nodes[*child].answer;
                if id == 0 && answer.is_some_and(|(w, _)| w == node.seat) {
                    winning.push(action.clone());
                }
                if next.is_none() && answer.map(|(w, d)| (w, d + 1)) == node.answer {
                    next = Some((action, *child));
                }
            }
            let Some((a, n)) = next else { break };
            line.push(a.clone());
            if node.answer.is_none() {
                break;
            }
            id = n;
        }
        Solution {
            best: line[0].clone(),
            winner: root.answer.map(|(w, _)| w),
            winning,
            line,
        }
    }
}

impl Game {
    pub fn solve(&self) -> Result<Solution, String> {
        if self.hands.len() != 2 || self.finished() || !self.settings.official() {
            return Err("未終局の2人用局面と公式プリセットを使ってください。".into());
        }
        if self.hands.iter().map(Vec::len).sum::<usize>()
            + self.remaining()
            + self.pile.len()
            + self.field.as_ref().map_or(0, |f| f.cards.len())
            > MAX_CARDS
        {
            return Err(LIMIT.into());
        }
        let mut graph = Graph::default();
        let mut budget = Budget {
            checks: 0,
            start: Instant::now(),
        };
        if let Some(proof) = short::prove(self, &mut budget)? {
            return Ok(proof);
        }
        graph.add(self.clone());
        let mut depth = 0;
        while !graph.frontier.is_empty() {
            depth += 1;
            let end = graph.nodes.len();
            for id in end - graph.frontier.len()..end {
                let mut g = graph.frontier.pop_front().unwrap();
                g.log.clear();
                let choices = Choices::generate(&g, id == 0, &mut budget)?;
                if !choices.finish.is_empty() {
                    graph.nodes[id].finish = choices.finish;
                    continue;
                }
                for action in choices.moves {
                    let mut child = g.clone();
                    child.act(g.turn, action.clone())?;
                    let target = graph.add(child);
                    graph.nodes[id].edges.push((action, target));
                    graph.nodes[target].parents.push(id);
                    if graph.nodes.len() > MAX_STATES {
                        return Err(LIMIT.into());
                    }
                }
            }
            graph.propagate();
            // Every shorter proof has been explored. A future layer cannot
            // improve the winner's distance or the loser's longest defence.
            if graph.nodes[0]
                .answer
                .is_some_and(|(_, distance)| distance <= depth)
            {
                break;
            }
        }
        Ok(graph.answer())
    }
}

struct Budget {
    checks: usize,
    start: Instant,
}
impl Budget {
    fn tick(&mut self) -> Result<(), String> {
        self.checks += 1;
        if self.checks > MAX_NODES || self.start.elapsed() > Duration::from_millis(1200) {
            Err(LIMIT.into())
        } else {
            Ok(())
        }
    }
}

struct Choices<'a> {
    g: &'a Game,
    root: bool,
    finish: Vec<Action>,
    moves: Vec<Action>,
    foul: [bool; MAX_CARDS + 1],
}

impl<'a> Choices<'a> {
    fn generate(g: &'a Game, root: bool, budget: &mut Budget) -> Result<Self, String> {
        let h = &g.hands[g.turn];
        let mut this = Self {
            g,
            root,
            finish: vec![],
            moves: vec![Action::Pass],
            foul: [false; MAX_CARDS + 1],
        };
        let classic = g.settings.preset == "classic";
        if !classic && !g.drew && g.remaining() > 0 {
            this.moves.push(Action::Draw);
        }
        // Give prime powers a chance before a long list of equivalent
        // one-turn answers fills the explanation budget.
        if !classic && h.len() >= 6 {
            for p in [2_u64, 3, 5, 7, 11, 13] {
                for e in 2..=24 {
                    let Some(n) = p.checked_pow(e) else { break };
                    let pattern = format!("{n}={p}^{e}").replace('1', "A");
                    if let Some(action) = assemble(h, &pattern) {
                        if action.used().len() == h.len() && this.push(action) {
                            return Ok(this);
                        }
                    }
                }
            }
        }
        // A memorized legal finish is also a proof, even for a large
        // hand whose full permutations would exceed the search bound.
        if h.len() >= 9 && !classic {
            for pattern in [
                "KKQ=2^4*29*283",
                "KKKQ=2^4*3*273569",
                "KKJQ=2^3*A64K89",
                "KKJK=29*452797",
                "KKQK=3*379*J549",
                "KQJK=683*A92J",
            ] {
                if let Some(action) = assemble(h, pattern) {
                    if action.used().len() == h.len() && this.push(action) {
                        return Ok(this);
                    }
                }
            }
        }
        let mut hand = h.clone();
        hand.sort_by_key(|c| std::cmp::Reverse(rank(c)));
        let mut row = vec![];
        let n = hand.len();
        for len in (1..=n).rev() {
            if g.field.as_ref().is_some_and(|f| f.cards.len() != len) {
                continue;
            }
            if !this.finish.is_empty() && len < n && n > 8 {
                break;
            }
            let result = permutations(
                &hand,
                0,
                &mut row,
                len,
                classic,
                budget,
                &mut |row, used, b| {
                    let cards: Vec<_> = row.iter().map(|(i, _)| hand[*i].clone()).collect();
                    let mut jokers = if classic {
                        vec![]
                    } else {
                        row.iter()
                            .filter_map(|(i, r)| (hand[*i] == "X").then_some(*r))
                            .collect::<Vec<_>>()
                    };
                    let solo = cards.len() == 1 && cards[0] == "X";
                    if !solo || jokers == [1] || classic {
                        let act = Action::Play {
                            cards: cards.clone(),
                            jokers: if solo { vec![] } else { jokers.clone() },
                            factors: vec![],
                        };
                        if this.push(act) {
                            return Ok(true);
                        }
                    }
                    if classic || len == n {
                        return Ok(false);
                    }
                    let value = join(row);
                    // Any extra count permits a deliberately false single-factor
                    // expression. Its only effect is the number of cards drawn.
                    let rest: Vec<_> = hand
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| used & (1 << i) == 0)
                        .map(|(_, s)| s.clone())
                        .collect();
                    for take in 1..=rest.len() {
                        if this.foul[len + take] {
                            continue;
                        }
                        let mut xs = jokers.clone();
                        xs.extend(rest[..take].iter().filter_map(|c| (c == "X").then_some(1)));
                        let f = Factor {
                            cards: rest[..take].to_vec(),
                            exponent: vec![],
                        };
                        this.push(Action::Play {
                            cards: cards.clone(),
                            jokers: xs,
                            factors: vec![f],
                        });
                    }
                    if rest.len() < 2 || value < 4 || prime(value) {
                        return Ok(false);
                    }
                    for extra in (2..=rest.len()).rev() {
                        if permutations(
                            &rest,
                            0,
                            &mut vec![],
                            extra,
                            false,
                            b,
                            &mut |nums, _, _| {
                                if let Some(factors) = split(&rest, nums, value) {
                                    jokers.truncate(
                                        row.iter().filter(|(i, _)| hand[*i] == "X").count(),
                                    );
                                    jokers.extend(
                                        nums.iter()
                                            .filter_map(|(i, r)| (rest[*i] == "X").then_some(*r)),
                                    );
                                    return Ok(this.push(Action::Play {
                                        cards: cards.clone(),
                                        jokers: jokers.clone(),
                                        factors,
                                    }));
                                }
                                Ok(false)
                            },
                        )? {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                },
            );
            if !this.finish.is_empty() && (result.is_err() || result == Ok(true)) {
                break;
            }
            result?;
        }
        Ok(this)
    }

    fn push(&mut self, action: Action) -> bool {
        let Ok(v) = self.g.evaluate(self.g.turn, &action) else {
            return false;
        };
        let len = action.used().len();
        if v.penalty {
            if self.foul[len] {
                return false;
            }
            self.foul[len] = true;
        } else if len == self.g.hands[self.g.turn].len() {
            if !self.finish.contains(&action) {
                self.finish.push(action);
            }
            return !self.root || self.finish.len() >= 64;
        }
        self.moves.push(action);
        false
    }
}

type Digit = (usize, u8);
fn permutations(
    hand: &[String],
    mask: usize,
    row: &mut Vec<Digit>,
    target: usize,
    classic: bool,
    budget: &mut Budget,
    visit: &mut impl FnMut(&[Digit], usize, &mut Budget) -> Result<bool, String>,
) -> Result<bool, String> {
    if row.len() == target {
        budget.tick()?;
        return visit(row, mask, budget);
    }
    let mut prev = 0;
    let first = if classic {
        row.last().map_or(0, |(i, _)| i + 1)
    } else {
        0
    };
    for (i, c) in hand.iter().enumerate().skip(first) {
        let r = rank(c);
        if mask & (1 << i) != 0 || (!classic && prev == r) {
            continue;
        }
        prev = r;
        let wildcard = r == 14 && !classic;
        for value in if wildcard {
            u8::from(row.is_empty())..=13
        } else {
            r..=r
        } {
            row.push((i, value));
            let done = permutations(hand, mask | (1 << i), row, target, classic, budget, visit)?;
            row.pop();
            if done {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn prime(n: u128) -> bool {
    if let Ok(small) = u64::try_from(n) {
        qk_math::prime_u64(small)
    } else {
        qk_math::is_prime(&n.into())
    }
}

// At most 16 physical cards, each at most two decimal digits.
fn join(row: &[Digit]) -> u128 {
    row.iter().fold(0, |n, (_, r)| {
        n * if *r >= 10 { 100 } else { 10 } + *r as u128
    })
}

// Different splittings of the same ordered physical RHS produce exactly
// the same successor. Keep one proof of the product for that ordering.
fn split(hand: &[String], row: &[Digit], target: u128) -> Option<Vec<Factor>> {
    if row.is_empty() {
        return (target == 1).then(Vec::new);
    }
    if row[0].1 == 0 {
        return None;
    }
    for i in 1..=row.len() {
        let p = join(&row[..i]);
        if p > target {
            break;
        }
        if p < 2 || !target.is_multiple_of(p) || !prime(p) {
            continue;
        }
        for j in i..=row.len() {
            let exp = if i == j {
                1
            } else {
                let e = join(&row[i..j]);
                if row[i].1 == 0 || e >= 128 {
                    break;
                }
                if e < 2 {
                    continue;
                }
                e as u32
            };
            let Some(power) = p.checked_pow(exp) else {
                break;
            };
            if !target.is_multiple_of(power) {
                continue;
            }
            if let Some(mut result) = split(hand, &row[j..], target / power) {
                let cards = |r: &[Digit]| r.iter().map(|(i, _)| hand[*i].clone()).collect();
                result.insert(
                    0,
                    Factor {
                        cards: cards(&row[..i]),
                        exponent: cards(&row[i..j]),
                    },
                );
                return Some(result);
            }
        }
    }
    None
}

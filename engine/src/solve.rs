mod factors;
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
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

const LIMIT: &str =
    "局面が大きく、必勝を証明できませんでした。手札・山札かジョーカーを減らしてください。";
const MAX_CARDS: usize = 16;
const MAX_STATES: usize = 12_000;
// Count both partial factor branches and materialized graph edges.
const MAX_NODES: usize = 180_000;

// Identities of different suits are interchangeable except in classic mode.
fn key(g: &Game) -> Vec<u8> {
    let encode = |s: &String| rank(s) + 16 * suit(s);
    let mut b = vec![
        g.turn as u8,
        g.revolution as u8,
        g.drew as u8,
        g.single_jokers as u8,
    ];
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
    pending: Option<Box<Game>>,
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
    handoff: Option<usize>,
}

impl Graph {
    // In a keep-turn puzzle every handoff has the same outcome. A single
    // terminal node records the loss without inventing an opponent move.
    fn handoff(&mut self, seat: usize) -> usize {
        *self.handoff.get_or_insert_with(|| {
            let id = self.nodes.len();
            self.nodes.push(Node {
                seat,
                ..Node::default()
            });
            id
        })
    }

    fn add(&mut self, g: Game) -> usize {
        let next = self.nodes.len();
        let id = *self.ids.entry(key(&g)).or_insert(next);
        if id == next {
            self.nodes.push(Node {
                seat: g.turn,
                pending: Some(Box::new(g)),
                ..Node::default()
            });
        }
        id
    }

    // Visit unresolved paths only. At layer d, a node reached in j actions
    // with a proof of length <= d-j is final: every shorter alternative
    // has already been examined. If another unresolved route transposes
    // into an unexpanded node, the pending game remains available.
    fn frontier(&self, depth: usize) -> Vec<usize> {
        let mut seen = vec![false; self.nodes.len()];
        let mut todo = VecDeque::from([(0usize, 0usize)]);
        seen[0] = true;
        let mut open = Vec::new();
        while let Some((id, steps)) = todo.pop_front() {
            let node = &self.nodes[id];
            if node.pending.is_some() {
                open.push(id);
                continue;
            }
            if node
                .answer
                .is_some_and(|(_, length)| steps + length <= depth)
            {
                continue;
            }
            for &(_, child) in &node.edges {
                if seen[child] {
                    continue;
                }
                if node.answer.is_some_and(|(w, _)| w == node.seat)
                    && self.nodes[child]
                        .answer
                        .is_some_and(|(w, _)| w != node.seat)
                {
                    continue;
                }
                seen[child] = true;
                todo.push_back((child, steps + 1));
            }
        }
        open
    }

    // Retrograde attractor. Starting at one-action wins, a position wins
    // when one successor wins, loses only after *every* successor loses.
    // Directed pass/draw cycles left over at exhaustion are true draws.
    fn propagate(&mut self) {
        let mut todo = VecDeque::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            n.losses = 0;
            n.answer = None;
            if self.handoff == Some(i) {
                n.answer = Some((n.seat, 0));
                todo.push_front(i);
            } else if !n.finish.is_empty() {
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

struct Actions {
    moves: Vec<Action>,
    finish: Vec<Action>,
}

// For official two-seat puzzles the candidate list depends only on the
// acting hand, field and draw constraints. Different deck orders and
// opponents therefore share the expensive enumeration, never the result.
fn choice_key(g: &Game) -> Vec<u8> {
    let available = g.remaining().min(if g.settings.preset == "beginner" {
        1
    } else {
        g.hands[g.turn].len()
    });
    let mut key = vec![
        g.revolution as u8,
        (g.drew && available > 0) as u8,
        available as u8,
    ];
    key.extend(g.hands[g.turn].iter().map(|c| rank(c) + 16 * suit(c)));
    key[3..].sort_unstable();
    key.push(0);
    key.push(g.single_jokers as u8);
    if let Some(f) = &g.field {
        key.extend([f.stair as u8, f.cards.len() as u8]);
        key.extend_from_slice(f.value.as_bytes());
    }
    key
}

impl Game {
    pub fn solve(&self) -> Result<Solution, String> {
        self.solve_with_turn_limit(self.single_turn())
    }

    /// The starting seat must go out before the opponent gets a turn.
    /// Draws and plays that retain the turn can extend the solution.
    pub fn solve_in_turn(&self) -> Result<Solution, String> {
        self.solve_with_turn_limit(true)
    }

    fn solve_with_turn_limit(&self, keep_turn: bool) -> Result<Solution, String> {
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
        let mut cache = HashMap::new();
        let mut stored = 0;
        loop {
            let frontier = graph.frontier(depth);
            if frontier.is_empty() {
                break;
            }
            depth += 1;
            for id in frontier {
                let mut g = *graph.nodes[id].pending.take().unwrap();
                g.log.clear();
                let key = choice_key(&g);
                let actions = match cache.get(&key) {
                    Some(known) => Rc::clone(known),
                    None => {
                        let choices = Choices::generate(&g, id == 0, &mut budget)?;
                        let actions = Rc::new(Actions {
                            moves: if choices.finish.is_empty() {
                                choices.moves
                            } else {
                                vec![]
                            },
                            finish: choices.finish,
                        });
                        let size = actions.moves.len() + actions.finish.len();
                        if size <= 512 && stored + size <= MAX_NODES / 4 {
                            stored += size;
                            cache.insert(key, actions.clone());
                        }
                        actions
                    }
                };
                if !actions.finish.is_empty() {
                    graph.nodes[id].finish = actions.finish.clone();
                    continue;
                }
                let mut distinct = HashSet::new();
                for action in &actions.moves {
                    budget.tick()?;
                    let mut child = g.clone();
                    child.act(g.turn, action.clone())?;
                    let target = if keep_turn && child.turn != self.turn {
                        graph.handoff(child.turn)
                    } else {
                        graph.add(child)
                    };
                    if !distinct.insert(target) {
                        continue;
                    }
                    graph.nodes[id].edges.push((action.clone(), target));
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
        if self.checks > MAX_NODES
            || self.start.elapsed()
                > Duration::from_millis(if cfg!(debug_assertions) { 12000 } else { 1200 })
        {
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
    max_foul: usize,
}

/// A small one-turn search for post-game explanations. Only a completed
/// enumeration can establish that there was no legal, non-penalty play.
pub(crate) fn example_play(g: &Game) -> Result<Option<Action>, String> {
    let hand = g.hands[g.turn].len();
    let width = g.field.as_ref().map_or(hand, |f| f.cards.len());
    // Larger semiprimes can require a separate, expensive divisor search.
    if !g.settings.official() || hand > MAX_CARDS || g.settings.preset == "semiprime" && width > 4 {
        return Err(LIMIT.into());
    }
    let mut budget = Budget {
        checks: MAX_NODES - 768,
        start: Instant::now(),
    };
    let choices = Choices::generate(g, false, &mut budget)?;
    Ok(choices.finish.into_iter().chain(choices.moves).find(|a| {
        matches!(a, Action::Play { .. }) && g.evaluate(g.turn, a).is_ok_and(|v| !v.penalty)
    }))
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
            max_foul: g.remaining().min(if g.settings.preset == "beginner" {
                1
            } else {
                MAX_CARDS
            }),
        };
        // A penalty with no available cards is indistinguishable from a
        // pass. Other wrong declarations only differ by the draw count.
        this.foul[0] = true;
        let classic = g.settings.preset == "classic";
        let ordinary = !classic && g.settings.preset != "semiprime";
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
        sort_cards(&mut hand);
        let no_prime_end = hand
            .iter()
            .all(|c| matches!(rank(c), 2 | 4 | 5 | 6 | 8 | 10 | 12));
        let sum_three = !hand.iter().any(|c| c == "X")
            && hand
                .iter()
                .map(|c| rank(c) as usize)
                .sum::<usize>()
                .is_multiple_of(3);
        let prior = g.field.as_ref().map(|f| f.value.parse::<u128>().ok());
        let mut row = vec![];
        let n = hand.len();
        for len in (1..=n).rev() {
            if g.field.as_ref().is_some_and(|f| f.cards.len() != len) {
                continue;
            }
            if !this.finish.is_empty() && len < n && n > 8 {
                break;
            }
            if ordinary
                && g.field.is_none()
                && len >= 5
                && n - len < 2
                && (no_prime_end || len == n && sum_three)
            {
                // Neither a short special nor an equation with two RHS
                // cards fits, and every plain permutation is composite.
                if !this.foul[len.min(this.max_foul)] {
                    this.push(Action::Play {
                        cards: hand[..len].to_vec(),
                        jokers: vec![],
                        factors: vec![],
                    });
                }
                continue;
            }
            let result = permutations(
                &hand,
                0,
                &mut row,
                len,
                classic,
                budget,
                &mut |row, used, b| {
                    let value = join(row);
                    // No choice of factors can change the width or ordering
                    // of its LHS. Leave special lone jokers to the game.
                    if !(classic || len == 1 && hand[row[0].0] == "X")
                        && prior.is_some_and(|p| {
                            p.is_none_or(|v| if g.revolution { value >= v } else { value <= v })
                        })
                    {
                        return Ok(false);
                    }
                    let cards: Vec<_> = row.iter().map(|(i, _)| hand[*i].clone()).collect();
                    let mut jokers = if classic {
                        vec![]
                    } else {
                        row.iter()
                            .filter_map(|(i, r)| (hand[*i] == "X").then_some(*r))
                            .collect::<Vec<_>>()
                    };
                    let solo = cards.len() == 1 && cards[0] == "X";
                    if (!solo || jokers == [1] || classic)
                        && (!ordinary
                            || solo
                            || !this.foul[len.min(this.max_foul)]
                            || value == 57
                            || value == 1729
                            || prime(value))
                    {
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
                    // Any extra count permits a deliberately false single-factor
                    // expression. Its only effect is the number of cards drawn.
                    let rest: Vec<_> = hand
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| used & (1 << i) == 0)
                        .map(|(_, s)| s.clone())
                        .collect();
                    for take in 1..=rest.len() {
                        if this.foul[(len + take).min(this.max_foul)] {
                            continue;
                        }
                        let mut xs = jokers.clone();
                        xs.extend(rest[..take].iter().filter_map(|c| (c == "X").then_some(1)));
                        let f = Factor {
                            cards: rest[..take].to_vec(),
                            ..Default::default()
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
                    factors::enumerate(&rest, value, b, &mut |nums| {
                        if let Some(factors) = split(&rest, nums, value) {
                            jokers.truncate(row.iter().filter(|(i, _)| hand[*i] == "X").count());
                            jokers.extend(
                                nums.iter()
                                    .filter_map(|(i, r)| (rest[*i] == "X").then_some(*r)),
                            );
                            return this.push(Action::Play {
                                cards: cards.clone(),
                                jokers: jokers.clone(),
                                factors,
                            });
                        }
                        false
                    })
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
            let paid = len.min(self.max_foul);
            if self.foul[paid] {
                return false;
            }
            self.foul[paid] = true;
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

// Trying joker substitutions in the innermost permutation loop avoids
// spending the entire budget on one choice whose digit sum is 0 mod 3.
fn sort_cards(hand: &mut [String]) {
    hand.sort_by_key(|c| std::cmp::Reverse(rank(c) % 14));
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

struct Exponent<'a> {
    value: u32,
    levels: Vec<&'a [Digit]>,
    rest: &'a [Digit],
}

// Try omitting the exponent or spelling it from a prefix of the remaining
// cards. After a level n, the next exponent is at most floor(log_n(limit)).
fn exponents(row: &[Digit], limit: u32) -> Vec<Exponent<'_>> {
    let mut choices = vec![Exponent {
        value: 1,
        levels: vec![],
        rest: row,
    }];
    if limit < 2 || row.first().is_some_and(|d| d.1 == 0) {
        return choices;
    }
    for end in 1..=row.len() {
        let n = join(&row[..end]);
        if n > u128::from(limit) {
            break;
        }
        if n < 2 {
            continue;
        }
        let n = n as u32;
        for mut upper in exponents(&row[end..], limit.ilog(n)) {
            upper.value = n.pow(upper.value);
            upper.levels.insert(0, &row[..end]);
            choices.push(upper);
        }
    }
    choices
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
        for exp in exponents(&row[i..], target.ilog(p)) {
            let power = p.pow(exp.value);
            if !target.is_multiple_of(power) {
                continue;
            }
            if let Some(mut result) = split(hand, exp.rest, target / power) {
                let cards = |r: &[Digit]| r.iter().map(|(i, _)| hand[*i].clone()).collect();
                let mut levels = exp.levels.into_iter().map(cards);
                result.insert(
                    0,
                    Factor {
                        cards: cards(&row[..i]),
                        exponent: levels.next().unwrap_or_default(),
                        tower: levels.collect(),
                    },
                );
                return Some(result);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    // Deliberately expand even the alternatives to an already proved
    // result. This is a small, slow oracle for the pruning and memoization.
    fn exhaustive(game: Game) -> Option<Solution> {
        let mut graph = Graph::default();
        graph.add(game);
        let mut budget = Budget {
            checks: 0,
            start: Instant::now(),
        };
        let mut id = 0;
        while id < graph.nodes.len() {
            if graph.nodes.len() > 256 {
                return None;
            }
            let mut g = *graph.nodes[id].pending.take().unwrap();
            g.log.clear();
            let choices = Choices::generate(&g, id == 0, &mut budget).ok()?;
            if !choices.finish.is_empty() {
                graph.nodes[id].finish = choices.finish;
            } else {
                for action in choices.moves {
                    let mut child = g.clone();
                    child.act(g.turn, action.clone()).unwrap();
                    let target = graph.add(child);
                    graph.nodes[id].edges.push((action, target));
                    graph.nodes[target].parents.push(id);
                }
            }
            id += 1;
        }
        graph.propagate();
        Some(graph.answer())
    }

    #[test]
    fn bounded_solutions_match_full_small_graphs_for_every_preset() {
        let mut rng = StdRng::seed_from_u64(61);
        for preset in ["standard", "beginner", "composite", "semiprime", "classic"] {
            let mut compared = 0;
            for _ in 0..24 {
                let mut hand = |n| {
                    (0..n)
                        .map(|_| {
                            let r = b"A23456789TJQKX"[rng.gen_range(0..14)] as char;
                            if r == 'X' {
                                "X".to_string()
                            } else {
                                format!("{r}{}", b"shdc"[rng.gen_range(0..4)] as char)
                            }
                        })
                        .collect::<Vec<_>>()
                };
                let hands = vec![hand(2), hand(2)];
                let deck = hand(usize::from(preset != "classic"));
                let mut g = Game::position(
                    Settings::preset(preset),
                    hands,
                    deck,
                    None,
                    rng.gen_range(0..2),
                    rng.gen(),
                )
                .unwrap();
                let Some(reference) = exhaustive(g.clone()) else {
                    continue;
                };
                let fast = g.solve().unwrap();
                assert_eq!(fast.winner, reference.winner, "{g:?}");
                assert_eq!(fast.line.len(), reference.line.len(), "{g:?}");
                for step in fast.line {
                    g.act(g.turn, step).unwrap();
                }
                assert_eq!(g.rank.first().copied(), reference.winner);
                compared += 1;
            }
            assert!(compared >= 16, "only {compared} compact {preset} games");
        }
    }
}

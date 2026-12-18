//! Rank-pattern matching over a seat's view. The strategy supplies patterns,
//! assigns their priorities and decides which combinations can be chained.
use super::*;
use crate::cards;
use std::collections::HashSet;

struct Match {
    action: Action,
    ranks: u128,
    number: String,
    text: String,
    score: Option<i32>,
    width: usize,
    used: usize,
    mask: i32,
    free: i32,
    counts: [i32; 15],
}

#[derive(Default)]
pub(super) struct Book {
    hand: Vec<String>,
    counts: [usize; 15],
    ranks: u128,
    matches: Vec<Match>,
    bound: Option<(String, bool)>,
    endings: HashSet<u128>,
    repeat: u128,
    extensions: Vec<(char, String, usize)>,
    preview: bool,
    sampled: Vec<i32>,
    sample_pool: Option<Vec<String>>,
    forms_added: bool,
    analysis_added: bool,
    loaded: HashSet<String>,
    order: Vec<String>,
}

fn signature<'a>(cards: impl IntoIterator<Item = &'a String>) -> u128 {
    cards
        .into_iter()
        .map(|c| 1u128 << (8 * cards::rank(c)))
        .sum()
}
const SYMBOLS: &str = "0A23456789TJQKX";
const UNDERFLOW: u128 = 0x80808080808080808080808080808080;

impl Book {
    fn reset(&mut self, sim: &Simulation, draw: bool) -> Option<i32> {
        let pos = &sim.root.pos;
        let mut hand: Vec<String> = pos.seats[sim.root.turn()]
            .hand
            .iter()
            .map(|&id| pos.cards[id].clone())
            .collect();
        if draw {
            match pos.deck.first().or_else(|| pos.discard.first()) {
                Some(id) if pos.cards[*id] != "?" => hand.push(pos.cards[*id].clone()),
                _ => hand.clear(),
            }
        }
        self.ranks = signature(&hand);
        self.hand = hand;
        self.preview = draw;
        self.counts.fill(0);
        for c in &self.hand {
            self.counts[cards::rank(c) as usize] += 1;
        }
        self.bound = None;
        self.matches.clear();
        self.endings.clear();
        self.repeat = 0;
        self.extensions.clear();
        self.loaded.clear();
        self.order.clear();
        Some(self.hand.len() as i32)
    }

    fn add(&mut self, text: &str, wild: bool) {
        if self.matches.len() >= 5000
            || self.endings.len() >= 5000
            || text.len() > 128
            || text.is_empty()
        {
            return;
        }
        let mut count = self.counts;
        let mut missing = false;
        for b in text.bytes() {
            if matches!(b, b'=' | b'*' | b'^') {
                continue;
            }
            let Some(mut r) = SYMBOLS.find(char::from(b)) else {
                return;
            };
            if count[r] == 0 && wild {
                r = 14
            }
            if count[r] == 0 {
                missing = true;
                break;
            }
            count[r] -= 1;
        }
        if missing {
            for (face, pair, min_width) in &self.extensions {
                let available = |c| self.counts[SYMBOLS.find(c).unwrap()] > 0;
                if text.len() >= *min_width
                    && text.contains(*face)
                    && !available(*face)
                    && pair.chars().all(available)
                {
                    self.insert(&text.replacen(*face, pair, 1));
                    break;
                }
            }
            return;
        }
        self.insert(text);
    }

    fn insert(&mut self, pattern: &str) {
        let Some(action) = cards::assemble(&self.hand, pattern) else {
            return;
        };
        let Action::Play {
            cards: main,
            jokers,
            ..
        } = &action
        else {
            return;
        };
        let width = main.len();
        if width == 0 || width > 128 {
            return;
        }
        let text = action.notation();
        let mut xs = jokers.as_slice();
        // Literal wildcards in games without declarations retain their symbol.
        let number = cards::number(main, &mut xs, 10)
            .map(|n| n.to_string())
            .unwrap_or_else(|_| cards::chars(main));
        let used = action.used();
        let ranks = signature(used.iter().copied());
        let mut counts = [0; 15];
        for c in used.iter() {
            counts[cards::rank(c) as usize] += 1
        }
        let mut mask = 0;
        let mut free = 0;
        for (r, &n) in counts.iter().enumerate() {
            if self.counts[r] > n as usize {
                free |= 1 << r;
            }
            if n > 0 {
                mask |= 1 << r;
            }
        }
        let used = used.len();
        self.endings.insert(ranks);
        if let Some((bound, smaller)) = &self.bound {
            let order = (number.len(), &number).cmp(&(bound.len(), bound));
            if order.is_eq() || order.is_lt() != *smaller {
                return;
            }
        }
        self.matches.push(Match {
            action,
            ranks,
            number,
            text,
            score: None,
            width,
            used,
            mask,
            free,
            counts,
        });
    }

    // Each rank occupies one byte. Any high bit signals an unavailable card.
    fn cover(&self, first: usize, second: i32, times: i32) -> Option<i32> {
        if self.hand.len() > 127 {
            return Some(-1);
        }
        let mut rest = self.ranks.wrapping_sub(self.matches.get(first)?.ranks);
        if second >= 0 {
            rest = rest.wrapping_sub(self.matches.get(second as usize)?.ranks);
        }
        if rest & UNDERFLOW != 0 {
            return Some(-1);
        }
        for _ in 0..=times.clamp(0, 16) {
            if rest == 0 || self.endings.contains(&rest) {
                return Some(1);
            }
            if self.repeat == 0 {
                break;
            }
            rest = rest.wrapping_sub(self.repeat);
            if rest & UNDERFLOW != 0 {
                break;
            }
        }
        Some(0)
    }

    // Keep different widths represented even when one width dominates the book.
    // When restricting the response width, keep other widths for later leads.
    fn shortlist(&mut self, limit: usize, width: usize) -> i32 {
        self.matches.retain(|m| {
            (width == 0 || m.width == width) && (!self.preview || m.used == self.hand.len())
        });
        if self.matches.len() > limit {
            let mut seen = [0; 129];
            self.matches.sort_by_cached_key(|m| {
                seen[m.width] += 1;
                (seen[m.width], std::cmp::Reverse(m.width))
            });
            self.matches.truncate(limit);
        }
        let mut seen = HashSet::new();
        self.matches.retain(|m| seen.insert(m.text.clone()));
        if width == 0 {
            self.endings = self.matches.iter().map(|m| m.ranks).collect();
        }
        self.matches.len() as i32
    }

    fn publish(&mut self, table: &Table, out: &mut Vec<Choice>, limit: usize) -> Option<i32> {
        if self.preview {
            return None;
        }
        let mut ranked = self
            .matches
            .iter()
            .filter(|m| m.score.is_some())
            .collect::<Vec<_>>();
        ranked.sort_by_key(|m| (std::cmp::Reverse(m.score), &m.text));
        let start = out.len();
        for m in ranked
            .into_iter()
            .take(limit.min(MAX_CHOICES.saturating_sub(start)))
        {
            out.push(Choice {
                input: table.action_input(table.turn(), m.action.clone()).ok()?,
                number: m.number.clone(),
                plan: m.score?,
                ..Default::default()
            });
        }
        Some((out.len() - start) as i32)
    }

    fn shuffle(
        &mut self,
        sim: &mut Simulation,
        width: usize,
        out: &mut Vec<Choice>,
    ) -> Option<i32> {
        if self.order.is_empty() {
            self.order = self.hand.clone()
        }
        if self.preview || width == 0 || width > 128 || out.len() >= MAX_CHOICES {
            return None;
        }
        self.order.shuffle(&mut sim.rng);
        let cards = self.order.get(..width)?.to_vec();
        let jokers: Vec<_> = cards
            .iter()
            .filter(|c| *c == "X")
            .map(|_| sim.rng.gen_range(1..=13))
            .collect();
        let number = cards::number(&cards, &mut jokers.as_slice(), 10)
            .ok()?
            .to_string();
        let input = sim
            .root
            .action_input(
                sim.root.turn(),
                Action::Play {
                    cards,
                    jokers,
                    factors: vec![],
                },
            )
            .ok()?;
        out.push(Choice {
            input,
            number,
            guess: true,
            ..Default::default()
        });
        Some(out.len() as i32 - 1)
    }

    fn sample_counts(&mut self, sim: &mut Simulation, view: &Value, mask: i32, draw: bool) {
        let pool = self.sample_pool.get_or_insert_with(|| sim.pool.clone());
        pool.shuffle(&mut sim.rng);
        let mut hidden = pool.iter();
        let mut matches = |card: &Value| {
            let name = if card == "?" {
                hidden.next().map_or("", String::as_str)
            } else {
                string(card)
            };
            i32::from(mask & (1 << cards::rank(name)) != 0)
        };
        self.sampled = items(&view["hands"])
            .iter()
            .map(|h| items(h).iter().map(|card| matches(&card["card"])).sum())
            .collect();
        if let Some(next) = items(&view["deck"])
            .first()
            .or_else(|| items(&view["discard"]).first())
            .filter(|_| draw)
        {
            let extra = matches(next);
            for count in &mut self.sampled {
                *count += extra;
            }
        }
    }
}

impl Search {
    pub(super) fn book_query(
        &mut self,
        key: i32,
        a: i32,
        b: i32,
        text: &str,
        buffer: &mut Vec<u8>,
    ) -> Option<i32> {
        let sim = &mut self.simulation;
        let book = &mut self.book;
        let i = a as usize;
        let mut put = |s: &str| {
            *buffer = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
            Some(buffer.len() as i32)
        };
        if matches!(key, 36 | 42)
            && !items(&self.view["actions"])
                .iter()
                .any(|action| action["id"] == "play")
        {
            return None;
        }
        match key {
            26 => put(sim.settings.as_ref().map_or("", |s| {
                if a != 0 || s.official() {
                    &s.preset
                } else {
                    "configured"
                }
            })),
            27 if !book.forms_added => {
                book.forms_added = true;
                let moves =
                    forms::choices(&sim.root, &self.view, sim.forms, self.level, &mut sim.rng);
                self.choices.extend(
                    moves
                        .into_iter()
                        .take(MAX_CHOICES.saturating_sub(self.choices.len())),
                );
                Some(self.choices.len() as i32)
            }
            28 if !book.analysis_added => {
                book.analysis_added = true;
                let Some(settings) = &sim.settings else {
                    return Some(0);
                };
                if !settings.official() || sim.root.pos.seats[sim.root.turn()].hand.len() > 16 {
                    return Some(0);
                }
                let game = standard::public_position(&self.view, settings.clone()).ok()?;
                for (plan, c) in crate::advice::strategy::known(&game, self.level)
                    .into_iter()
                    .take(i.min(32).min(MAX_CHOICES - self.choices.len()))
                    .rev()
                {
                    self.choices.insert(
                        0,
                        Choice {
                            input: sim.root.action_input(game.turn, c.action).ok()?,
                            number: c.value,
                            plan,
                            ..Default::default()
                        },
                    );
                }
                Some(self.choices.len() as i32)
            }
            29 => book.reset(sim, a != 0),
            30 => {
                for p in text.split_ascii_whitespace() {
                    book.add(p, b != 0)
                }
                Some(book.matches.len() as i32)
            }
            31 if book.loaded.insert(text.to_owned()) => {
                for (level, p) in vm::patterns(text)? {
                    if i32::from(*level) <= b {
                        book.add(p, p.len() > 1)
                    }
                }
                Some(book.matches.len() as i32)
            }
            32 => Some(book.matches.len() as i32),
            33 => {
                let m = book.matches.get(i)?;
                Some(match b {
                    0 => m.width as i32,
                    1 => m.used as i32,
                    2 => m.mask,
                    3 => m.free,
                    4 => i32::from(
                        matches!(&m.action, Action::Play{factors,..} if !factors.is_empty()),
                    ),
                    _ => *m.counts.get(b.checked_sub(5)? as usize)?,
                })
            }
            34 => put(&book.matches.get(i)?.number),
            35 => {
                book.matches.get_mut(i)?.score = Some(b);
                Some(0)
            }
            36 => book.publish(&sim.root, &mut self.choices, i),
            37 => book.cover(i, b >> 8, b & 255),
            38 => {
                let (from, to) = text.split_once('=')?;
                if book.extensions.len() >= 8
                    || to.len() > 4
                    || to.is_empty()
                    || from.len() != 1
                    || !from.chars().chain(to.chars()).all(|c| SYMBOLS.contains(c))
                {
                    return None;
                }
                book.extensions
                    .push((from.chars().next()?, to.to_owned(), b as usize));
                Some(0)
            }
            39 => {
                if text.len() > 128 {
                    return None;
                }
                book.repeat = text.bytes().try_fold(0_u128, |n, c| {
                    Some(n + (1u128 << (8 * SYMBOLS.find(char::from(c))?)))
                })?;
                Some(0)
            }
            40 => {
                book.sample_counts(sim, &self.view, a, b != 0);
                Some(0)
            }
            41 => book.sampled.get(i).copied(),
            42 => book.shuffle(sim, i, &mut self.choices),
            43 => {
                self.choices.pop()?;
                Some(0)
            }
            44 => {
                self.choices.get_mut(i)?.replies = b;
                Some(0)
            }
            45 => put(&self.choices.get(i)?.number),
            46 => Some(
                self.choices
                    .get(i)?
                    .input
                    .cards
                    .get("cards")
                    .map_or(0, Vec::len) as i32,
            ),
            47 => {
                let c = self.choices.get_mut(i)?;
                c.guess = true;
                c.number = text.to_owned();
                Some(0)
            }
            48 if !book.preview => {
                let a = &book.matches.get(i)?.action;
                let input = sim.root.action_input(sim.root.turn(), a.clone()).ok()?;
                Some(*input.cards.get("cards")?.get(b as usize)? as i32)
            }
            49 => Some(book.shortlist(i, b as usize)),
            50 => Some(
                book.matches
                    .get(i)?
                    .counts
                    .iter()
                    .enumerate()
                    .filter(|(r, _)| b & (1 << r) != 0)
                    .map(|(_, n)| n)
                    .sum(),
            ),
            51 => {
                book.bound = Some((text.to_owned(), b != 0));
                Some(0)
            }
            52 => {
                sim.forms = forms::Options {
                    groups_only: a != 0,
                    prefer_width: b != 0,
                };
                Some(0)
            }
            _ => None,
        }
    }
}

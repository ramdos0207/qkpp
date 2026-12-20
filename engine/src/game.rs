use crate::{
    cards::{chars, valid},
    events::Table,
    Action, Field, MoveRecord, Settings, View,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

type Hand = Vec<String>;
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Opening {
    hands: Vec<Hand>,
    deck: VecDeque<String>,
    field: Option<Field>,
    turn: usize,
    revolution: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    single_turn: bool,
    seed: u64,
    #[serde(default)]
    previous: Vec<usize>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Game {
    pub settings: Settings,
    #[serde(skip)]
    pub(crate) archived_rules: Option<crate::events::ArchivedRules>,
    pub hands: Vec<Hand>,
    pub turn: usize,
    pub field: Option<Field>,
    pub deck: VecDeque<String>,
    pub discard: VecDeque<String>,
    pub rank: Vec<usize>,
    pub left: Vec<usize>,
    pub passed: Vec<usize>,
    pub revolution: bool,
    pub drew: bool,
    pub log: Vec<MoveRecord>,
    pub(crate) single_jokers: usize,
    pub(crate) pile: Vec<String>,
    // Mirror the numeric preset's per-seat public hand mask across projections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) revealed: Vec<String>,
    pub(crate) reverse: bool,
    #[serde(default)]
    pub(crate) seed: u64,
    opening: Opening,
}

impl Game {
    pub fn new(settings: Settings, players: usize, first: Option<usize>) -> Result<Self, String> {
        Self::new_round(settings, players, first, &[])
    }

    /// Start a rematch with the previous ranking as public rule input.
    /// Entries are zero-based seat indices, in finishing order.
    pub fn new_round(
        settings: Settings,
        players: usize,
        first: Option<usize>,
        previous: &[usize],
    ) -> Result<Self, String> {
        Self::deal(
            settings,
            players,
            first,
            previous,
            &mut crate::default_rng(),
        )
    }

    pub(crate) fn deal(
        settings: Settings,
        players: usize,
        first: Option<usize>,
        previous: &[usize],
        rng: &mut impl Rng,
    ) -> Result<Self, String> {
        settings.validate()?;
        if players < 2 || first.is_some_and(|i| i >= players) {
            return Err("人数または先手が不正です。2人以上で席を確認してください。".into());
        }
        if !previous.is_empty() && !complete_ranking(players, previous) {
            return Err("前局の順位が不正です。参加者と席順を確認してください。".into());
        }

        Table::deal(&settings, players, rng.gen(), first, previous)?.opening(settings)
    }
    pub fn initial_turn(&self) -> usize {
        self.opening.turn
    }
    pub(crate) fn single_turn(&self) -> bool {
        self.opening.single_turn
    }
    pub fn previous(&self) -> &[usize] {
        &self.opening.previous
    }
    pub fn position(
        settings: Settings,
        hands: Vec<Hand>,
        deck: Hand,
        field: Option<Field>,
        turn: usize,
        revolution: bool,
    ) -> Result<Self, String> {
        Self::position_with_turn_limit(settings, hands, deck, field, turn, revolution, false)
    }

    /// In a single-turn puzzle the other seat can own the field but never plays.
    pub fn position_with_turn_limit(
        settings: Settings,
        mut hands: Vec<Hand>,
        deck: Hand,
        field: Option<Field>,
        turn: usize,
        revolution: bool,
        single_turn: bool,
    ) -> Result<Self, String> {
        settings.validate()?;
        let playing = if single_turn {
            if hands.len() != 2 || turn != 0 {
                return Err("手番を渡せない詰めは2人用です。第1席を手番にしてください。".into());
            }
            // Older positions may still include the unused hand.
            hands[1].clear();
            &hands[..1]
        } else {
            &hands[..]
        };
        if hands.len() < 2
            || turn >= hands.len()
            || playing.iter().any(|h| h.is_empty() || h.len() > 128)
            || deck.len() > 1024
            || !hands.iter().flatten().chain(&deck).all(|c| valid(c))
        {
            return Err(
                "手札か山札が不正です。各席に1〜128枚の札を配り、手番を選んでください。".into(),
            );
        }

        let mut game = Self::open(
            settings,
            Opening {
                hands,
                deck: deck.into(),
                field: None,
                turn,
                revolution,
                single_turn,
                seed: crate::default_rng().gen(),
                previous: vec![],
            },
        );
        if let Some(f) = field {
            if f.seat >= game.hands.len() || f.seat == turn || !f.cards.iter().all(|c| valid(c)) {
                return Err("場が不正です。手番以外の人を選び、札を確認してください。".into());
            }
            // Reconstruct the public value from the cards; never trust an
            // editor-supplied integer. A composite field may have lost factors.
            let v = game.evaluate(
                f.seat,
                &Action::Play {
                    cards: f.cards,
                    jokers: f.jokers,
                    factors: vec![],
                },
            )?;
            game.field = Some(v.field.clone());
            game.opening.field = Some(v.field);
        }
        Ok(game)
    }

    fn open(settings: Settings, opening: Opening) -> Self {
        Self {
            settings,
            archived_rules: None,
            hands: opening.hands.clone(),
            deck: opening.deck.clone(),
            field: opening.field.clone(),
            turn: opening.turn,
            revolution: opening.revolution,
            reverse: false,
            seed: opening.seed,
            drew: false,
            discard: VecDeque::new(),
            rank: vec![],
            left: vec![],
            passed: vec![],
            log: vec![],
            single_jokers: 0,
            opening,
            pile: vec![],
            revealed: vec![],
        }
    }

    pub fn team(&self) -> bool {
        false
    }
    pub fn no_draw(&self) -> bool {
        self.settings.is_classic()
    }
    pub fn finished(&self) -> bool {
        self.rank.len() == self.hands.len()
    }
    pub fn active(&self, seat: usize) -> bool {
        seat < self.hands.len()
            && !self.rank.contains(&seat)
            && !self.left.contains(&seat)
            && !self.log.iter().any(|m| m.seat == seat && m.disqualified)
    }

    pub fn remaining(&self) -> usize {
        self.deck.len()
            + if self.refill() == 0 {
                0
            } else {
                self.discard.len()
            }
    }

    pub(crate) fn refill(&self) -> i32 {
        match self.settings.refill.as_str() {
            "none" => 0,
            "shuffle" => 2,
            _ => 1,
        }
    }
    pub fn act(&mut self, seat: usize, action: Action) -> Result<(), String> {
        self.act_with_trace(seat, action, &mut vec![])
    }
    pub(crate) fn act_with_trace(
        &mut self,
        seat: usize,
        action: Action,
        trace: &mut Vec<String>,
    ) -> Result<(), String> {
        if self.finished() || self.log.len() >= 2048 {
            return Err("この対局は終了しています。".into());
        }
        let mut t = Table::from_board(self)?;
        match action {
            Action::Leave => t.leave(seat)?,
            Action::Timeout if seat == self.turn => t.timeup(0)?,
            _ => t.simulate(seat, action, trace)?,
        }
        t.project_move(self)?;
        if self.single_turn() && !self.finished() && self.turn != self.opening.turn {
            self.rank = vec![self.turn, self.opening.turn];
        }
        Ok(())
    }
    pub(crate) fn set_seed(&mut self, seed: u64, previous: Vec<usize>) {
        self.seed = seed;
        self.opening.seed = seed;
        self.opening.previous = previous;
    }
    pub(crate) fn at(&self, index: usize) -> Self {
        self.replay(index, |_| {})
    }

    pub(crate) fn replay(&self, index: usize, mut visit: impl FnMut(&Self)) -> Self {
        let mut game = Self::open(self.settings.clone(), self.opening.clone());
        game.archived_rules.clone_from(&self.archived_rules);
        visit(&game);

        for record in self.log.iter().take(index) {
            if game.act(record.seat, record.action.clone()).is_err() {
                break;
            }
            visit(&game);
        }
        game
    }
    /// Copy a finished game's exact state at an earlier operation. Replaying
    /// the recorded effects also restores the RNG stream, passes and draw
    /// availability. The original history remains untouched.
    pub fn branch(&self, index: usize) -> Result<Self, String> {
        if !self.finished() || index >= self.log.len() {
            return Err("終局した対局から、決着する前の手順を選んでください。".into());
        }
        let game = self.at(index);
        if game.finished() {
            return Err("この局面では決着しています。前の手順を選んでください。".into());
        }
        Ok(game)
    }

    /// Reconstruct a read-only policy input from the same public JSON that
    /// the active seat receives. The draw pile comprises placeholders only.
    /// All operations must still be submitted to the authoritative game.
    pub fn from_public(
        settings: Settings,
        mut view: View,
        previous: &[usize],
    ) -> Result<Self, String> {
        settings.validate()?;
        let n = view.hands.len();
        let seat = view.turn;
        let max_cards = n.saturating_mul(128).saturating_add(216).max(64 * 216);
        if view.finished
            || n < 2
            || seat >= n
            || view.hands[seat].is_empty()
            || view.hands[seat].iter().any(|c| !valid(c))
            || view.remaining > max_cards
            || view.single_jokers > view.log.len().saturating_add(1)
            || view
                .rank
                .iter()
                .chain(&view.left)
                .any(|&i| i >= n || i == seat)
            || view.passed.iter().any(|&i| i >= n)
            || view.give_to.is_some_and(|i| {
                i >= n || i == seat || view.left.contains(&i) || view.rank.contains(&i)
            })
            || view.team && n != 4
            || !previous.is_empty() && !complete_ranking(n, previous)
            || view.log.iter().any(|r| {
                r.seat >= n
                    || r.disqualified && (r.seat == seat || view.give_to == Some(r.seat))
                    || r.give_to.is_some_and(|i| i >= n || i == r.seat)
                    || r.lead_to.is_some_and(|i| i >= n || !r.clear)
                    || r.draw_to.is_some_and(|i| i >= n)
            })
            || view.field.as_ref().is_some_and(|f| {
                f.seat >= n
                    || f.cards.is_empty()
                    || f.cards.len() > 128
                    || !f.cards.iter().all(|c| valid(c))
            })
        {
            return Err("手番プレイヤーの公開情報を確認してください。".into());
        }
        for (i, h) in view.hands.iter_mut().enumerate() {
            if i != seat && !settings.open_hands {
                // Even a finished game's full view must not reveal returned cards.
                h.fill("?".into());
            }
            if h.len() > max_cards || h.iter().any(|c| c != "?" && !valid(c)) {
                return Err("公開手札の枚数と形式を確認してください。".into());
            }
        }
        for row in &mut view.log {
            if row.seat != seat {
                row.drawn.fill("?".into());
                row.text = row.notation();
            }
        }
        // Older views have only the log. Draws and another seat's departure
        // do not interrupt the current player's consecutive turns.
        let logged = view
            .log
            .iter()
            .rev()
            .filter(|r| !matches!(r.action, Action::Draw | Action::Leave))
            .take_while(|r| r.seat == seat && r.value == "X" && !r.penalty && !r.disqualified)
            .count();
        let single_jokers = if settings.is_classic() { 0 } else { logged };

        Ok(Self::policy_input(
            settings,
            view,
            previous.to_vec(),
            single_jokers,
        ))
    }
    fn policy_input(
        settings: Settings,
        view: View,
        previous: Vec<usize>,
        single_jokers: usize,
    ) -> Self {
        let mut game = Self::open(
            settings,
            Opening {
                hands: view.hands,
                deck: vec!["?".into(); view.remaining].into(),
                field: view.field,
                turn: view.turn,
                revolution: view.revolution,
                single_turn: false,
                seed: 0,
                previous,
            },
        );
        if !game.settings.open_hands {
            game.revealed = game
                .hands
                .iter()
                .enumerate()
                .map(|(i, hand)| {
                    if i == game.turn || hand.iter().all(|c| c == "?") {
                        String::new()
                    } else {
                        hand.iter()
                            .map(|c| if c == "?" { '0' } else { '1' })
                            .collect()
                    }
                })
                .collect();
        }
        game.rank = view.rank;
        game.left = view.left;
        game.passed = view.passed;
        game.drew = view.drew;
        game.reverse = view.reverse;
        game.log = view.log;
        game.single_jokers = single_jokers;
        game
    }

    /// Read-only policy input for post-game review and simulations.
    pub fn bot_position(&self) -> Self {
        let mut game = Self::policy_input(
            self.settings.clone(),
            self.redact(Some(self.turn), false),
            self.opening.previous.clone(),
            self.single_jokers,
        );
        game.archived_rules.clone_from(&self.archived_rules);
        game
    }
    pub fn view(&self, seat: Option<usize>, delay: usize) -> View {
        if delay > 0 && !self.finished() {
            return self
                .at(self.log.len().saturating_sub(delay))
                .redact(seat, false);
        }
        self.redact(seat, self.finished())
    }

    pub(crate) fn redact(&self, seat: Option<usize>, reveal: bool) -> View {
        let open = self.settings.open_hands;
        let hands = self
            .hands
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if reveal || open || Some(i) == seat {
                    h.clone()
                } else {
                    let marks = self.revealed.get(i).map_or(&[][..], |s| s.as_bytes());
                    h.iter()
                        .enumerate()
                        .map(|(j, c)| {
                            if marks.get(j) == Some(&b'1') {
                                c.clone()
                            } else {
                                "?".into()
                            }
                        })
                        .collect()
                }
            })
            .collect();
        let mut log = self.log.clone();
        if !reveal {
            for row in &mut log {
                if Some(row.seat) != seat {
                    row.drawn.fill("?".into());
                    row.text = row.notation();
                }
            }
        }
        let (give_to, can_discard) = (None, false);
        View {
            single_jokers: self.single_jokers,
            give_to,
            can_discard,
            team: self.team(),
            reverse: self.reverse,
            no_draw: self.no_draw(),
            turn: self.turn,
            rank: self.rank.clone(),
            left: self.left.clone(),
            passed: self.passed.clone(),
            hands,
            field: self.field.clone(),
            revolution: self.revolution,
            drew: self.drew,
            remaining: self.remaining(),
            finished: self.finished(),
            log,
        }
    }

    pub fn score_sheet(&self, names: &[String]) -> String {
        let name = |i: usize| {
            names
                .get(i)
                .map(|s| s.replace([':', '\n', '\r'], " "))
                .unwrap_or_else(|| format!("席{}", i + 1))
        };
        let mut lines: Vec<_> = self
            .opening
            .hands
            .iter()
            .enumerate()
            .map(|(i, h)| format!("{}:({})", name(i), chars(h)))
            .collect();
        for (i, row) in self.log.iter().enumerate() {
            if i > 0 && self.log[i - 1].action == Action::Draw && self.log[i - 1].seat == row.seat {
                lines.last_mut().unwrap().push_str(&row.text);
            } else {
                lines.push(format!("{}:{}", name(row.seat), row.text));
            }
        }
        lines.join("\n")
    }
}

fn complete_ranking(players: usize, previous: &[usize]) -> bool {
    if players != previous.len() {
        return false;
    }
    let mut seen = vec![false; players];
    previous
        .iter()
        .all(|&seat| seat < players && !std::mem::replace(&mut seen[seat], true))
}

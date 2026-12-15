use crate::{
    cards::{chars, rank, valid},
    rules::{self, decide, resolve, DrawFor, Policy, Verdict},
    Action, Field, MoveRecord, Settings, SystemRule, View,
};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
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
    seed: u64,
    #[serde(default)]
    setup: rules::Setup,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Game {
    pub settings: Settings,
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
    pub(crate) reverse: bool,
    #[serde(default)]
    extra_used: bool,
    opening: Opening,
    effects: Vec<i32>,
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
        let setup = rules::setup(&settings, players, previous)?;
        let deck = settings.make_deck()?;
        let size = resolve(&settings, Policy::HandSize, &[])? as usize;
        let base = players
            .checked_mul(size.max(1))
            .ok_or("札が足りません。人数を減らしてください。")?;
        let needed = base
            .checked_add(setup.extras.iter().map(|(_, n)| n).sum::<usize>())
            .ok_or("札が足りません。追加枚数を減らしてください。")?;
        let copies = decide(
            &settings,
            Policy::Decks,
            &[
                players as i32,
                deck.len() as i32,
                i32::try_from(needed)
                    .map_err(|_| "人数分の札を配れません。人数を減らしてください。")?,
            ],
        ) as usize;
        let total = copies
            .checked_mul(deck.len())
            .ok_or("札が多すぎます。デッキ数を減らしてください。")?;
        if total < needed {
            return Err("人数分の札がありません。デッキ数を増やしてください。".into());
        }
        let mut all: Vec<_> = deck.into_iter().cycle().take(total).collect();
        all.shuffle(rng);
        let mut hands = vec![vec![]; players];
        for (i, c) in all
            .drain(..if size == 0 { total } else { base })
            .enumerate()
        {
            hands[i % players].push(c);
        }
        for &(seat, n) in &setup.extras {
            hands[seat].extend(all.drain(..n));
            if hands[seat].len() > 128 {
                return Err("手札が多すぎます。追加後に128枚以内にしてください。".into());
            }
        }
        for &seat in &setup.no_joker {
            for index in 0..hands[seat].len() {
                if hands[seat][index] != "X" {
                    continue;
                }
                if let Some(c) = all.iter_mut().find(|c| *c != "X") {
                    std::mem::swap(&mut hands[seat][index], c);
                } else {
                    let Some((i, j)) = hands
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !setup.no_joker.contains(i))
                        .find_map(|(i, h)| h.iter().position(|c| c != "X").map(|j| (i, j)))
                    else {
                        return Err(
                            "ジョーカーを交換できません。通常の札を増やしてください。".into()
                        );
                    };
                    hands[seat][index] = std::mem::replace(&mut hands[i][j], "X".into());
                }
            }
        }
        let mut turn = setup
            .first
            .or(first)
            .unwrap_or_else(|| rng.gen_range(0..players));
        turn = first_seat(&settings, &hands, turn)?;
        let mut game = Self::open(
            settings,
            Opening {
                hands,
                deck: all.into(),
                field: None,
                turn,
                revolution: false,
                seed: rng.gen(),
                setup,
            },
        );
        if game.settings.has_rule(SystemRule::Exchange) && !previous.is_empty() {
            game.exchange(previous)?;
        }
        Ok(game)
    }

    pub(crate) fn previous(&self) -> &[usize] {
        &self.opening.setup.previous
    }

    pub fn exchange(&mut self, previous: &[usize]) -> Result<(), String> {
        if !self.settings.has_rule(SystemRule::Exchange)
            || !self.log.is_empty()
            || !complete_ranking(self.hands.len(), previous)
        {
            return Err("交換できません。前局の順位と交換ルールを確認してください。".into());
        }
        // A custom exchange or opening-seat hook may fail. Work on a
        // separate hand list until every answer has been validated.
        let mut hands = self.hands.clone();
        let mut strength = [0; 15];
        // Evaluate every rank, even absent ranks, so the module never
        // learns the deal. A rejected weight leaves the hands untouched.
        let order = if self.settings.has_rule(SystemRule::ExchangeOrder) {
            Policy::ExchangeOrder
        } else {
            Policy::Strength
        };
        for (i, cell) in strength.iter_mut().enumerate().skip(1) {
            *cell = resolve(&self.settings, order, &[i as i32])?;
        }
        for h in &mut hands {
            h.sort_by_key(|c| strength[rank(c) as usize]);
        }
        for i in 0..previous.len() / 2 {
            let a = previous[i];
            let b = previous[previous.len() - 1 - i];
            let n = (resolve(
                &self.settings,
                Policy::Exchange,
                &[i as i32, previous.len() as i32],
            )? as usize)
                .min(hands[a].len())
                .min(hands[b].len());
            if n == 0 {
                continue;
            }
            let at = hands[b].len() - n;
            let high = hands[b].split_off(at);
            let low = hands[a].drain(..n).collect::<Hand>();
            hands[a].extend(high);
            hands[b].extend(low);
        }
        self.turn = first_seat(&self.settings, &hands, self.turn)?;
        self.hands = hands;
        self.opening.setup.previous = previous.to_vec();
        self.opening.hands.clone_from(&self.hands);
        self.opening.turn = self.turn;
        Ok(())
    }

    pub fn position(
        settings: Settings,
        hands: Vec<Hand>,
        deck: Hand,
        field: Option<Field>,
        turn: usize,
        revolution: bool,
    ) -> Result<Self, String> {
        settings.validate()?;
        if hands.len() < 2
            || turn >= hands.len()
            || hands.iter().any(|h| h.is_empty() || h.len() > 128)
            || deck.len() > 1024
            || !hands.iter().flatten().chain(&deck).all(|c| valid(c))
        {
            return Err(
                "手札か山札が不正です。各席に1〜128枚の札を配り、手番を選んでください。".into(),
            );
        }
        let setup = rules::setup(&settings, hands.len(), &[])?;
        let mut game = Self::open(
            settings,
            Opening {
                hands,
                deck: deck.into(),
                field: None,
                turn,
                revolution,
                seed: crate::default_rng().gen(),
                setup,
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
            game.single_jokers = usize::from(v.field.value == "X");
            game.field = Some(v.field.clone());
            game.opening.field = Some(v.field);
        }
        Ok(game)
    }

    fn open(settings: Settings, opening: Opening) -> Self {
        Self {
            settings,
            hands: opening.hands.clone(),
            deck: opening.deck.clone(),
            field: opening.field.clone(),
            turn: opening.turn,
            revolution: opening.revolution,
            reverse: opening.setup.reverse,
            extra_used: false,
            drew: false,
            discard: VecDeque::new(),
            rank: vec![],
            left: vec![],
            passed: vec![],
            log: vec![],
            single_jokers: usize::from(opening.field.as_ref().is_some_and(|f| f.value == "X")),
            opening,
            pile: vec![],

            effects: vec![],
        }
    }

    pub fn team(&self) -> bool {
        self.opening.setup.team
    }
    pub fn no_draw(&self) -> bool {
        self.opening.setup.no_draw
            || decide(&self.settings, Policy::Draw, &[0, 0, 1]) == 0
            || rules::forbidden(self, self.opening.setup.forbid) & 1 != 0
    }

    pub fn finished(&self) -> bool {
        self.rank.len() == self.hands.len()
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
        self.opening
            .setup
            .refill
            .unwrap_or_else(|| decide(&self.settings, Policy::Refill, &[]))
    }

    fn order(&self, flags: i32) -> i32 {
        let bits = decide(&self.settings, Policy::Turn, &[flags]);
        self.opening
            .setup
            .lock_pass
            .map_or(bits, |enabled| (bits & !1) | enabled as i32)
    }

    fn draw(&mut self, seat: usize, n: usize) -> Hand {
        let mut drawn = vec![];
        for _ in 0..n {
            if self.deck.is_empty() && self.refill() != 0 {
                std::mem::swap(&mut self.deck, &mut self.discard);
                if self.refill() == 2 {
                    let seed = self.opening.seed ^ self.log.len() as u64;
                    self.deck
                        .make_contiguous()
                        .shuffle(&mut StdRng::seed_from_u64(seed));
                }
            }
            let Some(c) = self.deck.pop_front() else {
                break;
            };
            self.hands[seat].push(c.clone());
            drawn.push(c);
        }
        drawn
    }

    fn active(&self, seat: usize) -> bool {
        !self.rank.contains(&seat) && !self.left.contains(&seat)
    }

    pub fn act(&mut self, seat: usize, action: Action) -> Result<(), String> {
        if self.finished() || seat >= self.hands.len() || !self.active(seat) {
            return Err("この席の対局は終了しました。観戦してください。".into());
        }
        if seat != self.turn && action != Action::Leave {
            return Err("他の人の手番です。自分の手番までお待ちください。".into());
        }
        let mut give_to = None;
        let verdict = match &action {
            Action::Play { .. } => {
                let mut hand: Vec<_> = self.hands[seat].iter().collect();
                for c in action.used() {
                    let Some(i) = hand.iter().position(|x| *x == c) else {
                        return Err("手札にない札があります。札を選び直してください。".into());
                    };
                    hand.swap_remove(i);
                }
                Some(self.evaluate(seat, &action)?)
            }
            Action::Give { cards } | Action::Discard { cards } => {
                let (recipient, can_discard) = self.extra_options();
                let allowed = if matches!(action, Action::Give { .. }) {
                    give_to = recipient;
                    recipient.is_some()
                } else {
                    can_discard
                };
                if !allowed || cards.len() != 1 || !self.hands[seat].contains(&cards[0]) {
                    return Err(
                        "この操作はできません。ルールを確認して手札から1枚選んでください。".into(),
                    );
                }
                None
            }
            Action::Draw
                if decide(
                    &self.settings,
                    Policy::Draw,
                    &[
                        self.drew as i32,
                        self.no_draw() as i32,
                        self.remaining() as i32,
                    ],
                ) == 0 =>
            {
                return Err("この手番では引けません。札を出すかパスしてください。".into())
            }
            _ => None,
        };
        self.apply(seat, action, verdict, give_to, None);
        Ok(())
    }

    // After validation this transition is infallible. Reuse it for both
    // replay and live play so the two cannot diverge on a penalty or refill.
    fn apply(
        &mut self,
        seat: usize,
        action: Action,
        verdict: Option<Verdict>,
        mut give_to: Option<usize>,
        replay: Option<(i32, Option<usize>)>,
    ) {
        let mut flags = 0;
        let mut value = String::new();
        let mut drawn = vec![];
        let mut extra_draw = None;
        let mut penalty = false;
        let mut out = false;
        let mut clear = false;
        let mut lead_to = None;
        if let Some(v) = verdict {
            penalty = v.penalty;
            value = v.field.value.clone();
            let used = action.used();
            if penalty {
                flags = v.flags & rules::PENALTY_MASK;
                let count = rules::penalty_size(&self.settings, flags, used.len());
                drawn = self.draw(seat, count);
                self.pass(seat);
            } else {
                flags = v.flags;
                // This effect sees the deck from before the play. Cards
                // about to be discarded or cleared are not yet available.
                if let Some(mut d) = v.draw_for {
                    d.count = self.draw(d.seat, d.count).len();
                    extra_draw = Some(d);
                }
                for c in used {
                    if let Some(i) = self.hands[seat].iter().position(|x| x == c) {
                        self.hands[seat].remove(i);
                    }
                }
                let order = self.order(flags);
                if order & 1 == 0 {
                    self.passed.clear();
                }
                self.single_jokers = if value == "X" {
                    self.single_jokers + 1
                } else {
                    0
                };
                if let Some(old) = self.field.take() {
                    self.pile.extend(old.cards);
                }
                if let Action::Play { factors, .. } = &action {
                    for factor in factors {
                        self.discard
                            .extend(factor.cards.iter().chain(&factor.exponent).cloned());
                    }
                }
                self.field = Some(v.field);
                self.revolution ^= flags & rules::FLIP != 0;
                self.reverse ^= order & 2 != 0;
                out = self.hands[seat].is_empty();
                if out {
                    self.rank.push(seat);
                }
            }
        } else {
            match action {
                Action::Draw => {
                    drawn = self.draw(seat, 1);
                    self.drew = true;
                }
                Action::Give { ref cards } | Action::Discard { ref cards } => {
                    self.extra_used = true;
                    if let Some(i) = self.hands[seat].iter().position(|c| c == &cards[0]) {
                        let card = self.hands[seat].remove(i);
                        if matches!(action, Action::Give { .. }) {
                            // Older logs always used the next active seat.
                            let target = give_to.unwrap_or_else(|| self.neighbor(seat));
                            give_to = Some(target);
                            self.hands[target].push(card);
                        } else {
                            self.discard.push_back(card);
                        }
                    }
                }
                Action::Leave => self.left.push(seat),
                _ => self.pass(seat),
            }
        }
        if !matches!(
            action,
            Action::Draw | Action::Give { .. } | Action::Discard { .. }
        ) {
            if seat == self.turn {
                self.drew = false;
                self.extra_used = false;
            }
            let active = self.hands.len() - self.rank.len() - self.left.len();
            if self.settings.has_rule(SystemRule::FirstWin)
                && !self.team()
                && action != Action::Leave
            {
                let kind = match action {
                    Action::Play { .. } if penalty => 8,
                    Action::Play { .. } => 2,
                    Action::Pass => 3,
                    Action::Timeout => 4,
                    _ => unreachable!(),
                };
                let custom = self
                    .settings
                    .modules
                    .iter()
                    .any(|m| m.replaces == Some(SystemRule::FirstWin));
                // Only a custom policy needs its answer saved. Existing
                // firstWin logs predate this bit and use the bundled policy.
                let end_now = if let Some((stored, _)) = replay.filter(|_| custom) {
                    stored & rules::EARLY_END != 0
                } else {
                    resolve(
                        &self.settings,
                        Policy::FirstWin,
                        &[
                            out as i32,
                            self.rank.len() as i32,
                            active as i32,
                            kind,
                            (self.log.len() + 1) as i32,
                        ],
                    ) == Ok(1)
                };
                if end_now {
                    flags |= rules::EARLY_END;
                }
            }
            let end = decide(
                &self.settings,
                Policy::End,
                &[
                    active as i32,
                    out as i32,
                    flags,
                    self.team() as i32,
                    (action == Action::Leave) as i32,
                ],
            );
            // An immediate cut still moves the table to the discard pile
            // on a winning play. Ending the game alone is not a cut.
            if end != 0 && decide(&self.settings, Policy::Clear, &[flags, 0]) != 0 {
                clear = self.clear_table().is_some();
            }
            if end == 2 {
                self.rank = if action == Action::Leave {
                    vec![(seat + 1) % 4, (seat + 3) % 4, (seat + 2) % 4, seat]
                } else {
                    vec![seat, (seat + 2) % 4, (seat + 1) % 4, (seat + 3) % 4]
                };
            } else if end == 1 {
                let mut rest: Vec<_> = (0..self.hands.len()).filter(|i| self.active(*i)).collect();
                rest.sort_by_key(|i| {
                    (
                        if flags & rules::END != 0 && *i == seat {
                            0
                        } else {
                            1
                        },
                        self.hands[*i].len(),
                    )
                });
                self.rank.extend(rest);
                self.rank.extend(self.left.iter().rev());
            } else {
                let order = self.order(flags);
                if order & 4 != 0 {
                    self.pass(self.next(seat));
                }
                clear = self.field.as_ref().is_some_and(|f| {
                    let complete = (0..self.hands.len())
                        .all(|i| !self.active(i) || i == f.seat || self.passed.contains(&i));
                    decide(&self.settings, Policy::Clear, &[flags, complete as i32]) != 0
                });
                if clear {
                    // The new trick starts with everyone unpassed. Its
                    // ordinary lead must ignore the current pass lock.
                    let owner = self.field.as_ref().expect("a cut has a field").seat;
                    let default = if self.active(owner) {
                        owner
                    } else {
                        self.neighbor(owner)
                    };
                    let selected = match replay {
                        // A prior game never executes newer lead logic.
                        Some((_, recorded)) => recorded.unwrap_or(default),
                        None if self.opening.setup.lead != 0 => rules::lead_after_clear(
                            self,
                            self.opening.setup.lead,
                            default,
                            self.neighbor(owner),
                            decide(&self.settings, Policy::Clear, &[flags, 0]) != 0,
                            seat,
                        ),
                        None => default,
                    };
                    if selected != default && selected < self.hands.len() && self.active(selected) {
                        lead_to = Some(selected);
                    }
                    self.clear_table();
                    self.turn = lead_to.unwrap_or(default);
                } else if seat == self.turn {
                    self.turn = self.next(seat);
                    if order & 4 != 0 && order & 1 == 0 {
                        self.turn = self.next(self.turn);
                    }
                }
            }
        }
        let mut row = MoveRecord {
            seat,
            give_to,
            lead_to,
            draw_to: extra_draw.map(|d| d.seat),
            draw_requested: extra_draw.map(|d| d.requested),
            draw_count: extra_draw.filter(|d| d.count > 0).map(|d| d.count),
            action,
            value,
            penalty,
            drawn,
            clear,
            revolution: self.revolution,
            out,
            text: String::new(),
        };
        row.text = row.notation();
        self.log.push(row);
        self.effects.push(flags);
    }

    fn clear_table(&mut self) -> Option<usize> {
        let field = self.field.take()?;
        self.discard.extend(self.pile.drain(..));
        self.discard.extend(field.cards);
        self.passed.clear();
        self.drew = false;
        self.extra_used = false;
        Some(field.seat)
    }

    fn pass(&mut self, seat: usize) {
        if self.field.is_some() && !self.passed.contains(&seat) {
            self.passed.push(seat);
        }
    }

    // An extension can choose the recipient or limit availability, never
    // bypass the single operation per turn or remove a player's last card.
    pub(crate) fn extra_options(&self) -> (Option<usize>, bool) {
        if self.finished() || self.extra_used || self.hands[self.turn].len() < 2 {
            return (None, false);
        }
        if let Some(grants) = self.opening.setup.grants {
            return grants;
        }
        let enabled = self.opening.setup.extra_actions;
        if enabled == 0 {
            return (None, false);
        }
        let allowed = decide(
            &self.settings,
            Policy::Extra,
            &[
                self.hands[self.turn].len() as i32,
                self.extra_used as i32,
                enabled,
            ],
        ) & !rules::forbidden(self, self.opening.setup.forbid);
        let target = if allowed & 32 == 0 {
            None
        } else if self.settings.has_rule(SystemRule::Give) {
            rules::operation(self, Policy::Give, &self.give_choices())
                .ok()
                .and_then(|v| (v as usize).checked_sub(1))
                .filter(|&i| i < self.hands.len() && i != self.turn && self.active(i))
        } else {
            Some(self.neighbor(self.turn))
        };
        let can_discard = allowed & 64 != 0
            && (!self.settings.has_rule(SystemRule::Discard)
                || rules::operation(self, Policy::Discard, &self.discard_conditions()) == Ok(1));
        (target, can_discard)
    }

    // Live seat IDs are one-based in this hook (zero means unavailable),
    // as for get(35, 0). Passing earlier in the round does not prevent a
    // card transfer and changing direction swaps next and previous.
    pub(crate) fn give_choices(&self) -> [i32; 5] {
        let n = self.hands.len();
        let next = self.neighbor(self.turn);
        let prev = (1..n)
            .map(|i| (self.turn + if self.reverse { i } else { n - i }) % n)
            .find(|&i| self.active(i))
            .unwrap_or(self.turn);
        let id = |seat: usize| {
            if self.turn == seat || !self.active(seat) {
                0
            } else {
                seat as i32 + 1
            }
        };
        [
            id(next),
            id(prev),
            self.field.as_ref().map_or(0, |f| id(f.seat)),
            id(self.neighbor(next)),
            self.turn as i32 + 1,
        ]
    }

    pub(crate) fn discard_conditions(&self) -> [i32; 5] {
        [
            self.hands[self.turn].len() as i32,
            self.drew as i32,
            self.field.as_ref().map_or(0, |f| f.cards.len() as i32),
            self.hands.len() as i32,
            self.turn as i32 + 1,
        ]
    }

    fn neighbor(&self, seat: usize) -> usize {
        self.following(seat, false)
    }

    fn next(&self, seat: usize) -> usize {
        self.following(seat, self.order(0) & 1 != 0)
    }

    fn following(&self, seat: usize, lock_pass: bool) -> usize {
        let n = self.hands.len();
        (1..=n)
            .map(|offset| (seat + if self.reverse { n - offset } else { offset }) % n)
            .find(|i| self.active(*i) && (!lock_pass || !self.passed.contains(i)))
            .unwrap_or(seat)
    }

    pub(crate) fn at(&self, index: usize) -> Self {
        self.replay(index, |_| {})
    }

    pub fn win_history(&self) -> Vec<Vec<f32>> {
        let mut history = Vec::with_capacity(self.log.len() + 1);
        self.replay(self.log.len(), |g| history.push(g.win_rates()));
        history
    }

    pub(crate) fn replay(&self, index: usize, mut visit: impl FnMut(&Self)) -> Self {
        let mut game = Self::open(self.settings.clone(), self.opening.clone());
        visit(&game);
        for (record, flags) in self.log.iter().zip(&self.effects).take(index) {
            let verdict = if let Action::Play { cards, jokers, .. } = &record.action {
                Some(Verdict {
                    field: Field {
                        seat: record.seat,
                        cards: cards.clone(),
                        jokers: jokers
                            .iter()
                            .take(cards.iter().filter(|c| *c == "X").count())
                            .copied()
                            .collect(),
                        value: record.value.clone(),
                        stair: flags & (1 << 20) != 0,
                    },
                    flags: *flags,
                    penalty: record.penalty,
                    draw_for: DrawFor::recorded(record),
                })
            } else {
                None
            };
            game.apply(
                record.seat,
                record.action.clone(),
                verdict,
                record.give_to,
                Some((*flags, record.lead_to)),
            );
            visit(&game);
        }
        game
    }

    /// Copy a finished game's exact state at an earlier operation. Replaying
    /// the recorded effects also restores the RNG stream, passes and draw
    /// availability. The original history remains untouched.
    pub fn branch(&self, index: usize) -> Result<Self, String> {
        if !self.finished() || index >= self.log.len() || self.log.len() != self.effects.len() {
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
                    || r.give_to.is_some_and(|i| i >= n || i == r.seat)
                    || r.lead_to.is_some_and(|i| i >= n || !r.clear)
                    || !DrawFor::valid(r, n)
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
        // Views created before the counter was added have only the log.
        // A position can also start on a lone X, before the first record.
        let logged = view
            .log
            .iter()
            .rev()
            .filter(|r| !r.penalty && matches!(r.action, Action::Play { .. }))
            .take_while(|r| r.value == "X")
            .count();
        let single_jokers = view.single_jokers.max(logged).max(usize::from(
            view.field.as_ref().is_some_and(|f| f.value == "X"),
        ));
        let setup = rules::Setup {
            no_draw: view.no_draw,
            // Only a simulation can reach a future trick on public input.
            // Check all configured modules lazily for a lead() export.
            lead: (1 << settings.modules.len()) - 1,
            reverse: view.reverse,
            team: view.team,
            previous: previous.to_vec(),
            // These flags are capabilities for this request alone. After a
            // draw or a transfer the client must request a fresh public view.
            grants: Some((view.give_to, view.can_discard)),
            ..rules::Setup::default()
        };
        Ok(Self::policy_input(settings, view, setup, single_jokers))
    }

    fn policy_input(
        settings: Settings,
        view: View,
        setup: rules::Setup,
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
                seed: 0,
                setup,
            },
        );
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
            self.opening.setup.clone(),
            self.single_jokers,
        );
        game.extra_used = self.extra_used;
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
        let visibility = decide(&self.settings, Policy::Visibility, &[reveal as i32]);
        let open = self.settings.open_hands && visibility >= 1;
        let hidden = if open && !reveal {
            rules::concealed(self, self.opening.setup.conceal, seat)
        } else {
            vec![]
        };
        let hands = self
            .hands
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if reveal || (open && !hidden.get(i).copied().unwrap_or(false)) || Some(i) == seat {
                    h.clone()
                } else {
                    vec!["?".into(); h.len()]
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
        let (give_to, can_discard) = self.extra_options();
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

fn first_seat(settings: &Settings, hands: &[Hand], fallback: usize) -> Result<usize, String> {
    let diamond = diamond(hands).map_or(-1, |i| i as i32);
    Ok(resolve(
        settings,
        Policy::First,
        &[fallback as i32, diamond, hands.len() as i32],
    )? as usize)
}

fn diamond(hands: &[Hand]) -> Option<usize> {
    hands.iter().position(|h| h.iter().any(|c| c == "3d"))
}

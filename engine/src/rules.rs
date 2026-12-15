//! Rules see only scalar facts and parameters. No filesystem, network,
//! interpreter state, clock, private hands or draw pile enter the sandbox.
use crate::{
    cards::{assemble, expression, letter, number, rank, suit},
    Action, Factor, Field, Game, Module, Settings, SystemRule,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use wasmi::{Caller, Config, Engine, Linker, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

mod draw_for;
mod reads;
#[cfg(any(test, target_arch = "wasm32"))]
mod trace;
pub(crate) use draw_for::DrawFor;
use reads::Reads;

const OFFICIAL: &[u8] = include_bytes!("../../rules/official.wasm");
const BAD: &str = "ルールを実行できません。設定とWasmの形式・処理量を確認してください。";
const FUEL: u64 = 40_000;
const PRIME_CALLS: usize = 64;
const OFFSET_CALLS: usize = 2;

pub(crate) const CLEAR: i32 = 256;
pub(crate) const FLIP: i32 = 512;
pub(crate) const END: i32 = 8192;
// Guest return values never reach these bits. Persist the resolved override
// in the private replay stream alongside the public play flags.
pub(crate) const PENALTY_MASK: i32 = 255 << 21;
// Like the penalty, the answer to a custom ending policy is recorded
// privately for exact replay. It does not declare the acting seat a winner.
pub(crate) const EARLY_END: i32 = 1 << 29;
pub(crate) fn penalty_size(s: &Settings, flags: i32, used: usize) -> usize {
    let resolved = (flags & PENALTY_MASK) >> 21;
    if resolved != 0 {
        (resolved - 1) as usize
    } else {
        decide(s, Policy::Penalty, &[used as i32]) as usize
    }
}

#[derive(Default)]
struct Facts {
    reads: Reads,
    slots: [i32; 32],
    args: [i32; 5],
    cards: Vec<(i32, i32)>,
    params: Vec<i32>,
    lists: Vec<Vec<u8>>,
    values: Vec<i32>,
    hand_sizes: Vec<i32>,
    previous: Vec<i32>,
    places: Vec<i32>,
    public: Option<Box<Public>>,
    value: Option<u128>,
    penalty: i32,
}

// The live table and the masked bot input have exactly these public facts
// in common. Never hand a user module a reference to the game itself.
struct Public {
    field: Option<Field>,
    reverse: bool,
    team: bool,
    status: Vec<i32>,
    last: i32,
    factors: Vec<Factor>,
    history: Vec<PublicPlay>,
}

// Keep only public cards that actually reached the table. A pass or a
// failed declaration may close a trick, but cannot supply a card here.
pub(crate) const HISTORY: usize = 8;
struct PublicPlay {
    seat: usize,
    cards: Vec<(u8, u8)>,
    age: i32,
    revolution: bool,
}

impl PublicPlay {
    fn recent(game: &Game) -> Vec<Self> {
        let mut age = 0;
        game.log
            .iter()
            .rev()
            .filter_map(|m| {
                age += i32::from(m.clear);
                let Action::Play { cards, .. } = &m.action else {
                    return None;
                };
                (!m.penalty).then(|| Self {
                    seat: m.seat,
                    cards: cards.iter().map(|c| (rank(c), suit(c))).collect(),
                    age,
                    revolution: m.revolution,
                })
            })
            .take(HISTORY)
            .collect()
    }
}

impl Public {
    fn from(game: &Game, factors: &[Factor]) -> Box<Self> {
        let mut status = vec![0; game.hands.len()];
        for &i in &game.passed {
            status[i] = -1
        }
        for (place, &i) in game.rank.iter().enumerate() {
            status[i] = (place + 1) as i32
        }
        for &i in &game.left {
            status[i] = -2
        }
        let last = game.log.last().map_or(0, |m| match m.action {
            Action::Draw => 1,
            Action::Play { .. } if m.penalty => 8,
            Action::Play { .. } => 2,
            Action::Pass => 3,
            Action::Timeout => 4,
            Action::Leave => 5,
            Action::Give { .. } => 6,
            Action::Discard { .. } => 7,
        });
        Box::new(Self {
            field: game.field.clone(),
            reverse: game.reverse,
            team: game.team(),
            status,
            last,
            factors: factors.to_vec(),
            history: PublicPlay::recent(game),
        })
    }
    fn get(&self, slot: i32, index: usize) -> i32 {
        let card = |c: &String, is_suit: bool| {
            if is_suit {
                suit(c) as i32
            } else {
                rank(c) as i32
            }
        };
        match slot {
            32 | 33 => self
                .field
                .as_ref()
                .and_then(|f| f.cards.get(index))
                .map_or(0, |c| card(c, slot == 33)),
            34 => self
                .field
                .as_ref()
                .and_then(|f| f.jokers.get(index))
                .copied()
                .unwrap_or(0) as i32,
            35 => self.field.as_ref().map_or(0, |f| (f.seat + 1) as i32),
            36 => self.reverse as i32,
            37 => self.team as i32,
            38 => self.status.get(index).copied().unwrap_or(0),
            39 => self.last,
            40 => self.factors.len() as i32,
            41 => self.factors.get(index).map_or(0, |f| f.cards.len() as i32),
            42 => self
                .factors
                .get(index)
                .map_or(0, |f| f.exponent.len() as i32),
            43..=46 => {
                let Some(f) = self.factors.get(index >> 16) else {
                    return 0;
                };
                let list = if slot == 43 || slot == 45 {
                    &f.cards
                } else {
                    &f.exponent
                };
                list.get(index & 65535).map_or(0, |c| card(c, slot >= 45))
            }
            48 => self.history.get(index).map_or(0, |p| p.cards.len() as i32),
            49 => self.history.get(index).map_or(0, |p| (p.seat + 1) as i32),
            50 => self.history.get(index).map_or(0, |p| p.age),
            51 | 52 => self
                .history
                .get(index >> 16)
                .and_then(|p| p.cards.get(index & 65535))
                .map_or(0, |&(r, s)| i32::from(if slot == 51 { r } else { s })),
            53 => self.history.get(index).map_or(0, |p| p.revolution as i32),
            _ => 0,
        }
    }
}

impl Facts {
    fn ranking(&mut self, previous: &[usize]) {
        self.places.resize(previous.len(), 0);
        for (i, &seat) in previous.iter().enumerate() {
            self.previous.push(seat as i32 + 1);
            self.places[seat] = i as i32 + 1;
        }
    }

    fn get(&self, slot: i32, i: i32) -> i32 {
        let index = i as usize;
        match slot {
            1 => self.cards.get(index).map_or(0, |c| c.0),
            2 => self.cards.get(index).map_or(0, |c| c.1),
            15 => self.values.get(index).copied().unwrap_or(0),
            16 => self.hand_sizes.get(index).copied().unwrap_or(0),
            28 => self.args.get(index).copied().unwrap_or(0),
            29 => self.previous.get(index).copied().unwrap_or(0),
            30 => self.places.get(index).copied().unwrap_or(0),
            47 => self.penalty,
            32..=46 | 48..=53 => self.public.as_ref().map_or(0, |p| p.get(slot, index)),
            _ => self.slots.get(slot as usize).copied().unwrap_or(0),
        }
    }
}

struct Context {
    limits: StoreLimits,
    facts: Facts,
    prime_calls: usize,
    offset_calls: usize,
}

struct Runner {
    store: Store<Context>,
    function: TypedFunc<(), i32>,
    setup: Option<TypedFunc<(), i32>>,
    policy: Option<TypedFunc<(), i32>>,
    suggest: Option<TypedFunc<(), i32>>,
    suggest_indices: Option<TypedFunc<(), i32>>,
    penalty: Option<TypedFunc<(), i32>>,
    draw_for: Option<TypedFunc<(), i32>>,
    lead: Option<TypedFunc<(), i32>>,
    forbid: Option<TypedFunc<(), i32>>,
    conceal: Option<TypedFunc<(), i32>>,
}

impl Runner {
    fn new(bytes: &[u8]) -> Result<Self, String> {
        Self::compile(bytes).map_err(|_| BAD.to_string())
    }
    fn compile(bytes: &[u8]) -> Result<Self, wasmi::Error> {
        Self::instantiate(Self::prepare(bytes)?)
    }
    fn prepare(bytes: &[u8]) -> Result<wasmi::Module, wasmi::Error> {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        wasmi::Module::new(&engine, bytes)
    }

    fn instantiate(module: wasmi::Module) -> Result<Self, wasmi::Error> {
        let engine = module.engine().clone();
        let mut linker = Linker::new(&engine);
        linker.func_wrap(
            "qk",
            "get",
            |mut c: Caller<'_, Context>, slot: i32, i: i32| {
                let facts = &mut c.data_mut().facts;
                let value = facts.get(slot, i);
                facts.reads.value("get", slot, Some(i), value)
            },
        )?;
        linker.func_wrap("qk", "param", |mut c: Caller<'_, Context>, key: i32| {
            let facts = &mut c.data_mut().facts;
            let value = facts.params.get(key as usize).copied().unwrap_or(0);
            facts.reads.value("param", key, None, value)
        })?;
        linker.func_wrap(
            "qk",
            "card",
            |mut c: Caller<'_, Context>, key: i32, index: i32| {
                let facts = &mut c.data_mut().facts;
                let value = facts
                    .lists
                    .get(key as usize)
                    .and_then(|list| list.get(index as usize))
                    .copied()
                    .unwrap_or(0) as i32;
                facts.reads.value("card", key, Some(index), value)
            },
        )?;
        linker.func_wrap(
            "qk",
            "prime",
            |mut c: Caller<'_, Context>, n: i32| -> Result<i32, wasmi::Error> {
                c.data_mut().prime_calls += 1;
                if c.data().prime_calls > PRIME_CALLS {
                    return Err(wasmi::Error::new("prime call limit"));
                }
                let value = (n >= 2 && qk_math::prime_u64(n as u64)) as i32;
                Ok(c.data_mut().facts.reads.value("prime", n, None, value))
            },
        )?;
        // Adjacent primes around the declaration itself may have more than
        // 32 bits. Permit two bounded tests, with no arbitrary bigint input.
        linker.func_wrap(
            "qk",
            "primeOffset",
            |mut c: Caller<'_, Context>, delta: i32| -> Result<i32, wasmi::Error> {
                c.data_mut().offset_calls += 1;
                if c.data().offset_calls > OFFSET_CALLS {
                    return Err(wasmi::Error::new("primeOffset call limit"));
                }
                let facts = &mut c.data_mut().facts;
                let result = match facts.value {
                    None => -1,
                    Some(value) => match value.checked_add_signed(i128::from(delta)) {
                        None if delta < 0 => 0,
                        None => -1,
                        Some(n) => match u64::try_from(n) {
                            Ok(small) => qk_math::prime_u64(small) as i32,
                            Err(_) => qk_math::is_prime(&n.into()) as i32,
                        },
                    },
                };
                Ok(facts.reads.value("primeOffset", delta, None, result))
            },
        )?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(131072)
            .table_elements(256)
            .instances(1)
            .memories(1)
            .tables(1)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(
            &engine,
            Context {
                limits,
                facts: Facts::default(),
                prime_calls: 0,
                offset_calls: 0,
            },
        );
        store.limiter(|ctx| &mut ctx.limits);
        store.set_fuel(FUEL)?;
        let instance = linker
            .instantiate(&mut store, &module)?
            .ensure_no_start(&mut store)?;
        let function = instance.get_typed_func::<(), i32>(&store, "rule")?;
        let optional = |name: &str| {
            instance
                .get_func(&store, name)
                .map(|f| f.typed::<(), i32>(&store))
                .transpose()
        };
        let setup = optional("setup")?;
        let suggest = optional("suggest")?;
        let suggest_indices = optional("suggestIndices")?;
        let penalty = optional("penalty")?;
        let draw_for = optional("drawFor")?;
        let lead = optional("lead")?;
        let policy = optional("policy")?;
        let forbid = optional("forbid")?;
        let conceal = optional("conceal")?;
        Ok(Self {
            store,
            function,
            setup,
            policy,
            suggest,
            suggest_indices,
            penalty,
            draw_for,
            lead,
            forbid,
            conceal,
        })
    }

    fn run(&mut self, facts: &mut Facts) -> Result<i32, String> {
        self.execute(self.function, facts)
    }
    fn execute(&mut self, function: TypedFunc<(), i32>, facts: &mut Facts) -> Result<i32, String> {
        self.store.set_fuel(FUEL).map_err(|_| BAD)?;
        self.store.data_mut().prime_calls = 0;
        self.store.data_mut().offset_calls = 0;
        std::mem::swap(facts, &mut self.store.data_mut().facts);
        let result = function.call(&mut self.store, ());
        std::mem::swap(facts, &mut self.store.data_mut().facts);
        result.map_err(|err| facts.reads.trap(&err, self.store.data()))
    }
}

// Only our immutable module is reused. Untrusted modules get a fresh Store
// on every invocation, including during replay.
thread_local! {
    static CORE: RefCell<Result<Runner,String>>=RefCell::new(Runner::new(OFFICIAL));
    // Cache only validated, immutable instruction streams. Every invocation
    // still has separate memory, globals, host facts and execution fuel.
    static MODULES: RefCell<std::collections::VecDeque<(String,wasmi::Module)>> =
      const { RefCell::new(std::collections::VecDeque::new()) };
}

/// Numeric ABI of the immutable official policy export. Only the trusted
/// bundled module can affect information flow. Bounded policy choices
/// may be replaced, but extra operations still require card ownership.
#[derive(Clone, Copy)]
#[repr(i32)]
pub(crate) enum Policy {
    Decks,
    HandSize,
    First,
    Exchange,
    Draw,
    Penalty,
    Refill,
    Clear,
    Turn,
    Visibility,
    End,
    Extra,
    Jokers,
    Strength,
    FirstWin,
    Give,
    Discard,
    ExchangeOrder,
}

const EXPLICIT: i32 = 1 << 24;

pub(crate) fn decide(s: &Settings, query: Policy, args: &[i32]) -> i32 {
    let enabled = s.applicable_mask();
    let mut facts = Facts {
        params: vec![
            (enabled & SystemRule::ClassicGroups.bit() != 0) as i32,
            (enabled & SystemRule::Factors.bit() != 0) as i32,
            (enabled & SystemRule::Cut57.bit() != 0) as i32,
            (enabled & SystemRule::Revolution1729.bit() != 0) as i32,
            mask(s),
            s.hand_size as i32,
            s.decks as i32,
            match s.refill.as_str() {
                "fifo" => 1,
                "shuffle" => 2,
                _ => 0,
            },
            s.penalty,
            (enabled & SystemRule::PassLock.bit() != 0) as i32,
            s.first_win as i32,
            s.open_hands as i32,
            s.jokers as i32,
            EXPLICIT | enabled,
            0, // reserved for hand-rule dispatch
            1, // number of finishers for the built-in firstWin rule
            0, // give to the next seat
            2, // minimum cards needed before discarding
            0, // numerical order for an optional rank-based exchange
        ],
        ..Facts::default()
    };
    facts.slots[27] = query as i32;
    facts.args[..args.len()].copy_from_slice(args);
    // The official binary is pinned at build time and covered by both the
    // browser ABI tests and Rust integration tests. All calls are bounded.
    CORE.with(|core| {
        let mut runner = core.borrow_mut();
        let runner = runner.as_mut().expect("bundled QK++ rules");
        let function = runner.policy.expect("official policy export");
        runner
            .execute(function, &mut facts)
            .expect("official policy execution")
    })
}

/// Probe a replaceable policy before committing a deal or a move. Each
/// result is checked in its own domain. In particular nothing supplied by
/// the guest is ever used unchecked as a seat number or a drain length.
pub(crate) fn resolve(s: &Settings, query: Policy, args: &[i32]) -> Result<i32, String> {
    resolve_policy(s, query, args, None, &mut Reads::default())
}

pub(crate) fn operation(g: &Game, query: Policy, args: &[i32]) -> Result<i32, String> {
    resolve_policy(&g.settings, query, args, Some(g), &mut Reads::default())
}

fn resolve_policy(
    s: &Settings,
    query: Policy,
    args: &[i32],
    game: Option<&Game>,
    reads: &mut Reads,
) -> Result<i32, String> {
    use SystemRule::*;
    let (id, max) = match query {
        Policy::HandSize => (DealAll, 54),
        Policy::First => (DiamondStart, args[2] - 1),
        Policy::Exchange => (Exchange, 54),
        Policy::Draw => (Draw, 1),
        Policy::Refill => (Refill, 2),
        Policy::Turn => (PassLock, 1),
        Policy::Penalty => (Penalty, 128),
        Policy::FirstWin => (FirstWin, 1),
        Policy::Give => (Give, game.ok_or(BAD)?.hands.len() as i32),
        Policy::Discard => (Discard, 1),
        Policy::ExchangeOrder => (ExchangeOrder, 255),
        _ => return Ok(decide(s, query, args)),
    };
    let Some(m) = s.modules.iter().find(|m| m.replaces == Some(id)) else {
        return Ok(decide(s, query, args));
    };
    let mut runner = custom(m)?;
    let hook = runner.policy.ok_or(BAD)?;
    let mut facts = if let Some(g) = game {
        public_turn(g, m)
    } else {
        let (params, lists) = s.arguments(m);
        Facts {
            params,
            lists,
            ..Facts::default()
        }
    };
    facts.slots[20] = s.base as i32;
    facts.slots[26] = s.hand_size as i32;
    facts.slots[27] = query as i32;
    facts.args[..args.len()].copy_from_slice(args);
    facts.reads = std::mem::take(reads);
    let value = runner.execute(hook, &mut facts)?;
    *reads = facts.reads;
    if !(0..=max).contains(&value) {
        return Err(reads.invalid(
            value,
            &format!(
                "「{}」の policy() は0〜{}の整数を返してください。",
                m.name, max
            ),
        ));
    }
    Ok(value)
}

fn custom(m: &Module) -> Result<Runner, String> {
    if m.wasm.len() > 16384 {
        return Err("Wasmは12KiB以下にしてください。".into());
    }
    let bytes = STANDARD.decode(&m.wasm).map_err(|_| BAD)?;
    if !bytes.starts_with(b"\0asm") || format!("{:x}", Sha256::digest(&bytes)) != m.hash {
        return Err("Wasmとハッシュが一致しません。再ビルドしてください。".into());
    }
    MODULES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let compiled = if let Some(i) = cache.iter().position(|(hash, _)| hash == &m.hash) {
            cache.remove(i).unwrap().1
        } else {
            Runner::prepare(&bytes).map_err(|_| BAD)?
        };
        let runner =
            Runner::instantiate(compiled.clone()).map_err(|_| reads::link_failure(&compiled))?;
        if cache.len() == 32 {
            cache.pop_front();
        }
        cache.push_back((m.hash.clone(), compiled));
        Ok(runner)
    })
}

/// Validate the module and return whether it can change a cleared table's lead.
pub(crate) fn validate(m: &Module) -> Result<bool, String> {
    let runner = custom(m)?;
    if m.replaces.is_some_and(SystemRule::policy) && runner.policy.is_none() {
        return Err(format!(
            "「{}」で配札や進行を差し替えるには policy() を定義してください。",
            m.name
        ));
    }
    Ok(runner.lead.is_some())
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Setup {
    pub no_draw: bool,
    #[serde(default)]
    pub previous: Vec<usize>,
    #[serde(default)]
    pub extra_actions: i32,
    // A bot client may use only the operations announced for this turn.
    #[serde(skip)]
    pub grants: Option<(Option<usize>, bool)>,
    #[serde(default)]
    pub forbid: u32,
    #[serde(default)]
    pub conceal: u32,
    #[serde(default, skip_serializing_if = "no_leads")]
    pub lead: u32,
    #[serde(default)]
    pub refill: Option<i32>,
    #[serde(default)]
    pub lock_pass: Option<bool>,
    pub reverse: bool,
    pub team: bool,
    pub first: Option<usize>,
    pub extras: Vec<(usize, usize)>,
    pub no_joker: Vec<usize>,
}

fn no_leads(mask: &u32) -> bool {
    *mask == 0
}

pub(crate) fn setup(s: &Settings, players: usize, previous: &[usize]) -> Result<Setup, String> {
    let mut opening = Setup {
        extra_actions: (i32::from(s.has_rule(SystemRule::Give)) * 32)
            | (i32::from(s.has_rule(SystemRule::Discard)) * 64),
        no_draw: resolve(s, Policy::Draw, &[0, 0, 1])? == 0,
        previous: previous.to_vec(),
        ..Setup::default()
    };
    // These choices are made only once. Do not re-run mutable setup code
    // in each replay frame or while producing views for spectators.
    if s.modules
        .iter()
        .any(|m| m.replaces == Some(SystemRule::Refill))
    {
        opening.refill = Some(resolve(s, Policy::Refill, &[])?);
    }
    if s.modules
        .iter()
        .any(|m| m.replaces == Some(SystemRule::PassLock))
    {
        opening.lock_pass = Some(resolve(s, Policy::Turn, &[0])? != 0);
    }
    for (i, m) in s.modules.iter().enumerate() {
        let mut runner = custom(m)?;
        if runner.forbid.is_some() {
            opening.forbid |= 1 << i;
        }
        if runner.conceal.is_some() {
            opening.conceal |= 1 << i;
        }
        if runner.lead.is_some() {
            opening.lead |= 1 << i;
        }
        let Some(f) = runner.setup else { continue };
        let (params, lists) = s.arguments(m);
        let mut facts = Facts {
            params,
            lists,
            ..Facts::default()
        };
        facts.ranking(previous);
        facts.slots[7] = players as i32;
        facts.slots[20] = s.base as i32;
        facts.slots[26] = s.hand_size as i32;
        let code = runner.execute(f, &mut facts)?;
        let seat = (code >> 16) as usize;
        let extra = (code >> 8 & 255) as usize;
        if seat >= players || extra > 54 || code & !0x7fffff7f != 0 {
            return Err(format!(
                "「{}」の配札が不正です。席番号と追加枚数を確認してください。",
                m.name
            ));
        }
        opening.no_draw |= code & 1 != 0;
        opening.extra_actions |= code & 96;
        opening.reverse |= code & 2 != 0;
        opening.team |= code & 4 != 0;
        if code & 8 != 0 {
            opening.no_joker.push(seat);
        }
        if code & 16 != 0 {
            opening.first = Some(seat);
        }
        if extra > 0 {
            opening.extras.push((seat, extra));
        }
    }
    if opening.team && players != 4 {
        return Err("チーム戦は4人で開始してください。".into());
    }
    if s.system_rules.is_none()
        && s.is_classic()
        && (!opening.extras.is_empty() || !opening.no_joker.is_empty() || opening.first.is_some())
    {
        return Err("普通の大富豪の配札・先手は変更できません。ルールを外してください。".into());
    }
    if !opening.extras.is_empty() && resolve(s, Policy::HandSize, &[])? == 0 {
        return Err("全札配りと手札の追加は同時に使えません。".into());
    }
    Ok(opening)
}

// Inputs shared by conditional restrictions and candidate enumeration.
// Only suggest() is additionally given the acting player's own cards.
fn public_turn(game: &Game, m: &Module) -> Facts {
    let (params, lists) = game.settings.arguments(m);
    let mut facts = Facts {
        params,
        lists,
        hand_sizes: game.hands.iter().map(|h| h.len() as i32).collect(),
        public: Some(Public::from(game, &[])),
        ..Facts::default()
    };
    facts.ranking(game.previous());
    let f = &mut facts.slots;
    f[0] = game.hands[game.turn].len() as i32;
    f[5] = game.revolution as i32;
    f[6] = game.turn as i32;
    f[7] = game.hands.len() as i32;
    f[17] = game.drew as i32;
    f[18] = game.remaining() as i32;
    f[20] = game.settings.base as i32;
    f[21] = game.log.len() as i32;
    f[24] = game.single_jokers as i32;
    if let Some(prev) = &game.field {
        f[3] = prev.cards.len() as i32;
        f[13] = (prev.value == "X") as i32;
        f[22] = prev
            .value
            .parse()
            .unwrap_or(if prev.value == "X" { 13 } else { -1 });
        f[23] = prev.stair as i32;
    }
    facts
}

// All play effects (including departures and extra draws) are committed,
// but the field and passes still describe the trick that just ended.
// No guest may roll back a committed move, or nominate a finished seat.
pub(crate) fn lead_after_clear(
    game: &Game,
    modules: u32,
    default: usize,
    following: usize,
    immediate: bool,
    actor: usize,
) -> usize {
    let mut selected = default;
    for (i, m) in game.settings.modules.iter().enumerate() {
        if modules & (1 << i) == 0 {
            continue;
        }
        let Ok(mut runner) = custom(m) else { continue };
        let Some(f) = runner.lead else { continue };
        let mut facts = public_turn(game, m);
        facts.slots[0] = game.hands[default].len() as i32;
        facts.slots[6] = default as i32;
        facts.slots[17] = 0;
        facts.args = [
            default as i32 + 1,
            following as i32 + 1,
            immediate as i32,
            selected as i32 + 1,
            actor as i32 + 1,
        ];
        match runner.execute(f, &mut facts) {
            Ok(-1) => selected = default,
            Ok(index) if index > 0 && index as usize <= game.hands.len() => {
                let seat = index as usize - 1;
                if !game.rank.contains(&seat) && !game.left.contains(&seat) {
                    selected = seat;
                }
            }
            _ => {}
        }
    }
    selected
}

pub(crate) fn forbidden(game: &Game, modules: u32) -> i32 {
    if modules == 0 {
        return 0;
    }
    let mut mask = 0;
    for (i, m) in game.settings.modules.iter().enumerate() {
        if modules & (1 << i) == 0 {
            continue;
        }
        let Ok(mut runner) = custom(m) else { return 97 };
        let Some(f) = runner.forbid else { return 97 };
        let Ok(code) = runner.execute(f, &mut public_turn(game, m)) else {
            return 97;
        };
        if code & !97 != 0 {
            return 97;
        }
        mask |= code;
    }
    mask
}

/// This is a strict reduction in visibility, invoked only for rooms that
/// already allow open hands. Unknown flags or a guest trap hide all peers.
pub(crate) fn concealed(game: &Game, modules: u32, viewer: Option<usize>) -> Vec<bool> {
    if modules == 0 {
        return vec![];
    }
    let mut hidden = vec![false; game.hands.len()];
    for (i, m) in game.settings.modules.iter().enumerate() {
        if modules & (1 << i) == 0 {
            continue;
        }
        let code = (|| {
            let mut runner = custom(m).ok()?;
            let f = runner.conceal?;
            let mut facts = public_turn(game, m);
            facts.slots[31] = viewer.map_or(-1, |seat| seat as i32);
            runner.execute(f, &mut facts).ok()
        })()
        .unwrap_or(1);
        if code < 0 || code & 1 != 0 || code & 0xf8 != 0 || (code >> 8) as usize > game.hands.len()
        {
            return vec![true; game.hands.len()];
        }
        if code & 2 != 0 {
            let Some(v) = viewer.filter(|_| game.team()) else {
                return vec![true; game.hands.len()];
            };
            hidden[(v + 1) % 4] = true;
            hidden[(v + 3) % 4] = true;
        }
        if code & 4 != 0 {
            hidden[game.turn] = true;
        }
        if code >> 8 != 0 {
            hidden[(code >> 8) as usize - 1] = true;
        }
    }
    hidden
}

// Optional rank-pattern generators for variants with unusual legal hands.
// A zero word terminates the list. Every proposed play is independently
// reconstructed from the acting bot's real cards and validated as usual.
pub(crate) fn suggestions(game: &Game) -> Vec<Action> {
    // Give each module its first proposal before taking any second one.
    // All proposals are still ownership-checked and judged normally.
    let mut rounds: [Vec<Action>; 8] = Default::default();
    let hand = &game.hands[game.turn];
    for m in &game.settings.modules {
        for (i, out) in rounds.iter_mut().enumerate() {
            let Ok(mut runner) = custom(m) else { break };
            let indices = runner.suggest_indices.is_some();
            let Some(f) = runner.suggest_indices.or(runner.suggest) else {
                break;
            };
            let mut facts = public_turn(game, m);
            facts.cards = hand
                .iter()
                .map(|c| (rank(c) as i32, suit(c) as i32))
                .collect();
            facts.slots[27] = i as i32;
            let Ok(code) = runner.execute(f, &mut facts) else {
                break;
            };
            if code == 0 {
                break;
            }
            if indices {
                if let Some(action) = suggested_indices(hand, code) {
                    out.push(action);
                }
                continue;
            }
            let mut pattern = String::new();
            for j in (0..8).rev() {
                let r = ((code as u32 >> (4 * j)) & 15) as u8;
                if r != 0 && r <= 14 {
                    pattern.push(letter(r))
                }
            }
            if let Some(a) = assemble(hand, &pattern).filter(|a| !a.used().is_empty()) {
                out.push(a)
            }
        }
    }
    rounds.into_iter().flatten().collect()
}

// Packed bytes identify physical cards of a particular suit. Reject an
// unknown index or a repeated position without affecting other proposals.
fn suggested_indices(hand: &[String], code: i32) -> Option<Action> {
    let mut used = Vec::new();
    let mut cards = Vec::new();
    for index in code.to_be_bytes().into_iter().filter(|i| *i != 0) {
        if used.contains(&index) {
            return None;
        }
        used.push(index);
        cards.push(hand.get(usize::from(index - 1))?.clone());
    }
    (!cards.is_empty()).then_some(Action::Play {
        cards,
        jokers: vec![],
        factors: vec![],
    })
}

pub(crate) struct Verdict {
    pub field: Field,
    pub flags: i32,
    pub penalty: bool,
    pub draw_for: Option<DrawFor>,
}

fn mask(settings: &Settings) -> i32 {
    settings.allow.iter().fold(0, |bits, s| {
        bits | match s.as_str() {
            "prime" => 1,
            "semiprime" => 2,
            _ => 4,
        }
    })
}

// A blank table or one with only progression hooks never reads slot 9.
// An old semiprime preference must not block a raw play. The stock number
// rule does not need to tell semiprimes apart when all composites qualify.
pub(crate) fn classification(s: &Settings) -> (bool, bool) {
    let guest = s
        .modules
        .iter()
        .any(|m| !m.replaces.is_some_and(SystemRule::policy));
    if !guest && !s.has_rule(SystemRule::NumberKind) {
        return (false, false);
    }
    let allowed = mask(s);
    let semi = (allowed & 2 != 0 && (allowed & 4 == 0 || guest))
        || s.modules.iter().any(|m| {
            m.replaces == Some(SystemRule::NumberKind)
                && m.params.iter().any(|p| {
                    p.key == "partNumbers"
                        && s.params.get(&p.key).copied().unwrap_or(p.default) & 2 != 0
                })
        });
    (true, semi)
}

// Only opt-in rule editor requests need individual decisions. Generic
// dispatch keeps the normal server and bot evaluation free of tracing,
// JSON allocations and extra Wasmi calls.
trait Trace {
    const ENABLED: bool;
    fn draw(
        &mut self,
        _module: usize,
        _flags: i32,
        _draw: Option<DrawFor>,
        _unchanged: bool,
        _reads: &Reads,
    ) {
    }
    fn step(
        &mut self,
        _part: (Option<SystemRule>, Option<usize>),
        _before: i32,
        _after: i32,
        _skipped: bool,
        _penalty: Option<i32>,
        _facts: &Facts,
    ) {
    }
}
impl Trace for () {
    const ENABLED: bool = false;
}

/// Adjacent official parts share one Wasm call. Replacements run in a
/// fresh, independent store at the exact slot they replace. Input 25 keeps
/// both the verdict and effects when execution crosses that boundary.
fn hand_rules<T: Trace>(
    s: &Settings,
    facts: &mut Facts,
    allowed: i32,
    trace: &mut T,
) -> Result<i32, String> {
    use SystemRule::*;
    let active = s.applicable_mask();
    let bundled = |facts: &mut Facts, bits: i32, prior: i32| {
        facts.reads = Reads::default();
        facts.params.clear();
        facts.params.extend_from_slice(&[
            (active & ClassicGroups.bit() != 0) as i32,
            (active & Factors.bit() != 0) as i32,
            (active & Cut57.bit() != 0) as i32,
            (active & Revolution1729.bit() != 0) as i32,
            allowed,
        ]);
        facts.params.resize(15, 0);
        facts.params[13] = EXPLICIT | active;
        facts.params[14] = bits;
        facts.slots[25] = prior;
        CORE.with(|core| {
            let mut core = core.borrow_mut();
            core.as_mut().map_err(|e| e.clone())?.run(facts)
        })
    };
    if !T::ENABLED
        && !s
            .modules
            .iter()
            .any(|m| m.replaces.is_some_and(|id| !id.policy()))
    {
        return bundled(facts, active, 0);
    }
    let mut pending = 0;
    let mut flags = if T::ENABLED { bundled(facts, 0, 0)? } else { 0 };
    if T::ENABLED && flags == 131 {
        trace.step((Some(Factors), None), 1, flags, false, None, facts);
    }
    for id in crate::system::HAND_RULES {
        if active & id.bit() == 0 {
            continue;
        }
        let index = s.modules.iter().position(|m| m.replaces == Some(id));
        if !T::ENABLED && index.is_none() {
            pending |= id.bit();
            continue;
        }
        if pending != 0 || flags == 0 {
            flags = bundled(facts, pending, flags)?;
            pending = 0;
        }
        let previous = flags & 255;
        if previous >= 128
            && id != SameCount
            && !(id == Stairs && previous == 130 || id == Spade3 && previous == 129)
        {
            trace.step((Some(id), index), flags, flags, true, None, facts);
            continue;
        }
        let before = flags;
        let Some(i) = index else {
            flags = bundled(facts, id.bit(), flags)?;
            trace.step((Some(id), None), before, flags, false, None, facts);
            continue;
        };
        let m = &s.modules[i];
        facts.slots[25] = flags;
        (facts.params, facts.lists) = s.arguments(m);
        facts.reads = Reads::new(T::ENABLED, m, "rule");
        let change = custom(m)?.run(facts)?;
        let verdict = change & 255;
        // The two shape builders may return a group strength (0..13)
        // and a staircase bit. No module can write the replay penalty.
        let shape = matches!(id, ClassicGroups | Stairs);
        let valid = if shape { 0x1f_7fff } else { 0x7fff };
        if !matches!(verdict, 0 | 1 | 2 | 128..=131)
            || change & !valid != 0
            || (change >> 16) & 15 > 13
        {
            return Err(facts.reads.invalid(
                change,
                &format!("「{}」の判定値と効果を確認してください。", m.name),
            ));
        }
        if verdict != 0 {
            flags = flags & !255 | verdict;
        }
        if change & 16384 != 0 {
            flags &= !0x3f00;
        }
        flags |= change & 0x1f_3f00;
        trace.step((Some(id), index), before, flags, false, None, facts);
    }
    if pending == 0 {
        Ok(flags)
    } else {
        bundled(facts, pending, flags)
    }
}

impl Game {
    pub(crate) fn evaluate(&self, seat: usize, action: &Action) -> Result<Verdict, String> {
        self.judge(seat, action, false, &mut ())
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn traced(
        &self,
        action: &Action,
        preview: bool,
    ) -> (Result<Verdict, String>, Vec<serde_json::Value>) {
        let mut trace = Vec::new();
        let result = self.judge(self.turn, action, preview, &mut trace);
        (result, trace)
    }

    // The editor also needs a rejected verdict as data, so it can compare
    // the named module with the official decision side by side.
    fn judge<T: Trace>(
        &self,
        seat: usize,
        action: &Action,
        preview: bool,
        trace: &mut T,
    ) -> Result<Verdict, String> {
        let Action::Play {
            cards,
            jokers,
            factors,
        } = action
        else {
            return Err(BAD.into());
        };
        let s = &self.settings;
        if cards.is_empty() {
            return Err("手札から出す札を選んでください。".into());
        }
        if cards.len() > 128
            || factors.len() > 64
            || jokers.len() > 128
            || action.used().len() > 128
        {
            return Err("一度に出す札は式も含めて128枚までにしてください。".into());
        }
        let classic = s.is_classic();
        let solo = cards.len() == 1 && cards[0] == "X" && factors.is_empty();
        let raw_x = s.is_raw() && cards.iter().any(|c| c == "X") && !solo;
        let mut xs = &jokers[..];
        let n = if classic || solo || raw_x {
            BigUint::default()
        } else {
            number(cards, &mut xs, s.base)?
        };
        let valid_product =
            !factors.is_empty() && !classic && expression(&n, factors, &mut xs, s.base)?;
        if !xs.is_empty() {
            return Err("ジョーカーの枚数と宣言を合わせてください。".into());
        }
        let mut facts = Facts::default();
        facts.ranking(self.previous());
        let allowed = mask(s);
        facts.cards = cards
            .iter()
            .map(|c| (rank(c) as i32, suit(c) as i32))
            .collect();
        facts.values = jokers.iter().map(|v| *v as i32).collect();
        facts.hand_sizes = self.hands.iter().map(|h| h.len() as i32).collect();
        let f = &mut facts.slots;
        f[0] = cards.len() as i32;
        if let Some(prev) = &self.field {
            f[3] = prev.cards.len() as i32;
            f[4] = n.cmp(&prev.value.parse::<BigUint>().unwrap_or_default()) as i32;
            f[13] = (prev.value == "X") as i32;
            f[22] = prev
                .value
                .parse()
                .unwrap_or(if prev.value == "X" { 13 } else { -1 });
            f[23] = prev.stair as i32;
        }
        f[5] = self.revolution as i32;
        f[6] = seat as i32;
        f[7] = self.hands.len() as i32;
        f[8] = if raw_x { -1 } else { n.to_i32().unwrap_or(-1) };
        let (check_kind, check_semi) = classification(s);
        if !classic && !solo && !raw_x && check_kind {
            if qk_math::is_prime(&n) {
                f[9] = 1
            } else if f[8] != 1 {
                f[9] = 4;
                if check_semi
                    && factors.is_empty()
                    && qk_math::check_semiprime(&n)
                        .ok_or("半素数判定の計算上限を超えました。別の数を選んでください。")?
                {
                    f[9] |= 2
                }
            }
        }
        f[10] = jokers.len() as i32;
        f[11] = !factors.is_empty() as i32;
        f[12] = solo as i32;
        f[14] = valid_product as i32;
        f[17] = self.drew as i32;
        f[18] = self.remaining() as i32;
        f[19] = action.used().len() as i32;
        f[20] = s.base as i32;
        f[21] = self.log.len() as i32;
        f[24] = self.single_jokers as i32;
        if !s.modules.is_empty() {
            facts.public = Some(Public::from(self, factors));
            if !classic && !solo && !raw_x {
                facts.value = n.to_u128();
            }
        }
        let mut flags = hand_rules(s, &mut facts, allowed, trace)?;
        let mut penalties = Vec::new();
        let mut draws = Vec::new();
        for (i, m) in s.modules.iter().enumerate() {
            if m.replaces.is_some() {
                continue;
            }
            facts.slots[25] = flags;
            (facts.params, facts.lists) = s.arguments(m);
            let mut runner = custom(m)?;
            if runner.penalty.is_some() {
                penalties.push((i, m));
            }
            if runner.draw_for.is_some() {
                draws.push((i, m));
            }
            facts.reads = Reads::new(T::ENABLED, m, "rule");
            let change = runner.run(&mut facts)?;
            let verdict = change & 255;
            if !matches!(verdict, 0 | 1 | 2 | 128) || !(0..32768).contains(&change) {
                return Err(facts.reads.invalid_rule(change));
            }
            if verdict != 0 {
                flags = flags & !255 | verdict;
            }
            if change & 16384 != 0 {
                flags &= !0x3f00;
            }
            flags |= change & 0x3f00;
            trace.step((None, Some(i)), facts.slots[25], flags, false, None, &facts);
            if verdict == 128 && !preview {
                if T::ENABLED {
                    for (j, next) in s.modules.iter().enumerate().skip(i + 1) {
                        if next.replaces.is_none() {
                            trace.step((None, Some(j)), flags, flags, true, None, &facts);
                        }
                    }
                }
                return Err(format!(
                    "「{}」の条件を満たしません。別の札を選んでください。",
                    m.name
                ));
            }
        }
        match flags & 255 {
            1 | 2 => {}
            128..=131 if preview => {}
            128 => return Err("場と同じ枚数の札を選んでください。".into()),
            129 => {
                return Err(if self.revolution {
                    "革命中です。場より小さい数を出してください。"
                } else {
                    "場より大きい数を出してください。"
                }
                .into())
            }
            130 => {
                return Err("同じ数字の組か、同じスートで連続した3枚以上を出してください。".into())
            }
            131 => return Err("合成数出しは使えません。因数を外してください。".into()),
            _ => return Err(BAD.into()),
        }
        if flags & 255 == 2
            && (T::ENABLED
                || !penalties.is_empty()
                || s.modules
                    .iter()
                    .any(|m| m.replaces == Some(SystemRule::Penalty)))
        {
            facts.slots[25] = flags;
            let replaced = s
                .modules
                .iter()
                .position(|m| m.replaces == Some(SystemRule::Penalty));
            facts.reads = replaced
                .map(|i| Reads::new(T::ENABLED, &s.modules[i], "policy"))
                .unwrap_or_default();
            facts.penalty = resolve_policy(
                s,
                Policy::Penalty,
                &[facts.slots[19]],
                None,
                &mut facts.reads,
            )?;
            if T::ENABLED && s.has_rule(SystemRule::Penalty) {
                trace.step(
                    (Some(SystemRule::Penalty), replaced),
                    flags,
                    flags,
                    false,
                    Some(facts.penalty),
                    &facts,
                );
            }
            if replaced.is_some() || !penalties.is_empty() {
                flags = (flags & !PENALTY_MASK) | ((facts.penalty + 1) << 21);
            }
            for (i, m) in penalties {
                let mut runner = custom(m)?;
                let f = runner.penalty.ok_or(BAD)?;
                (facts.params, facts.lists) = s.arguments(m);
                facts.reads = Reads::new(T::ENABLED, m, "penalty");
                let amount = runner.execute(f, &mut facts)?;
                trace.step(
                    (None, Some(i)),
                    facts.slots[25],
                    facts.slots[25],
                    false,
                    Some(if amount == -1 { facts.penalty } else { amount }),
                    &facts,
                );
                if amount == -1 {
                    continue;
                }
                if !(0..=54).contains(&amount) {
                    return Err(facts.reads.invalid(
                        amount,
                        &format!(
                            "「{}」のペナルティは0〜54枚か変更なしの-1を指定してください。",
                            m.name
                        ),
                    ));
                }
                facts.penalty = amount;
                flags = (flags & !PENALTY_MASK) | ((amount + 1) << 21);
            }
        }
        // Do not run effects when reconstructing an editor's initial field.
        let draw_for = if seat == self.turn && flags & 255 == 1 && !draws.is_empty() {
            draw_for::resolve(self, &draws, &mut facts, flags, trace)?
        } else {
            None
        };
        let value = if solo {
            "X".into()
        } else if classic {
            ((flags >> 16) & 15).to_string()
        } else {
            n.to_string()
        };
        let field = Field {
            seat,
            cards: cards.clone(),
            jokers: jokers
                .iter()
                .take(cards.iter().filter(|c| *c == "X").count())
                .copied()
                .collect(),
            value,
            stair: flags & (1 << 20) != 0,
        };
        Ok(Verdict {
            field,
            flags,
            penalty: flags & 255 == 2,
            draw_for,
        })
    }
}

/// A single declaration from the code editor. Start with the standard
/// two-seat context, independent of seat count requirements of setup().
/// Interactive trials additionally validate the actual requested deal.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn inspect(
    module: Module,
    cards: Vec<u8>,
    field: Vec<u8>,
) -> Result<serde_json::Value, String> {
    let suit_cards = |ranks: Vec<u8>| -> Result<Vec<String>, String> {
        if ranks.len() > 11
            || ranks.iter().any(|&r| !(1..=14).contains(&r))
            || ranks.len() > 1 && ranks.contains(&14)
        {
            return Err("A〜Kの札を11枚以内、またはXを1枚で試してください。".into());
        }
        Ok(ranks
            .into_iter()
            .map(|r| {
                if r == 14 {
                    "X".into()
                } else {
                    format!("{}s", letter(r))
                }
            })
            .collect())
    };
    let mut game = Game::new(SystemRule::example_settings(&module), 2, Some(0))?;
    game.turn = 0;
    let action = Action::Play {
        cards: suit_cards(cards)?,
        jokers: vec![],
        factors: vec![],
    };
    if !field.is_empty() {
        let cards = suit_cards(field)?;
        let value = if cards[0] == "X" {
            game.single_jokers = 1;
            "X".into()
        } else {
            number(&cards, &mut &[][..], 10)?.to_string()
        };
        game.field = Some(Field {
            seat: 1,
            cards,
            value,
            jokers: vec![],
            stair: false,
        });
    }
    inspect_turn(module, game, &action, false)
}

/// The richer form supplies a prevalidated turn (including expressions,
/// wildcard declarations and suits) instead of rank-only input.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn inspect_turn(
    module: Module,
    mut game: Game,
    action: &Action,
    trace: bool,
) -> Result<serde_json::Value, String> {
    let prior = game.judge(game.turn, action, true, &mut ())?.flags;
    game.settings.modules.push(module);
    game.settings.validate()?;
    let (result, steps) = if trace {
        game.traced(action, true)
    } else {
        (game.judge(game.turn, action, true, &mut ()), vec![])
    };
    let verdict = result?;
    let flags = verdict.flags;
    let module = &game.settings.modules[0];
    let mut hooks = Vec::new();
    let policy = if let Some(id) = module.replaces.filter(|id| id.policy()) {
        let n = game.hands.len() as i32;
        let (query, args) = match id {
            SystemRule::DealAll => (Policy::HandSize, vec![]),
            SystemRule::DiamondStart => (Policy::First, vec![0, 1, n]),
            SystemRule::Exchange => (Policy::Exchange, vec![0, n]),
            SystemRule::ExchangeOrder => (Policy::ExchangeOrder, vec![2]),
            SystemRule::Draw => (Policy::Draw, vec![0, 0, 1]),
            SystemRule::Refill => (Policy::Refill, vec![]),
            SystemRule::FirstWin => (Policy::FirstWin, vec![1, 1, n - 1, 2, 1]),
            SystemRule::Give => (Policy::Give, game.give_choices().to_vec()),
            SystemRule::Discard => (Policy::Discard, game.discard_conditions().to_vec()),
            SystemRule::PassLock => (Policy::Turn, vec![0]),
            SystemRule::Penalty => (Policy::Penalty, vec![action.used().len() as i32]),
            _ => unreachable!(),
        };
        let current = matches!(query, Policy::Give | Policy::Discard).then_some(&game);
        let mut reads = Reads::new(trace, module, "policy");
        let value = resolve_policy(&game.settings, query, &args, current, &mut reads)?;
        reads.hook(&mut hooks, "policy", 0);
        Some(value)
    } else {
        None
    };
    let (params, lists) = game.settings.arguments(module);
    let mut facts = Facts {
        params,
        lists,
        ..Facts::default()
    };
    facts.slots[7] = game.hands.len() as i32;
    facts.slots[20] = game.settings.base as i32;
    facts.slots[26] = game.settings.hand_size as i32;
    let mut run = |name: &'static str,
                   mut facts: Facts,
                   hook: fn(&Runner) -> Option<TypedFunc<(), i32>>|
     -> Result<i32, String> {
        let mut runner = custom(module)?;
        if let Some(f) = hook(&runner) {
            facts.reads = Reads::new(trace, module, name);
            let value = runner.execute(f, &mut facts)?;
            let problem = match name {
                "setup" if value & !0x7fffff7f != 0 || value >> 8 & 255 > 54 => {
                    Some("setup() の効果や追加枚数を確認してください。追加は54枚までです。")
                }
                "forbid" if value & !97 != 0 => {
                    Some("forbid() では1・32・64を組み合わせてください。禁止しないときは0です。")
                }
                "conceal" | "conceal(spectator)" if value < 0 || value & 248 != 0 => {
                    Some("conceal() の公開範囲と席の指定を確認してください。")
                }
                _ => None,
            };
            if let Some(msg) = problem {
                return Err(facts.reads.invalid(value, msg));
            }
            facts.reads.hook(&mut hooks, name, 0);
            Ok(value)
        } else {
            Ok(0)
        }
    };
    let setup = run("setup", facts, |r| r.setup)?;
    let forbidden = run("forbid", public_turn(&game, module), |r| r.forbid)?;
    let mut seat_view = public_turn(&game, module);
    seat_view.slots[31] = game.turn as i32;
    let conceal = run("conceal", seat_view, |r| r.conceal)?;
    let mut spectator_view = public_turn(&game, module);
    spectator_view.slots[31] = -1;
    let spectator = run("conceal(spectator)", spectator_view, |r| r.conceal)?;
    let mut response = serde_json::json!({
        "flags":flags,"prior":prior,"setup":setup,"forbidden":forbidden,"policy":policy,
        "conceal":conceal,"spectator":spectator,
    });
    if let Some(draw) = verdict.draw_for {
        draw.write(&mut response);
    }
    if trace {
        response["trace"] = serde_json::Value::Array(steps);
        if !hooks.is_empty() {
            response["hookReads"] = serde_json::Value::Array(hooks);
        }
    }
    Ok(response)
}

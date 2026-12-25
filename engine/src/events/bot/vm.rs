use super::*;
use std::{sync::OnceLock, time::Instant};
use wasmi::{
    Caller, Error, Instance, InstancePre, Linker, ResumableCall, Store, StoreLimits,
    StoreLimitsBuilder, Val,
};
type Vm<T> = std::result::Result<T, Error>;
const SDK_VERSION: u8 = 1;
const INIT_FUEL: u64 = 2_000_000;
const TURN_FUEL: u64 = 24_000_000;

fn init_error(e: Error) -> String {
    if e.as_trap_code() == Some(wasmi::core::TrapCode::OutOfFuel) {
        format!("botの初期化で処理量が上限（{}万fuel）に達しました。グローバル変数の初期値を求める計算を減らしてください。", INIT_FUEL / 10_000)
    } else {
        e.to_string()
    }
}

fn bad() -> Error {
    Error::new("botのWasm、入力または処理量を確認してください。")
}

fn compile(wasm: &str) -> Result<Module> {
    if wasm.len() > 128 * 1024 {
        return Err("botのWasmが大きすぎます。".into());
    }
    let bytes = STANDARD
        .decode(wasm)
        .map_err(|_| "botのWasmを読み込めません。")?;
    let mut config = Config::default();
    config.consume_fuel(true);
    let module =
        Module::new(&Engine::new(&config), bytes.as_slice()).map_err(|_| bad().to_string())?;
    check_sdk(&module, "qk.bot.sdk", SDK_VERSION, "bot")?;
    Ok(module)
}
struct Host {
    search: Option<Search>,
    deadline: Option<Instant>,
    best: Option<Input>,
    limits: StoreLimits,
    buffer: Vec<u8>,
    generating: bool,
    after: Option<Value>,
}
fn load(module: &Module, search: Option<Search>) -> Vm<(Store<Host>, InstancePre)> {
    let engine = module.engine();
    let mut linker = Linker::new(engine);
    linker
        .func_wrap("env", "abort", |_: i32, _: i32, _: i32, _: i32| -> Vm<()> {
            Err(bad())
        })
        .unwrap();
    linker.func_wrap("bot", "query", query).unwrap();
    linker.func_wrap("bot", "submit", submit).unwrap();
    let limits = StoreLimitsBuilder::new()
        .memory_size(1024 * 1024)
        .instances(1)
        .memories(1)
        .tables(1)
        .table_elements(512)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(
        engine,
        Host {
            search,
            deadline: None,
            best: None,
            limits,
            buffer: vec![],
            generating: false,
            after: None,
        },
    );
    store.limiter(|h| &mut h.limits);
    store.set_fuel(INIT_FUEL)?;
    let instance = linker.instantiate(&mut store, module)?;
    Ok((store, instance))
}
pub(in crate::events) fn validate(wasm: &str) -> Result<()> {
    let module = module(wasm)?;
    load(&module, None).map_err(|e| {
        if e.as_trap_code() == Some(wasmi::core::TrapCode::OutOfFuel) {
            init_error(e)
        } else {
            bad().to_string()
        }
    })?;
    use wasmi::core::ValType::I32;
    if let Some(export) = module.get_export("generate") {
        if !matches!(export, wasmi::ExternType::Func(ty) if ty.params() == [I32, I32] && ty.results().is_empty())
        {
            return Err("generate(level: i32, seed: i32): void の形式を確認してください。".into());
        }
    }
    match module.get_export("choose") {
        Some(wasmi::ExternType::Func(ty)) if ty.params() == [I32, I32] && ty.results() == [I32] => {
            Ok(())
        }
        _ => Err("choose(level: i32, seed: i32): i32 を公開してください。".into()),
    }
}
#[derive(Deserialize)]
struct Catalog {
    profiles: Vec<Profile>,
    strategies: BTreeMap<String, String>,
    programs: BTreeMap<String, String>,
    auto: String,
}
fn catalog() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../../../rules/bots.json")).unwrap())
}
#[derive(Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub level: u8,
}

pub fn profiles() -> &'static [Profile] {
    &catalog().profiles
}

pub fn strategy(preset: &str) -> Option<&'static str> {
    catalog()
        .programs
        .get(catalog().strategies.get(preset)?)
        .map(String::as_str)
}

pub(crate) fn patterns(name: &str) -> Option<&'static [(u8, String)]> {
    // Review and SDK loadBook use the same tables as the compiled bots.
    type Books = BTreeMap<String, Vec<(u8, String)>>;
    static BOOKS: OnceLock<Books> = OnceLock::new();
    BOOKS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../../../rules/bots/patterns.json")).unwrap()
        })
        .get(name)
        .map(Vec::as_slice)
}

// Never cache arbitrary uploads. Match distributed strategies by their full
// bytecode, independently of the room type or author-supplied metadata.
fn packaged(wasm: &str) -> Option<&'static OnceLock<Module>> {
    static CACHE: OnceLock<BTreeMap<&'static str, OnceLock<Module>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            catalog()
                .programs
                .values()
                .map(String::as_str)
                .chain([catalog().auto.as_str()])
                .map(|wasm| (wasm, OnceLock::new()))
                .collect()
        })
        .get(wasm)
}

fn is_packaged(wasm: &str) -> bool {
    packaged(wasm).is_some()
}

fn module(wasm: &str) -> Result<Module> {
    match packaged(wasm) {
        Some(cell) => Ok(cell
            .get_or_init(|| compile(wasm).expect("bot catalog"))
            .clone()),
        None => compile(wasm),
    }
}

#[derive(Clone)]
pub(super) struct Program {
    module: Module,
    extended_budget: bool,
}

impl Program {
    pub(super) fn new(wasm: Option<&str>, trial: bool) -> Result<Self> {
        let wasm = wasm.unwrap_or(&catalog().auto);
        Ok(Self {
            module: module(wasm)?,
            // Edited examples get the same fixed budget in a trial.
            extended_budget: trial || is_packaged(wasm),
        })
    }

    pub(super) fn steps(&self, level: u8) -> usize {
        if self.extended_budget {
            18 + level as usize * 9
        } else {
            4 + level as usize * 2
        }
    }

    pub(super) fn generate(self, search: Search, level: u8, seed: u64) -> Result<Search> {
        let mut turn = self.start(search, level, seed, None)?;
        turn.index(true)?;
        turn.store
            .data_mut()
            .search
            .take()
            .ok_or_else(|| bad().to_string())
    }

    pub(super) fn review(self, search: Search, level: u8, seed: u64) -> Result<i32> {
        let mut turn = self.start(search, level, seed, None)?;
        turn.store.data_mut().generating = false;
        turn.index(false)?.ok_or_else(|| bad().to_string())
    }

    pub(super) fn generates(&self) -> bool {
        self.module.get_export("generate").is_some()
    }

    pub(super) fn start(
        self,
        search: Search,
        level: u8,
        seed: u64,
        deadline: Option<Instant>,
    ) -> Result<Thinking> {
        let (mut store, instance) = load(&self.module, Some(search)).map_err(init_error)?;
        // Instantiation and the optional Wasm start function always have a hard limit.
        let instance = instance.start(&mut store).map_err(init_error)?;
        let init_used = INIT_FUEL - store.get_fuel().unwrap();
        if self.extended_budget {
            store.set_fuel(TURN_FUEL).unwrap();
        }
        store.data_mut().deadline = deadline;
        store.data_mut().generating = self.generates();
        Ok(Thinking {
            store,
            instance,
            args: [Val::I32(level.into()), Val::I32(seed as i32)],
            paused: None,
            init_used,
            limit: if self.extended_budget {
                TURN_FUEL
            } else {
                INIT_FUEL
            },
        })
    }
}

/// A single, isolated invocation. The Wasm stack and memory survive each yield.
pub struct Thinking {
    store: Store<Host>,
    instance: Instance,
    args: [Val; 2],
    paused: Option<ResumableCall>,
    init_used: u64,
    limit: u64,
}

const SLICE: u64 = 250_000;

impl Thinking {
    pub(super) fn trial_fuel(&self) -> BotFuel {
        BotFuel {
            init: self.init_used,
            init_limit: INIT_FUEL,
            used: self.limit - self.store.get_fuel().unwrap(),
            limit: self.limit,
        }
    }

    fn fuel_error(&self) -> String {
        let name = if self.store.data().generating {
            "generate"
        } else {
            "choose"
        };
        if self.store.data().deadline.is_some() {
            return format!("botの {name} に1回の実行枠（{}万fuel）を超える命令があります。一度に処理するデータを減らしてください。", SLICE / 10_000);
        }
        format!("botの {name} で1操作の処理量が上限（{}万fuel）に達しました。ループの終了条件を確認し、候補や試行の数を減らしてください。", self.limit / 10_000)
    }

    fn execution_error(&self, e: &Error) -> String {
        if e.as_trap_code() == Some(wasmi::core::TrapCode::OutOfFuel) {
            self.fuel_error()
        } else {
            e.to_string()
        }
    }

    /// None means the caller should return this turn to the back of the queue.
    pub fn step(&mut self) -> Result<Option<(Input, u64)>> {
        let h = self.store.data_mut();
        if h.deadline.is_some_and(|end| Instant::now() >= end) {
            let input = h.best.take().ok_or("botの思考時間が終了しました。")?;
            return Ok(Some((input, h.search.as_ref().unwrap().delay)));
        }
        let Some(index) = self.index(false)? else {
            return Ok(None);
        };
        self.store
            .data_mut()
            .search
            .as_mut()
            .unwrap()
            .decision(index)
            .map(Some)
    }

    fn index(&mut self, generate_only: bool) -> Result<Option<i32>> {
        let deadline = self.store.data().deadline;
        if deadline.is_some() {
            self.store.set_fuel(SLICE).map_err(|e| e.to_string())?;
        }
        loop {
            let generating = self.store.data().generating;
            let mut output = [Val::I32(0)];
            let results = if generating {
                &mut output[..0]
            } else {
                &mut output[..]
            };
            let call = match self.paused.take() {
                None => {
                    let name = if generating { "generate" } else { "choose" };
                    self.instance
                        .get_func(&self.store, name)
                        .ok_or_else(|| bad().to_string())?
                        .call_resumable(&mut self.store, &self.args, results)
                }
                Some(ResumableCall::OutOfFuel(pause)) => pause.resume(&mut self.store, results),
                Some(ResumableCall::HostTrap(pause)) => {
                    let value = pause.host_error().downcast_ref::<Yield>().unwrap().0;
                    pause.resume(&mut self.store, &[Val::I32(value)], results)
                }
                Some(ResumableCall::Finished) => unreachable!(),
            }
            .map_err(|e| self.execution_error(&e))?;
            match call {
                ResumableCall::Finished if generating => {
                    self.store.data_mut().generating = false;
                    if generate_only {
                        return Ok(None);
                    }
                }
                ResumableCall::Finished => {
                    return output[0].i32().map(Some).ok_or_else(|| bad().to_string())
                }
                ResumableCall::HostTrap(ref p)
                    if p.host_error().downcast_ref::<Yield>().is_none() =>
                {
                    return Err(self.execution_error(p.host_error()));
                }
                ResumableCall::OutOfFuel(ref p)
                    if deadline.is_none() || p.required_fuel() > SLICE =>
                {
                    return Err(self.fuel_error());
                }
                _ => {
                    self.paused = Some(call);
                    return Ok(None);
                }
            }
        }
    }
}

// Return the result of a completed host call on resume, without repeating it.
#[derive(Debug)]
struct Yield(i32);
impl std::fmt::Display for Yield {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("bot yield")
    }
}
impl wasmi::core::HostError for Yield {}

fn charge(c: &mut Caller<Host>, cost: u64) -> Vm<()> {
    let fuel = c.get_fuel()?;
    if c.data().deadline.is_some() {
        c.set_fuel(fuel.saturating_sub(cost))
    } else {
        c.set_fuel(
            fuel.checked_sub(cost)
                .ok_or(wasmi::core::TrapCode::OutOfFuel)?,
        )
    }
}
fn input(c: &Caller<Host>, ptr: i32) -> Vm<Input> {
    let mem = c
        .get_export("memory")
        .and_then(|m| m.into_memory())
        .ok_or_else(bad)?;
    let json = host::read(mem.data(c), ptr)?;
    serde_json::from_str(&json).map_err(|_| bad())
}
fn submit(mut c: Caller<Host>, ptr: i32) -> Vm<i32> {
    charge(&mut c, 10000)?;
    if c.data().generating {
        return Err(Error::new("submit は choose の中で呼んでください。"));
    }
    let input = input(&c, ptr)?;
    c.data_mut().search.as_mut().ok_or_else(bad)?.submitted = Some(input);
    Ok(-2)
}
fn query(mut c: Caller<Host>, key: i32, a: i32, b: i32) -> Vm<i32> {
    let cost = match key {
        16 => 100000,
        58 => 1000,
        17 => 1000 + c.data().buffer.len() as u64,
        18 | 19 | 53 | 54 | 57 => 5000,
        22 => 10000,
        27 | 31 => 250000,
        30 | 36 | 49 => 50000,
        29 | 38..=40 | 42 | 48 => 5000,
        _ => 100,
    };
    charge(&mut c, cost)?;
    let pause = c.data().deadline.is_some() && (matches!(key, 11 | 23) || c.get_fuel()? == 0);
    let value = answer(c, key, a, b)?;
    if pause {
        return Err(Error::host(Yield(value)));
    }
    Ok(value)
}
fn answer(mut c: Caller<Host>, key: i32, a: i32, b: i32) -> Vm<i32> {
    if !c.data().generating && matches!(key, 22 | 27 | 29..=39 | 42 | 43 | 47..=51) {
        return Err(Error::new(
            "候補の追加・削除とブックの照合は generate の中で行ってください。",
        ));
    }
    if matches!(key, 27 | 29..=52 | 57) {
        let text = if matches!(key, 30 | 31 | 38 | 39 | 51 | 57) {
            let mem = c
                .get_export("memory")
                .and_then(|m| m.into_memory())
                .ok_or_else(bad)?;
            host::read(mem.data(&c), if key == 57 { b } else { a })?
        } else {
            String::new()
        };
        let h = c.data_mut();
        return h
            .search
            .as_mut()
            .ok_or_else(bad)?
            .book_query(key, a, b, &text, &mut h.buffer)
            .ok_or_else(bad);
    }
    if key == 17 {
        let mem = c
            .get_export("memory")
            .and_then(|m| m.into_memory())
            .ok_or_else(bad)?;
        let (data, h) = mem.data_and_store_mut(&mut c);
        data.get_mut(a as usize..)
            .and_then(|d| d.get_mut(..h.buffer.len()))
            .ok_or_else(bad)?
            .copy_from_slice(&h.buffer);
        return Ok(0);
    }
    // Only traverse this seat's projection and static preset data.
    if matches!(key, 18 | 19 | 53 | 54) {
        let mem = c
            .get_export("memory")
            .and_then(|m| m.into_memory())
            .ok_or_else(bad)?;
        let path = host::read(mem.data(&c), a)?;
        let h = c.data_mut();
        let search = h.search.as_ref().ok_or_else(bad)?;
        let preset = search.simulation.root.preset();
        let value = match key {
            53 => preset["params"].get(&path),
            54 => {
                return Ok(items(&preset["events"]["onPlay"])
                    .iter()
                    .any(|id| id == &path)
                    .into())
            }
            _ if b == 0 => search.view.pointer(&path),
            _ => h
                .after
                .as_ref()
                .ok_or_else(|| {
                    Error::new(
                        "afterValue と afterSize は sampleWith の評価関数の中で使ってください。",
                    )
                })?
                .pointer(&path),
        };
        if key == 19 {
            return Ok(value
                .and_then(Value::as_array)
                .map_or(-1, |v| v.len() as i32));
        }
        let text = match value {
            Some(Value::String(s)) => s.as_str(),
            Some(v @ (Value::Number(_) | Value::Bool(_))) => &v.to_string(),
            _ => "",
        };
        h.buffer = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        return Ok(h.buffer.len() as i32);
    }
    if key == 22 {
        let input = input(&c, a)?;
        let s = c.data_mut().search.as_mut().ok_or_else(bad)?;
        let index = s.choices.len();
        if index >= MAX_CHOICES
            || !items(&s.view["actions"])
                .iter()
                .any(|action| action["id"] == input.id)
        {
            return Err(bad());
        }
        s.choices.push(forms::choice(
            input,
            &s.view,
            number_base(&s.simulation.root),
            b,
        ));
        return Ok(index as i32);
    }
    let h = c.data_mut();
    let s = h.search.as_mut().ok_or_else(bad)?;
    let v = &s.view;
    let hand = items(&v["hands"][v["turn"].as_u64().unwrap() as usize]);
    let option = || s.choices.get(a as usize).ok_or_else(bad);
    let card = || hand.get(a as usize).ok_or_else(bad);
    Ok(match key {
        0 => s.choices.len() as i32,
        1 => hand.len() as i32,
        2 => items(&v["field"])
            .last()
            .map_or(0, |r| items(&r["cards"]).len()) as i32,
        3 => crate::cards::face_value(string(&card()?["card"])),
        4 => card()?["id"].as_i64().ok_or_else(bad)? as i32,
        5 => option()?.input.cards.values().map(Vec::len).sum::<usize>() as i32,
        6 => option()?
            .number
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count() as i32,
        7 => match option()?.input.id.as_str() {
            "play" => 1,
            "draw" => 2,
            "pass" => 3,
            _ => 0,
        },
        8 => option()?.plan,
        9 => option()?.guess.into(),
        10 => option()?
            .number
            .as_bytes()
            .get(b as usize)
            .filter(|n| n.is_ascii_digit())
            .map_or(-1, |n| i32::from(*n - b'0')),
        11 => s
            .simulation
            .sample(&option()?.input, b.clamp(0, 3) as usize),
        12 => option()?.replies,
        58 => option()?
            .input
            .cards
            .get("cards")
            .and_then(|ids| ids.get(b as usize))
            .and_then(|id| hand.iter().position(|card| card["id"] == *id))
            .map_or(-1, |pos| pos as i32),
        13 => option()?.input.rows.contains_key("factors").into(),
        14 => {
            s.delay = a.clamp(500, 4500) as u64;
            0
        }
        15 => v["revision"].as_i64().unwrap_or_default() as i32,
        16 => {
            let json = if a == -1 {
                v.to_string()
            } else {
                serde_json::to_string(&option()?.input).map_err(|_| bad())?
            };
            if json.len() > 256 * 1024 {
                return Err(bad());
            }
            h.buffer = json.encode_utf16().flat_map(u16::to_le_bytes).collect();
            h.buffer.len() as i32
        }
        55 => s
            .simulation
            .deck_counts
            .iter()
            .enumerate()
            .filter(|(rank, _)| a & (1 << rank) != 0)
            .map(|(_, n)| n)
            .sum(),
        20 => s.built_in_bots_only.into(),
        21 => s.play_count as i32,
        24 => h.deadline.map_or(0, |end| {
            end.saturating_duration_since(Instant::now())
                .as_millis()
                .min(i32::MAX as u128) as i32
        }),
        25 => {
            h.best = Some(option()?.input.clone());
            a
        }
        23 => {
            if h.after.is_some() {
                return Err(Error::new(
                    "sampleWith の評価中は sampleWith を呼び出せません。",
                ));
            }
            match s
                .simulation
                .project(&option()?.input, b.clamp(0, 3) as usize, &s.view)
            {
                Ok(view) => {
                    h.after = Some(view);
                    1
                }
                Err(code) => code,
            }
        }
        56 => {
            h.after = None;
            0
        }
        _ => return Err(bad()),
    })
}

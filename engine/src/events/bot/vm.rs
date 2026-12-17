use super::*;
use std::sync::OnceLock;
use wasmi::{
    Caller, Error, Instance, InstancePre, Linker, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};
type Vm<T> = std::result::Result<T, Error>;
fn bad() -> Error {
    Error::new("botのWasm、入力または処理量を確認してください。")
}

fn compile(wasm: &str) -> Result<Module> {
    if wasm.len() > 96 * 1024 {
        return Err("botのWasmが大きすぎます。".into());
    }
    let bytes = STANDARD
        .decode(wasm)
        .map_err(|_| "botのWasmを読み込めません。")?;
    let mut config = Config::default();
    config.consume_fuel(true);
    Module::new(&Engine::new(&config), bytes.as_slice()).map_err(|_| bad().to_string())
}
fn builtin(id: &str) -> Module {
    static BUILT: OnceLock<BTreeMap<String, Module>> = OnceLock::new();
    BUILT.get_or_init(|| {
        let catalog: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../../../../rules/bots.json")).unwrap();
        catalog
            .into_iter()
            .map(|(k, v)| (k, compile(&v).expect("bot catalog")))
            .collect()
    })[id]
        .clone()
}
struct Host<'a> {
    search: Option<&'a mut Search>,
    limits: StoreLimits,
    buffer: Vec<u8>,
}
fn load<'a>(module: &Module, search: Option<&'a mut Search>) -> Vm<(Store<Host<'a>>, InstancePre)> {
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
            limits,
            buffer: vec![],
        },
    );
    store.limiter(|h| &mut h.limits);
    store.set_fuel(2_000_000)?;
    let instance = linker.instantiate(&mut store, module)?;
    Ok((store, instance))
}
fn entry(store: &Store<Host>, instance: Instance) -> Vm<TypedFunc<(i32, i32), i32>> {
    instance.get_typed_func(store, "choose")
}
pub(super) fn validate(wasm: &str) -> Result<()> {
    let module = compile(wasm)?;
    load(&module, None).map_err(|_| bad().to_string())?;
    use wasmi::core::ValType::I32;
    match module.get_export("choose") {
        Some(wasmi::ExternType::Func(ty)) if ty.params() == [I32, I32] && ty.results() == [I32] => {
            Ok(())
        }
        _ => Err("choose(level: i32, seed: i32): i32 を公開してください。".into()),
    }
}
pub(super) fn choose(policy: &Policy, search: &mut Search, level: u8, seed: u64) -> Result<i32> {
    let module = match policy {
        Policy::General => builtin("general"),
        Policy::Family => builtin("family"),
        Policy::Prime => builtin("prime"),
        Policy::Custom(wasm) => compile(wasm)?,
        Policy::Auto => return Err("botの種類を確認してください。".into()),
    };
    let (mut store, instance) = load(&module, Some(search)).map_err(|e| e.to_string())?;
    let instance = instance.start(&mut store).map_err(|e| e.to_string())?;
    entry(&store, instance)
        .and_then(|f| f.call(&mut store, (level.into(), seed as i32)))
        .map_err(|e| e.to_string())
}

fn charge(c: &mut Caller<Host>, cost: u64) -> Vm<()> {
    c.set_fuel(c.get_fuel()?.checked_sub(cost).ok_or_else(bad)?)
}
fn submit(mut c: Caller<Host>, ptr: i32) -> Vm<i32> {
    charge(&mut c, 10000)?;
    let mem = c
        .get_export("memory")
        .and_then(|m| m.into_memory())
        .ok_or_else(bad)?;
    let json = host::read(mem.data(&c), ptr)?;
    let input: Input = serde_json::from_str(&json).map_err(|_| bad())?;
    c.data_mut().search.as_mut().ok_or_else(bad)?.submitted = Some(input);
    Ok(-2)
}
fn query(mut c: Caller<Host>, key: i32, a: i32, b: i32) -> Vm<i32> {
    charge(&mut c, if key == 16 || key == 17 { 100000 } else { 100 })?;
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
        3 => crate::cards::rank(string(&card()?["card"])).into(),
        4 => card()?["id"].as_i64().ok_or_else(bad)? as i32,
        5 => option()?.input.cards.values().map(Vec::len).sum::<usize>() as i32,
        6 => option()?.number.len() as i32,
        7 => match option()?.input.id.as_str() {
            "play" => 1,
            "draw" => 2,
            "pass" => 3,
            _ => 0,
        },
        8 => option()?.plan,
        9 => option()?.guess.into(),
        10 => {
            i32::from(
                *option()?
                    .number
                    .as_bytes()
                    .get(b as usize)
                    .ok_or_else(bad)?,
            ) - 48
        }
        11 => s
            .simulation
            .as_mut()
            .ok_or_else(bad)?
            .sample(&option()?.input, b.clamp(0, 3) as usize),
        12 => option()?.replies,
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
        _ => return Err(bad()),
    })
}

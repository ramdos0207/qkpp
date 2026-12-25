use super::*;
use num_bigint::BigInt;
use num_traits::Zero;
use std::cell::Cell;
use wasmi::{Caller, Error, Linker, Memory, Store, StoreLimits, StoreLimitsBuilder};
type Vm<T> = std::result::Result<T, Error>;
fn bad() -> Error {
    Error::new("操作の権限、引数、処理量を確認してください。")
}
fn require(cond: bool) -> Vm<()> {
    if cond {
        Ok(())
    } else {
        Err(bad())
    }
}
pub(super) fn read(memory: &[u8], ptr: i32) -> Vm<String> {
    let start = ptr as usize;
    let len = u32::from_le_bytes(
        memory
            .get(start.checked_sub(4).ok_or_else(bad)?..start)
            .ok_or_else(bad)?
            .try_into()
            .unwrap(),
    ) as usize;
    require(len <= 4096 && len.is_multiple_of(2))?;
    String::from_utf16(
        &memory
            .get(start..start + len)
            .ok_or_else(bad)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .collect::<Vec<_>>(),
    )
    .map_err(|_| bad())
}
struct Host<'a, 'b> {
    r: &'a mut Run<'b>,
    limits: StoreLimits,
    buffer: Vec<u8>,
    key: Option<(String, i32, String)>,
    ranks: Vec<usize>,
}
impl Run<'_> {
    pub(super) fn call_ui(&mut self, name: &str, seat: usize) -> Result<i32> {
        self.call(&format!("ui_{name}"), seat, name)
    }

    pub(super) fn call(
        &mut self,
        name: &str,
        seat: usize,
        label: impl std::fmt::Display,
    ) -> Result<i32> {
        let module = self.module;
        let engine = module.engine();
        let mut linker = Linker::new(engine);
        linker.func_wrap("events", "call", invoke).unwrap();
        linker
            .func_wrap("env", "abort", |_: i32, _: i32, _: i32, _: i32| -> Vm<()> {
                Err(bad())
            })
            .unwrap();
        self.output.clear();
        let limits = StoreLimitsBuilder::new()
            .memory_size(1024 * 1024)
            .instances(1)
            .memories(1)
            .tables(1)
            .table_elements(512)
            .trap_on_grow_failure(true)
            .build();
        let remaining = RULE_FUEL - self.fuel.used;
        let fuel = remaining.min(CALLBACK_FUEL);
        let mut store = Store::new(
            engine,
            Host {
                r: self,
                limits,
                buffer: vec![],
                key: None,
                ranks: vec![],
            },
        );
        store.limiter(|h| &mut h.limits);
        store.set_fuel(fuel).unwrap();
        let result = (|| -> Vm<i32> {
            let instance = linker.instantiate(&mut store, module)?.start(&mut store)?;
            instance
                .get_typed_func::<i32, i32>(&store, name)?
                .call(&mut store, seat as i32)
        })();
        let used = fuel - store.get_fuel().unwrap();
        drop(store);
        drop(linker);
        self.fuel.used += used;
        if used > self.fuel.peak {
            self.fuel.peak = used;
            self.fuel.callback = label.to_string();
        }
        result.map_err(|e| {
            if e.as_trap_code() != Some(wasmi::core::TrapCode::OutOfFuel) {
                return format!("{name} の実行に失敗しました。{e}");
            }
            if remaining < CALLBACK_FUEL {
                format!("ルールの {label} で1操作の処理量が上限（{}万fuel）に達しました。各関数で繰り返している計算を減らしてください。", RULE_FUEL / 10_000)
            } else {
                format!("ルールの {label} で関数1回の処理量が上限（{}万fuel）に達しました。ループの終了条件を確認し、計算の回数を減らしてください。", CALLBACK_FUEL / 10_000)
            }
        })
    }
}
fn invoke(mut c: Caller<'_, Host>, key: i32, a: i32, b: i32, d: i32) -> Vm<i32> {
    // While memory and Host are borrowed we cannot access the store. Settle
    // all charges, including early returns and traps, before returning to Wasm.
    let fuel = Cell::new(c.get_fuel()?);
    let mem: Memory = c
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(bad)?;
    let (memory, h) = mem.data_and_store_mut(&mut c);
    let result = dispatch(memory, h, key, a, b, d, |cost| {
        let left = fuel.get().checked_sub(cost);
        fuel.set(left.unwrap_or(0));
        left.map(|_| ())
            .ok_or_else(|| wasmi::core::TrapCode::OutOfFuel.into())
    });
    c.set_fuel(fuel.get())?;
    result
}

// Count fixed 64-bit words independently of the host's pointer width.
fn words(n: &BigInt) -> u64 {
    n.bits().div_ceil(64).max(1)
}

fn division_cost(x: &BigInt, y: &BigInt) -> u64 {
    // Each quotient word takes one pass over the divisor.
    let divisor = words(y);
    let quotient = words(x).saturating_sub(divisor) + 1;
    40 + 4 * divisor * quotient
}

fn dispatch(
    memory: &mut [u8],
    h: &mut Host,
    key: i32,
    a: i32,
    b: i32,
    d: i32,
    charge: impl Fn(u64) -> Vm<()>,
) -> Vm<i32> {
    charge(100)?;
    let key = read(memory, key)?;
    if key == "copy" {
        charge(h.buffer.len() as u64)?;
        let start = a as usize;
        memory
            .get_mut(start..start.checked_add(h.buffer.len()).ok_or_else(bad)?)
            .ok_or_else(bad)?
            .copy_from_slice(&h.buffer);
        return Ok(0);
    }
    let s = |i| -> Vm<String> {
        let v = read(memory, i)?;
        charge(v.len() as u64)?;
        Ok(v)
    };
    let mut text = |v: &str| -> Vm<i32> {
        require(v.len() <= 4096)?;
        charge(v.len() as u64)?;
        h.buffer = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
        Ok(h.buffer.len() as i32)
    };
    let r = &mut *h.r;
    let p = &mut r.p;
    let i = a as usize;
    let phase = r.phase;
    let write = matches!(
        phase,
        Phase::Start
            | Phase::Turn
            | Phase::Play
            | Phase::Click
            | Phase::Timeout
            | Phase::Leave
            | Phase::Resolve
    );
    // The low 12 bits address a record (at most 2048 per game).
    // Zero in the high bits denotes this game. -1 denotes the pending input.
    let past = |idx: usize| {
        require(phase != Phase::Notation)?;
        if idx == r.games.len() && phase == Phase::End {
            Ok(&*p)
        } else {
            r.games.get(idx).ok_or_else(bad)
        }
    };
    let position = |n: i32| {
        if n >= 4096 {
            past((n as usize >> 12) - 1)
        } else {
            Ok(&*p)
        }
    };
    let seat = || p.seats.get(i).ok_or_else(bad);
    let record = |n: i32| {
        if n == -1 {
            Ok(&r.pending)
        } else {
            position(n)?.history.get(n as usize & 4095).ok_or_else(bad)
        }
    };
    match key.as_str() {
        "games" => Ok((r.games.len() + usize::from(phase == Phase::End)) as i32),
        "pastHistory" => Ok(past(i)?.history.len() as i32),
        "pastState" | "pastPlace" => {
            let game = past(i)?;
            if key == "pastPlace" {
                return Ok(game.seats.get(b as usize).ok_or_else(bad)?.place as i32);
            }
            let state = if b == -1 {
                &game.game_state
            } else {
                &game.seats.get(b as usize).ok_or_else(bad)?.state
            };
            text(state.get(&s(d)?).map_or("", String::as_str))
        }
        "seats" => Ok(p.seats.len() as i32),
        "turn" => Ok(p.turn as i32),
        "viewer" => Ok(r.viewer),
        "active" => Ok(seat()?.active() as i32),
        "disqualified" => Ok(seat()?.disqualified as i32),
        "placeOf" => Ok(seat()?.place as i32),
        "name" => text(r.names.get(i).ok_or_else(bad)?),
        "generation" => Ok(*r.generations.get(i).ok_or_else(bad)?),
        "length" => Ok(if a == -3 {
            p.field.len()
        } else {
            p.zone(a).ok_or_else(bad)?.len()
        } as i32),
        "card" => Ok(*p.zone(a).and_then(|z| z.get(b as usize)).ok_or_else(bad)? as i32),
        "rank" | "suit" | "symbol" => {
            let c = position(b)?.cards.get(i).ok_or_else(bad)?;
            if phase == Phase::Notation && !r.visible[i] {
                return if key == "symbol" { text("?") } else { Ok(0) };
            }
            match key.as_str() {
                "symbol" => text(if crate::cards::suit(c) == 0 {
                    c
                } else {
                    &c[..1]
                }),
                "rank" => Ok(crate::cards::face_value(c)),
                _ => Ok(crate::cards::suit(c).into()),
            }
        }
        "decl" => {
            let decl = if b >= 0 {
                record(b)?.input.declarations.get(&i)
            } else {
                r.pending
                    .input
                    .declarations
                    .get(&i)
                    .or_else(|| p.declarations.get(&i))
            };
            Ok(decl.copied().unwrap_or(-1))
        }
        "owner" => Ok(p.row(a).ok_or_else(bad)?.owner.map_or(-1, |n| n as i32)),
        "record" => {
            let Some(idx) = p.row(a).ok_or_else(bad)?.index else {
                return Ok(-2);
            };
            Ok(if idx >= p.history.len() {
                -1
            } else {
                idx as i32
            })
        }
        "tag" => text(&record(a)?.tag),
        "action" => text(&record(a)?.input.id),
        "history" => Ok(p.history.len() as i32),
        "actor" => Ok(record(a)?.actor as i32),
        "turnNumber" => Ok(record(a)?.turn as i32),
        "elapsed" => Ok(record(a)?.elapsed as i32),
        "nextPlayer" => Ok(record(a)?.next.map_or(-1, |s| s as i32)),
        "moves" => Ok(record(a)?.moves.len() as i32),
        "moved" | "from" | "to" => {
            let m = record(a)?.moves.get(b as usize).ok_or_else(bad)?;
            Ok(match key.as_str() {
                "moved" => m.0 as i32,
                "from" => m.1,
                _ => m.2,
            })
        }
        "group" => {
            let k = s(b)?;
            let rec = record(a)?;
            let cards = if k.is_empty() {
                &rec.all[..]
            } else {
                rec.input.cards.get(&k).map_or(&[][..], |v| v.as_slice())
            };
            if d == -1 {
                Ok(cards.len() as i32)
            } else {
                Ok(*cards.get(d as usize).ok_or_else(bad)? as i32)
            }
        }
        "rows" => Ok(record(a)?
            .input
            .rows
            .get(&s(b)?)
            .copied()
            .unwrap_or_default() as i32),
        "input" => Ok(record(a)?
            .input
            .values
            .get(&s(b)?)
            .copied()
            .unwrap_or_default()),
        "has" => {
            let k = s(b)?;
            let input = &record(a)?.input;
            Ok(
                (input.values.contains_key(&k)
                    || input.cards.get(&k).is_some_and(|v| !v.is_empty())) as i32,
            )
        }
        "param" | "paramString" => {
            let v = &r.preset["params"][s(a)?];
            if key == "param" {
                Ok(v.as_i64().unwrap_or_else(|| i64::from(v == true)) as i32)
            } else {
                text(string(v))
            }
        }
        "state" | "set" => {
            require(phase != Phase::Notation)?;
            let zone = s(a)?;
            let k = s(d)?;
            require(k.len() <= 128 && zone.len() <= 64)?;
            if key == "set" {
                require(write)?;
                h.key = Some((zone, b, k));
                Ok(0)
            } else {
                let (map, key) = state(p, &zone, b, k)?;
                text(map.get(&key).map_or("", String::as_str))
            }
        }
        "write" => {
            require(write)?;
            let (zone, n, k) = h.key.take().ok_or_else(bad)?;
            let (map, key) = state(p, &zone, n, k)?;
            let v = s(a)?;
            if v.is_empty() {
                map.remove(&key);
            } else {
                require(v.len() <= 1024 && (map.len() < 256 || map.contains_key(&key)))?;
                map.insert(key, v);
            }
            Ok(0)
        }
        "emit" => {
            r.output = s(a)?;
            Ok(0)
        }
        "visible" => Ok(*r.visible.get(i).ok_or_else(bad)? as i32),
        "show" => {
            require(phase == Phase::View)?;
            *r.visible.get_mut(i).ok_or_else(bad)? = b != 0;
            Ok(0)
        }
        "move" => {
            require(write && r.generations.get(i) == Some(&d) && r.pending.moves.len() < 4096)?;
            // remove searches the zones and shifts the remaining cards.
            charge(p.cards.len() as u64)?;
            let from = remove(p, i)?;
            match b {
                -1 => p.deck.push(i),
                -2 => p.discard.push(i),
                -3 => {
                    let index = (phase != Phase::Start && !(phase == Phase::Turn && p.number == 1))
                        .then_some(p.history.len());
                    if !p.field.last().is_some_and(|row| row.index == index) {
                        p.field.push(Play {
                            owner: index.map(|_| r.pending.actor),
                            index,
                            ..Default::default()
                        })
                    }
                    p.field.last_mut().unwrap().cards.push(i);
                    if let Some(&decl) = r.pending.input.declarations.get(&i) {
                        p.declarations.insert(i, decl);
                    }
                }
                _ => p.seats.get_mut(b as usize).ok_or_else(bad)?.hand.push(i),
            }
            r.generations[i] += 1;
            r.pending.moves.push((i, from, b));
            Ok(0)
        }
        "next" => {
            require(write && phase != Phase::Turn && (a == -1 || a == -2 || i < p.seats.len()))?;
            r.next = a;
            Ok(0)
        }
        "accept" | "reject" => {
            require(matches!(phase, Phase::Play | Phase::Click) && r.verdict.is_none())?;
            let msg = s(a)?;
            if key == "reject" {
                r.verdict = Some(Err(if msg.is_empty() {
                    "この操作はできません。".into()
                } else {
                    msg
                }))
            } else {
                r.pending.tag = msg;
                r.verdict = Some(Ok(()))
            }
            Ok(0)
        }
        "place" => {
            require(phase == Phase::Resolve && seat()?.active())?;
            p.seats[i].place = 1 + p.seats.iter().filter(|s| s.place > 0).count();
            Ok(0)
        }
        "disqualify" => {
            require(phase == Phase::Resolve && seat()?.active())?;
            p.seats[i].disqualified = true;
            Ok(0)
        }
        "finish" | "series" => {
            let series = key == "series";
            let n = p.seats.len();
            require(phase == if series { Phase::End } else { Phase::Resolve })?;
            if series && a == -1 {
                r.series = Some(vec![]);
                return Ok(0);
            }
            require(h.ranks.len() == i && i < n && b > 0 && b as usize <= n)?;
            h.ranks.push(b as usize);
            if h.ranks.len() == n {
                let places = std::mem::take(&mut h.ranks);
                for (idx, &rank) in places.iter().enumerate() {
                    require(rank == places.iter().filter(|&&v| v < rank).count() + 1)?;
                    if !series {
                        require(p.seats[idx].place == 0 || p.seats[idx].place == rank)?;
                        p.seats[idx].place = rank;
                    }
                }
                if series {
                    r.series = Some(places)
                } else {
                    p.ranks = places
                }
            }
            Ok(0)
        }
        "random" => {
            require(write && a > 0)?;
            charge(200)?;
            Ok(p.rng().gen_range(0..a))
        }
        "shuffle" => {
            require(write)?;
            charge(200 + 10 * p.deck.len() as u64)?;
            let mut rng = p.rng();
            p.deck.shuffle(&mut rng);
            Ok(0)
        }
        "integer" | "+" | "-" | "*" | "/" | "%" | "pow" | "prime" | "semiprime" | "gcd" | "cmp" => {
            let number = |ptr| {
                let v = s(ptr)?;
                require(v.len() <= 512)?;
                charge(3 * v.len() as u64)?;
                v.parse::<BigInt>().map_err(|_| bad())
            };
            let mut x = number(a)?;
            let out = match key.as_str() {
                "prime" | "semiprime" => {
                    let semi = key == "semiprime";
                    r.primes += if semi { 127 } else { 1 };
                    require(r.primes <= 128 && x.bits() <= 1024)?;
                    // Above u64 the test switches to multi-precision modpow.
                    // Leave room for one prime + semiprime pair in a callback.
                    let cost = x.bits().pow(2) + if x.bits() > 64 { 64_000 } else { 100 };
                    charge(cost + if semi { 500_000 } else { 0 })?;
                    if semi {
                        return Ok(qk_math::check_semiprime(&x.to_biguint().ok_or_else(bad)?)
                            .ok_or_else(bad)? as i32);
                    }
                    return Ok(x.to_biguint().is_some_and(|v| qk_math::is_prime(&v)) as i32);
                }
                "integer" => x,
                "pow" => {
                    require((0..=2048).contains(&b) && x.bits() * b as u64 <= 2048)?;
                    // Repeated squaring grows to at most this many words.
                    let width = (x.bits() * b as u64).div_ceil(64);
                    let steps = u64::from(i32::BITS - b.leading_zeros());
                    charge(40 * steps + 4 * width.pow(2))?;
                    x.pow(b as u32)
                }
                _ => {
                    let mut y = number(b)?;
                    charge(match key.as_str() {
                        "*" => 4 * words(&x) * words(&y),
                        "/" | "%" => division_cost(&x, &y),
                        _ => words(&x).max(words(&y)),
                    })?;
                    match key.as_str() {
                        "cmp" => return Ok(x.cmp(&y) as i32),
                        "+" => x + y,
                        "-" => x - y,
                        "*" => x * y,
                        "gcd" => {
                            while !y.is_zero() {
                                charge(division_cost(&x, &y))?;
                                let z = x % &y;
                                x = y;
                                y = z
                            }
                            x.magnitude().clone().into()
                        }
                        _ => {
                            require(!y.is_zero())?;
                            if key == "/" {
                                x / y
                            } else {
                                x % y
                            }
                        }
                    }
                }
            };
            require(out.bits() <= 1697)?;
            charge(2 * out.bits())?;
            text(&out.to_string())
        }
        _ => Err(bad()),
    }
}
fn state<'a>(p: &'a mut Position, zone: &str, n: i32, key: String) -> Vm<(&'a mut State, String)> {
    let (scope, k) = if let Some((scope, id)) = zone.split_once('/') {
        (scope, format!("{id}\0{key}"))
    } else {
        (zone, key)
    };
    let map = match scope {
        "turn" => &mut p.turn_state,
        "game" => &mut p.game_state,
        "field" => &mut p.field_state,
        "player" => &mut p.seats.get_mut(n as usize).ok_or_else(bad)?.state,
        "play" => {
            &mut p
                .field
                .get_mut((-4i32).checked_sub(n).ok_or_else(bad)? as usize)
                .ok_or_else(bad)?
                .state
        }
        _ => return Err(bad()),
    };
    Ok((map, k))
}
fn remove(p: &mut Position, id: usize) -> Vm<i32> {
    fn take(cards: &mut Cards, id: usize) -> bool {
        if let Some(i) = cards.iter().position(|&c| c == id) {
            cards.remove(i);
            true
        } else {
            false
        }
    }
    if take(&mut p.deck, id) {
        return Ok(-1);
    }
    if take(&mut p.discard, id) {
        return Ok(-2);
    }
    for (i, seat) in p.seats.iter_mut().enumerate() {
        if take(&mut seat.hand, id) {
            return Ok(i as i32);
        }
    }
    for (i, row) in p.field.iter_mut().enumerate() {
        if take(&mut row.cards, id) {
            p.declarations.remove(&id);
            if row.cards.is_empty() {
                p.field.remove(i);
            }
            if p.field.is_empty() {
                p.field_state.clear()
            }
            return Ok(-3);
        }
    }
    Err(bad())
}

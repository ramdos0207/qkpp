//! A bounded, per-invocation list of public host function results for the
//! rule editor. It has no fields in a native, non-test engine build. No log
//! is persisted in a Game, handed to a guest or shared between invocations.

use super::{Context, Module, BAD};
#[cfg(any(test, target_arch = "wasm32"))]
use serde_json::{json, Value};

#[derive(Default)]
pub(super) struct Reads {
    #[cfg(any(test, target_arch = "wasm32"))]
    active: Option<Box<Capture>>,
}

#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Default)]
struct Capture {
    rule: String,
    hook: &'static str,
    items: Vec<Read>,
    truncated: bool,
}

#[cfg(any(test, target_arch = "wasm32"))]
#[derive(PartialEq)]
struct Read {
    name: &'static str,
    arg: i32,
    second: Option<i32>,
    result: i32,
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Read {
    fn describe(&self) -> String {
        match self.second {
            Some(n) => format!("{}({}, {}) → {}", self.name, self.arg, n, self.result),
            None => format!("{}({}) → {}", self.name, self.arg, self.result),
        }
    }
}

impl Reads {
    pub(super) fn new(_active: bool, _module: &Module, _hook: &'static str) -> Self {
        Self {
            #[cfg(any(test, target_arch = "wasm32"))]
            active: _active.then(|| {
                Box::new(Capture {
                    rule: _module.name.clone(),
                    hook: _hook,
                    ..Capture::default()
                })
            }),
        }
    }

    #[inline]
    pub(super) fn value(
        &mut self,
        _name: &'static str,
        _arg: i32,
        _second: Option<i32>,
        result: i32,
    ) -> i32 {
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(capture) = &mut self.active {
            let item = Read {
                name: _name,
                arg: _arg,
                second: _second,
                result,
            };
            if !capture.truncated && !capture.items.contains(&item) {
                if capture.items.len() == 16 {
                    capture.truncated = true;
                } else {
                    capture.items.push(item);
                }
            }
        }
        result
    }

    /// Give a useful cause to the person writing the rule, without ever
    /// including a Wasmi error string or a caller-controlled stack trace.
    pub(super) fn trap(&self, _err: &wasmi::Error, _context: &Context) -> String {
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(c) = &self.active {
            use wasmi::core::TrapCode::*;
            let reason = match _err.as_trap_code() {
                _ if _context.prime_calls > super::PRIME_CALLS => {
                    "prime() は1回の判定で64回まで使えます。"
                }
                _ if _context.offset_calls > super::OFFSET_CALLS => {
                    "primeOffset() は1回の判定で2回まで使えます。"
                }
                Some(IntegerDivisionByZero) => {
                    "0で割ろうとしました。割り算と余りを求める式の右辺を確認してください。"
                }
                Some(IntegerOverflow | BadConversionToInteger) => {
                    "計算結果が整数の範囲を超えました。割り算や型変換を確認してください。"
                }
                Some(OutOfFuel) => {
                    "処理量が上限に達しました。繰り返しの回数や終了条件を確認してください。"
                }
                Some(StackOverflow) => {
                    "関数の呼び出しが深すぎます。再帰の終了条件を確認してください。"
                }
                Some(MemoryOutOfBounds | TableOutOfBounds | GrowthOperationLimited) => {
                    "メモリまたはテーブルの範囲を超えました。参照位置やサイズを確認してください。"
                }
                Some(UnreachableCodeReached) => {
                    "到達しないはずの処理を実行しました。分岐の条件を確認してください。"
                }
                _ => BAD,
            };
            let hook = if c.hook == "conceal(spectator)" {
                "観戦者向けの conceal"
            } else {
                c.hook
            };
            return c.failure(format!(
                "「{}」の {hook}() で停止しました。{reason}",
                c.rule
            ));
        }
        BAD.into()
    }

    pub(super) fn invalid_rule(&self, _value: i32) -> String {
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(c) = &self.active {
            return c.failure(format!(
                "「{}」の rule() が {_value} を返しました。判定には0・1・2・128のいずれかを使い、効果は256以上の定数で指定してください。",
                c.rule
            ));
        }
        BAD.into()
    }

    pub(super) fn invalid(&self, _value: i32, message: &str) -> String {
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(c) = &self.active {
            return c.failure(format!("{message} 実際の戻り値は{_value}です。"));
        }
        message.to_string()
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Capture {
    fn failure(&self, message: String) -> String {
        if self.items.is_empty() {
            return message;
        }
        let first = self.items.len().saturating_sub(3);
        let examples = self.items[first..]
            .iter()
            .map(Read::describe)
            .collect::<Vec<_>>()
            .join("、");
        format!("{message} 読み取り値の例は{examples}です。")
    }
}

// Called only when the already checked bytecode failed to instantiate.
pub(super) fn link_failure(_compiled: &wasmi::Module) -> String {
    #[cfg(any(test, target_arch = "wasm32"))]
    {
        for hook in [
            "rule",
            "setup",
            "policy",
            "forbid",
            "conceal",
            "penalty",
            "drawFor",
            "lead",
            "suggest",
            "suggestIndices",
        ] {
            match _compiled.get_export(hook) {
                Some(wasmi::ExternType::Func(ty))
                    if ty.params().is_empty() && ty.results() == [wasmi::core::ValType::I32] => {}
                None if hook != "rule" => {}
                _ => {
                    return format!(
                        "引数なしで整数を返す export function {hook}(): i32 を定義してください。"
                    )
                }
            }
        }
        if _compiled.imports().any(|i| {
            i.module() != "qk"
                || !matches!(i.name(), "get" | "param" | "card" | "prime" | "primeOffset")
        }) {
            return "外部関数には get、param、card、prime、primeOffset を使えます。ほかの関数を必要とする処理が含まれています。".into();
        }
    }
    BAD.into()
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Reads {
    pub(super) fn write(&self, row: &mut Value) {
        let Some(capture) = &self.active else { return };
        if !capture.items.is_empty() {
            row["reads"] = json!(capture.items.iter().map(Read::describe).collect::<Vec<_>>());
        }
        if capture.truncated {
            row["readsTruncated"] = json!(true);
        }
    }

    pub(super) fn hook(&self, hooks: &mut Vec<Value>, hook: &str, module: usize) {
        if self.active.as_ref().is_some_and(|v| !v.items.is_empty()) {
            let mut row = json!({"hook": hook, "module":module});
            self.write(&mut row);
            hooks.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rules::inspect_turn, Action, Game, Settings, SystemRule};
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use sha2::{Digest, Sha256};

    fn module(source: &str) -> Module {
        let bytes = wat::parse_str(format!("(module {source})")).unwrap();
        Module {
            replaces: None,
            name: "デバッグ".into(),
            wasm: STANDARD.encode(&bytes),
            hash: format!("{:x}", Sha256::digest(bytes)),
            params: vec![],
        }
    }

    fn inspect(m: Module, trace: bool) -> Result<Value, String> {
        let game = Game::position(
            Settings::default(),
            vec![vec!["4s".into(), "6h".into()], vec!["3d".into()]],
            vec![],
            None,
            0,
            false,
        )?;
        let action = Action::Play {
            cards: game.hands[0].clone(),
            jokers: vec![],
            factors: vec![],
        };
        inspect_turn(m, game, &action, trace)
    }

    #[test]
    fn only_the_debugger_adds_a_cause_and_reads_after_a_trap() {
        let divide = module(
            r#"
          (import "qk" "get" (func $get (param i32 i32) (result i32)))
          (func (export "rule") (result i32)
            i32.const 1 i32.const 3 i32.const 0 call $get i32.div_s)
        "#,
        );
        let message = inspect(divide.clone(), true).unwrap_err();
        assert!(
            message.contains("rule()")
                && message.contains("0で割")
                && message.contains("get(3, 0) → 0"),
            "{message}"
        );
        assert_eq!(inspect(divide, false).unwrap_err(), BAD);
        let limit = module(
            r#"
          (import "qk" "primeOffset" (func $offset (param i32) (result i32)))
          (func (export "rule") (result i32)
            i32.const 1 call $offset drop i32.const 2 call $offset drop i32.const 3 call $offset)
        "#,
        );
        assert!(inspect(limit, true).unwrap_err().contains("2回まで"));
        let spin = module(r#"(func (export "rule") (result i32) (loop br 0) i32.const 0)"#);
        assert!(inspect(spin, true).unwrap_err().contains("処理量が上限"));
    }

    #[test]
    fn a_bad_signature_or_return_value_identifies_the_hook() {
        let wrong = module(r#"(func (export "rule") (result i64) i64.const 0)"#);
        assert!(inspect(wrong, true)
            .unwrap_err()
            .contains("export function rule(): i32"));
        let incorrect = module(
            r#"
          (func (export "rule") (result i32) i32.const 0)
          (func (export "forbid") (result i32) i32.const 13)
        "#,
        );
        let message = inspect(incorrect, true).unwrap_err();
        assert!(
            message.contains("forbid()") && message.contains("13"),
            "{message}"
        );
    }

    #[test]
    fn a_replaced_penalty_is_shown_in_both_policy_and_play() {
        let mut m = module(
            r#"
          (import "qk" "get" (func $get (param i32 i32) (result i32)))
          (import "qk" "prime" (func $prime (param i32) (result i32)))
          (func (export "rule") (result i32) i32.const 0)
          (func (export "policy") (result i32) i32.const 28 i32.const 0 call $get call $prime)
        "#,
        );
        m.replaces = Some(SystemRule::Penalty);
        let sample = inspect(m, true).unwrap();
        assert_eq!(sample["policy"], 1);
        assert_eq!(sample["hookReads"][0]["hook"], "policy");
        let reads = json!(["get(28, 0) → 2", "prime(2) → 1"]);
        assert_eq!(sample["hookReads"][0]["reads"], reads);
        let row = sample["trace"].as_array().unwrap().last().unwrap();
        assert_eq!(row["penalty"], 1);
        assert_eq!(row["reads"], reads);
    }
}

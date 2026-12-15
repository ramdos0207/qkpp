//! A bounded, per-invocation list of public host function results for the
//! rule editor. It has no fields in a native, non-test engine build. No log
//! is persisted in a Game, handed to a guest or shared between invocations.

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
    pub(super) fn new(_active: bool) -> Self {
        Self {
            #[cfg(any(test, target_arch = "wasm32"))]
            active: _active.then(Box::default),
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

    pub(super) fn failure(&self, message: &str) -> String {
        #[cfg(any(test, target_arch = "wasm32"))]
        if let Some(capture) = &self.active {
            if !capture.items.is_empty() {
                let first = capture.items.len().saturating_sub(3);
                let examples = capture.items[first..]
                    .iter()
                    .map(Read::describe)
                    .collect::<Vec<_>>()
                    .join("、");
                return format!("{message} 読み取り値の例は{examples}です。");
            }
        }
        message.into()
    }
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

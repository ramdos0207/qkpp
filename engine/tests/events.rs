use base64::{engine::general_purpose::STANDARD, Engine as _};
use qk_engine::events::{Bundle, Input, Table};
use serde_json::json;

// Minimal Wasm fixture using the same length-prefixed UTF-16 ABI as sdk.as.
// No Node installation or generated rule files are needed for cargo test.
fn table() -> Table {
    let wasm = wat::parse_str(
        r#"(module
        (import "events" "call" (func $call (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "\08\00\00\00c\00a\00r\00d\00")
        (data (i32.const 16) "\08\00\00\00m\00o\00v\00e\00")
        (data (i32.const 32) "\0c\00\00\00a\00c\00c\00e\00p\00t\00")
        (data (i32.const 48) "\0c\00\00\00f\00i\00n\00i\00s\00h\00")
        (func $move (param $from i32) (param $to i32)
            i32.const 20
            i32.const 4 local.get $from i32.const 0 i32.const 0 call $call
            local.get $to i32.const 0 call $call drop)
        (func (export "onStart_0") (param i32) (result i32)
            i32.const -1 i32.const -3 call $move
            i32.const -1 i32.const 0 call $move
            i32.const -1 i32.const 1 call $move
            i32.const 0)
        (func (export "onPlay_0") (param i32) (result i32)
            local.get 0 i32.const -3 call $move
            i32.const 36 i32.const 68 i32.const 0 i32.const 0 call $call)
        (func (export "onResolve_0") (param i32) (result i32)
            local.get 0 if
                i32.const 52 i32.const 0 i32.const 1 i32.const 0 call $call drop
                i32.const 52 i32.const 1 i32.const 2 i32.const 0 call $call drop
            end
            i32.const 0))"#,
    )
    .unwrap();
    let bundle = Bundle {
        preset: json!({
            "name":"test", "rules":[{"id":"game","rule":"test","version":"1"}],
            "events":{"onStart":["game"],"onPlay":["game"],"onResolve":["game"]},
            "actions":[{"id":"play","type":"button"}]
        }),
        wasm: STANDARD.encode(wasm),
    };
    Table::new(bundle, vec!["A".into(), "B".into()], 57, Some(0)).unwrap()
}

#[test]
fn seeded_moves_and_saved_snapshots_agree_after_restart() {
    let mut a = table();
    let mut b = table();
    let mut views = vec![];
    for seat in 0..2 {
        let view = a.view(Some(seat), Input::default()).unwrap();
        assert_eq!(view, b.view(Some(seat), Input::default()).unwrap());
        assert_eq!(view["field"].as_array().unwrap().len(), seat + 1);
        assert!(view["field"][0]["seat"].is_null());
        assert!(a.replay(None, 0).is_err());
        views.push(view.clone());
        let card = &view["hands"][seat][0]["id"];
        let input: Input =
            serde_json::from_value(json!({"id":"play","cards":{"cards":[card]}})).unwrap();
        for game in [&mut a, &mut b] {
            assert!(game.act(1 - seat, seat, input.clone(), 0).is_err());
            game.act(seat, seat, input.clone(), 42).unwrap();
        }
        b = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        b.restore().unwrap();
    }
    assert_eq!(b.ranks(), &[1, 2]);
    for (i, mut view) in views.into_iter().enumerate() {
        view["actions"] = json!([]);
        assert_eq!(b.replay(Some(i), i).unwrap(), view);
        assert_eq!(b.replay(None, i).unwrap()["hands"][i][0]["card"], "?");
    }
    assert!(b.replay(None, 3).is_err());
}

use base64::{engine::general_purpose::STANDARD, Engine};
use qk_engine::{
    events::{bot::Policy, Table},
    Game, Settings,
};

fn edited(other: &str, stock: &str) -> Table {
    let g = Game::position(
        Settings::default(),
        vec![
            vec!["4s".into(), "7h".into()],
            vec![other.into(), "Ac".into()],
        ],
        vec![stock.into()],
        None,
        0,
        false,
    )
    .unwrap();
    Table::practice(&g, vec!["A".into(), "B".into()]).unwrap()
}

#[test]
fn each_policy_is_independent_of_the_real_hidden_cards() {
    let mut a = edited("Qs", "X");
    let mut b = edited("7c", "4c");
    let visible = a.view(Some(0), Default::default()).unwrap();
    assert_eq!(visible, b.view(Some(0), Default::default()).unwrap());
    for policy in [Policy::Prime, Policy::General, Policy::Family] {
        let decide = |t: &mut Table| {
            let action = t
                .bot_turn(0, 3, 57, &policy, Some(&Settings::default()))
                .unwrap();
            serde_json::to_value(action).unwrap()
        };
        assert_eq!(decide(&mut a), decide(&mut b));
        assert_eq!(a.view(Some(0), Default::default()).unwrap(), visible);
    }
}

fn custom(wat: &str) -> Policy {
    Policy::Custom(STANDARD.encode(wat::parse_str(wat).unwrap()))
}

#[test]
fn user_code_only_gets_the_bot_abi_and_limited_resources() {
    for module in [
        r#"(module (func (export "choose")))"#,
        r#"(module (memory 17) (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
        r#"(module (import "env" "card" (func)) (func (export "choose") (param i32 i32) (result i32) i32.const 0))"#,
    ] {
        assert!(custom(module).validate(None).is_err());
    }
    let mut t = edited("Qs", "X");
    for body in [
        "i32.const 999",
        "(loop br 0) unreachable",
        "i32.const 17 memory.grow",
    ] {
        let policy = custom(&format!(
            r#"(module (memory 1)
            (func (export "choose") (param i32 i32) (result i32) {body}))"#
        ));
        policy.validate(None).unwrap();
        assert!(t.bot_turn(0, 1, 57, &policy, None).is_err());
        assert_eq!(t.revision(), 0);
    }
    assert!(t.bot_input(0, 2, 42).is_ok());
}

#[test]
fn automatic_policy_depends_on_trusted_settings() {
    assert!(matches!(Policy::Auto.resolve(None), Policy::General));
    for name in ["semiprime", "classic"] {
        let settings = Settings::preset(name);
        assert!(matches!(
            Policy::Auto.resolve(Some(&settings)),
            Policy::Family
        ));
        assert!(Policy::Prime.validate(Some(&settings)).is_err());
    }
    for name in ["standard", "beginner", "extended"] {
        assert!(matches!(
            Policy::Auto.resolve(Some(&Settings::preset(name))),
            Policy::Prime
        ));
    }
}

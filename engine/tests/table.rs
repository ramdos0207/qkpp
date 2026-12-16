//! Standard tables are driven only by the event engine. Their score sheet is
//! rebuilt from committed frames, and the provisional bot works for any preset.
use qk_engine::{
    events::{Bundle, Table},
    Field, Game, Settings,
};

fn names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("席{i}")).collect()
}

fn standard(preset: &str, seed: u64) -> (Settings, Table) {
    let settings = Settings::preset(preset);
    let bundle = Bundle::configured(&settings).unwrap();
    (
        settings,
        Table::new(bundle, names(2), seed, Some(0)).unwrap(),
    )
}

/// Let bots play `limit` operations; a seat without a choice times out.
fn bots(t: &mut Table, limit: usize) {
    for n in 0..limit {
        if t.finished() {
            return;
        }
        let seat = t.turn();
        match t.sandbox().bot_input(seat, 3, n as u64) {
            Ok(input) => t.act(seat, t.revision(), input, 0).unwrap(),
            Err(_) => t.timeup(0).unwrap(),
        }
    }
}

fn own_cards(t: &Table, seat: usize, index: usize) -> Vec<String> {
    let view = if index == t.revision() {
        t.view(Some(seat), Default::default()).unwrap()
    } else {
        t.replay(Some(seat), index).unwrap()
    };
    let mut cards: Vec<String> = view["hands"][seat]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["card"].as_str().unwrap().to_owned())
        .collect();
    cards.sort();
    cards
}

#[test]
fn the_score_sheet_matches_every_committed_frame() {
    for preset in ["standard", "classic"] {
        let (settings, mut t) = standard(preset, 7);
        bots(&mut t, 24);
        if !t.finished() {
            t.leave(1).unwrap();
        }
        assert!(t.finished());
        let g = t.record(settings).unwrap();
        assert!(g.finished());
        assert_eq!(g.log.len(), t.revision());
        let mut rank = g.rank.clone();
        rank.sort();
        assert_eq!(rank, [0, 1]);
        // Replaying the score sheet from its opening reproduces each frame.
        for index in (0..t.revision()).step_by(5) {
            let at = g.branch(index).unwrap();
            for (seat, hand) in at.hands.iter().enumerate() {
                let mut hand = hand.clone();
                hand.sort();
                assert_eq!(hand, own_cards(&t, seat, index), "{preset} {index}");
            }
        }
    }
}

#[test]
fn a_branch_continues_the_same_deal_from_an_earlier_frame() {
    let (settings, mut t) = standard("standard", 11);
    bots(&mut t, 12);
    if !t.finished() {
        t.leave(0).unwrap();
    }
    let index = 4;
    let mut b = t.branch(index).unwrap();
    assert_eq!(b.revision(), index);
    assert!(!b.finished());
    assert_eq!(b.record(settings.clone()).unwrap().log.len(), index);
    for seat in 0..2 {
        assert_eq!(own_cards(&b, seat, index), own_cards(&t, seat, index));
    }
    assert!(t.branch(t.revision()).is_err());
    bots(&mut b, 4);
    assert_eq!(b.record(settings).unwrap().log.len(), b.revision());
}

#[test]
fn a_practice_position_keeps_its_field_and_declared_jokers() {
    let settings = Settings::preset("standard");
    let field = Field {
        seat: 1,
        cards: vec!["X".into(), "3s".into()],
        jokers: vec![1],
        value: String::new(),
        stair: false,
    };
    let g = Game::position(
        settings.clone(),
        vec![vec!["Kh".into(), "7d".into()], vec!["2c".into()]],
        vec![],
        Some(field),
        0,
        false,
    )
    .unwrap();
    let t = Table::practice(&g, names(2)).unwrap();
    let rebuilt = t.record(settings).unwrap();
    assert_eq!(rebuilt.field.as_ref().unwrap().value, "13");
    assert_eq!(rebuilt.field.as_ref().unwrap().jokers, [1]);
    assert_eq!(rebuilt.hands, g.hands);
}

#[test]
fn the_provisional_bot_finishes_standard_and_custom_presets() {
    let (_, mut classic) = standard("classic", 3);
    bots(&mut classic, 400);
    assert!(classic.finished());
    let doubt = Bundle::builtin("doubt").unwrap();
    let mut t = Table::new(doubt, names(2), 5, Some(0)).unwrap();
    bots(&mut t, 2000);
    assert!(t.finished());
    // A bot only acts on its own turn.
    let (_, fresh) = standard("standard", 3);
    assert!(fresh.sandbox().bot_input(1, 3, 0).is_err());
}

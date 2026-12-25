//! Learn a seat-symmetric win model from independent games of the same rules.
//! Only public counts, turn, field owner and standings cross into prediction.
//! In particular a rule's private State need never be reconstructed or copied.
use super::*;
use crate::WinEstimates;
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const MAX_DEALS: usize = 32;
const MAX_STEPS: usize = 2048;
type Features = [f64; 8];

// Start from the previous hand-count heuristic. Regularization keeps short
// runs from turning a single bot win into a near-certain prediction.
fn prior() -> Features {
    let mut weights = Features::default();
    weights[0] = -1.;
    weights[5] = 1.4f64.ln();
    weights
}

#[derive(Clone, Copy)]
pub(crate) struct Model {
    weights: Features,
    deals: usize,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            weights: prior(),
            deals: 0,
        }
    }
}

struct Observation {
    seats: Vec<Option<Features>>,
}

impl Observation {
    fn new(
        hands: impl Iterator<Item = Option<usize>>,
        turn: usize,
        field: Option<(Option<usize>, usize)>,
        opening: bool,
    ) -> Self {
        let seats = hands
            .enumerate()
            .map(|(i, hand)| {
                let count = hand?;
                let mine = i == turn;
                let width = field
                    .filter(|(owner, _)| *owner == Some(i))
                    .map_or(0, |(_, n)| n);
                Some([
                    (count as f64 + 2.).ln(),
                    (count as f64 / 10.).min(3.),
                    f64::from(count <= 2),
                    f64::from(count == 0),
                    f64::from(mine),
                    f64::from(mine && field.is_none()),
                    f64::from(mine && opening),
                    (width as f64).ln_1p(),
                ])
            })
            .collect();
        Self { seats }
    }

    fn table(p: &Position, index: usize) -> Self {
        Self::new(
            p.seats.iter().map(|s| s.active().then_some(s.hand.len())),
            p.turn,
            p.field.last().map(|row| (row.owner, row.cards.len())),
            index == 0,
        )
    }

    fn probabilities(&self, weights: &Features) -> Vec<f64> {
        let mut scores: Vec<_> = self
            .seats
            .iter()
            .map(|x| {
                x.as_ref().map_or(0., |x| {
                    x.iter().zip(weights).map(|(v, w)| v * w).sum::<f64>().exp()
                })
            })
            .collect();
        let sum = scores.iter().sum::<f64>();
        if sum > 0. {
            for p in &mut scores {
                *p /= sum;
            }
        }
        scores
    }
}

// A first place recorded before play ends is already binding. Split a tied
// first place equally so the shares always sum to one.
fn result(first: impl Iterator<Item = bool>) -> Option<Vec<f64>> {
    let mut shares: Vec<_> = first.map(f64::from).collect();
    let count = shares.iter().sum::<f64>();
    if count == 0. {
        return None;
    }
    for share in &mut shares {
        *share /= count;
    }
    Some(shares)
}

fn percentages(row: Vec<f64>) -> Vec<f32> {
    row.into_iter().map(|p| (100. * p) as f32).collect()
}

impl Model {
    pub(crate) fn for_game(g: &Game) -> Self {
        Table::standard(&g.settings, g.hands.len())
            .map(|t| t.estimator(&Policy::Auto, 3))
            .unwrap_or_default()
    }

    pub(crate) fn rates(&self, g: &Game) -> Vec<f32> {
        let obs = Observation::new(
            g.hands
                .iter()
                .enumerate()
                .map(|(i, h)| g.active(i).then_some(h.len())),
            g.turn,
            g.field.as_ref().map(|f| (Some(f.seat), f.cards.len())),
            g.log.is_empty(),
        );
        percentages(obs.probabilities(&self.weights))
    }

    pub(crate) fn description(&self) -> String {
        if self.deals == 0 {
            return "bot対局で1位を確定できなかったため、手札枚数と手番から概算しています。".into();
        }
        format!(
            "同じルール・人数のbot対局{}局をもとに、手札枚数や手番、場の状況から推定した目安です。",
            self.deals
        )
    }
}

impl Table {
    /// Includes the current position and all retained replay frames. The
    /// caller controls access to the replay, just as for Table::replay.
    pub fn win_estimates(&self, policy: &Policy, level: u8) -> Result<WinEstimates> {
        if !(1..=5).contains(&level) {
            return Err("botの強さは1〜5で指定してください。".into());
        }
        let model = self.estimator(policy, level);
        let from = self.revision() - self.replay.len();
        let mut history = Vec::with_capacity(self.replay.len() + 1);
        let mut add = |p: &Position| {
            let row = result(p.seats.iter().map(|s| s.place == 1)).unwrap_or_else(|| {
                Observation::table(p, from + history.len()).probabilities(&model.weights)
            });
            history.push(percentages(row));
        };
        for frame in &self.replay {
            let p = serde_json::from_str(frame).map_err(|_| "局面を復元できません。")?;
            add(&p);
        }
        add(&self.pos);
        Ok(WinEstimates {
            from,
            history,
            estimate: model.description(),
        })
    }

    fn estimator(&self, policy: &Policy, level: u8) -> Model {
        // Share a fit across seeks, variations, and simultaneous spectators.
        // Retain neither uploaded modules nor deals in the bounded cache.
        type Entry = (u64, Arc<OnceLock<Model>>);
        static CACHE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());
        static HASH: OnceLock<RandomState> = OnceLock::new();
        let wasm = self.bot_wasm(policy);
        let key = HASH.get_or_init(RandomState::new).hash_one((
            &self.bundle.preset,
            &self.bundle.wasm,
            wasm,
            self.names.len(),
            level,
        ));
        let slot = {
            let mut cache = CACHE.lock().unwrap();
            let entry = cache
                .iter()
                .position(|(k, _)| *k == key)
                .and_then(|i| cache.remove(i))
                .unwrap_or_else(|| (key, Arc::default()));
            let slot = entry.1.clone();
            cache.push_front(entry);
            cache.truncate(64);
            slot
        };
        *slot.get_or_init(|| self.train(wasm, level).unwrap_or_default())
    }

    fn train(&self, wasm: Option<&str>, level: u8) -> Result<Model> {
        let program = vm::Program::new(wasm, true)?;
        let mut table = Self {
            format: self.format,
            bundle: self.bundle.clone(),
            strategy: self.strategy.clone(),
            names: (1..=self.names.len()).map(|i| format!("席{i}")).collect(),
            pos: Position::default(),
            games: vec![],
            replay: Default::default(),
            series: None,
            module: self.module.clone(),
        };
        table.restore()?;
        let mut rng = StdRng::seed_from_u64(1729);
        let mut examples = vec![];
        // The step budget applies to all deals, including errors and loops.
        // Check the clock between bounded Wasm calls as a backstop.
        let mut steps = 0;
        let deadline =
            Instant::now() + Duration::from_secs(if cfg!(debug_assertions) { 8 } else { 3 });
        'deals: for i in 0..MAX_DEALS {
            if steps >= MAX_STEPS || Instant::now() >= deadline {
                break;
            }
            table.games.clear();
            table.series = None;
            if table.start(rng.gen(), Some(i % table.names.len())).is_err() {
                continue;
            }
            let mut positions = vec![];
            loop {
                if steps >= MAX_STEPS || Instant::now() >= deadline {
                    break 'deals;
                }
                steps += 1;
                positions.push(Observation::table(&table.pos, table.revision()));
                let seat = table.turn();
                let Ok((input, _)) =
                    table.trial_input(seat, level, rng.gen(), program.clone(), true)
                else {
                    break;
                };
                if table
                    .apply(seat, table.revision(), input, 0, Recording::SelfPlay)
                    .is_err()
                {
                    break;
                }
                if let Some(winners) = result(table.pos.seats.iter().map(|s| s.place == 1)) {
                    examples.push((positions, winners));
                    break;
                }
            }
        }
        Ok(Model {
            weights: fit(&examples),
            deals: examples.len(),
        })
    }
}

// Regularized multinomial logistic regression. Each deal has one outcome,
// so each contributes the mean gradient of its positions, regardless of length.
fn fit(examples: &[(Vec<Observation>, Vec<f64>)]) -> Features {
    let prior = prior();
    if examples.is_empty() {
        return prior;
    }
    let mut weights = prior;
    for _ in 0..32 {
        let mut gradient = Features::default();
        for (positions, outcome) in examples {
            for obs in positions {
                let prediction = obs.probabilities(&weights);
                for ((seat, p), y) in obs.seats.iter().zip(prediction).zip(outcome) {
                    if let Some(features) = seat {
                        for (g, x) in gradient.iter_mut().zip(features) {
                            *g += (y - p) * x / positions.len() as f64;
                        }
                    }
                }
            }
        }
        for i in 0..weights.len() {
            weights[i] +=
                0.25 * (gradient[i] - 2. * (weights[i] - prior[i])) / examples.len() as f64;
        }
    }
    weights
}

// Evaluate against independent deals, never a replay supplied by a player.
// Standard heads-up has its own, larger calibration job in estimate.rs.
#[test]
#[ignore = "offline evaluation of 576 bot games"]
fn evaluate_self_play() {
    let cases = [
        ("minimal", 2),
        ("doubt", 2),
        ("doubt", 3),
        ("beginner", 3),
        ("classic", 2),
        ("classic", 4),
        ("semiprime", 2),
        ("standard", 4),
        ("composite", 3),
    ];
    std::thread::scope(|scope| {
        for (id, n) in cases {
            scope.spawn(move || {
                let mut rng = StdRng::seed_from_u64(107291);
                let mut losses = [0.; 2];
                let (mut completed, mut count) = (0, 0);
                let names: Vec<_> = (1..=n).map(|i| format!("席{i}")).collect();
                for i in 0..64 {
                    let mut t = Table::new(
                        Bundle::builtin(id).unwrap(),
                        names.clone(),
                        rng.gen(),
                        Some(i % n),
                    )
                    .unwrap();
                    let model = t.estimator(&Policy::Auto, 3);
                    assert!(model.deals > 0);
                    let mut positions = vec![];
                    for _ in 0..600 {
                        positions.push(Observation::table(&t.pos, t.revision()));
                        let seat = t.turn();
                        let Ok((input, _)) =
                            t.bot_turn_in_room(seat, 3, rng.gen(), &Policy::Auto, true)
                        else {
                            break;
                        };
                        if t.act(seat, t.revision(), input, 0).is_err() {
                            break;
                        }
                        let Some(outcome) = result(t.pos.seats.iter().map(|s| s.place == 1)) else {
                            continue;
                        };
                        completed += 1;
                        count += positions.len() * n;
                        for obs in positions {
                            for (loss, weights) in losses.iter_mut().zip([prior(), model.weights]) {
                                for (p, y) in obs.probabilities(&weights).iter().zip(&outcome) {
                                    *loss += (p - y).powi(2);
                                }
                            }
                        }
                        break;
                    }
                }
                assert!(completed > 0);
                let [old, new] = losses.map(|x| x / count as f64);
                eprintln!("{id}/{n}: games={completed} baseline={old:.6} fitted={new:.6}");
            });
        }
    });
}

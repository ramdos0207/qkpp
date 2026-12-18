//! Public-position win estimates for review. Keep the calibrated two-seat
//! model and use the event engine's self-play model for all other settings.
use crate::{events::bot, Game, WinEstimates};

pub(crate) enum Estimator {
    Standard,
    Bot(bot::Model),
}

impl Estimator {
    pub(crate) fn for_game(g: &Game) -> Self {
        if g.hands.len() == 2 && g.settings.preset == "standard" && g.settings.official() {
            Self::Standard
        } else {
            Self::Bot(bot::Model::for_game(g))
        }
    }

    pub(crate) fn rates(&self, g: &Game) -> Vec<f32> {
        if let Some(&winner) = g.rank.first() {
            return (0..g.hands.len())
                .map(|i| if i == winner { 100. } else { 0. })
                .collect();
        }
        match self {
            Self::Standard => rates(g),
            Self::Bot(model) => model.rates(g),
        }
    }

    pub(crate) fn description(&self) -> String {
        match self {
            Self::Standard => {
                "標準ルールのbot対局から、手札枚数や場の数など公開情報をもとに推定した目安です。"
                    .into()
            }
            Self::Bot(model) => model.description(),
        }
    }
}

impl Game {
    pub fn win_estimates(&self) -> WinEstimates {
        let model = Estimator::for_game(self);
        let mut history = Vec::with_capacity(self.log.len() + 1);
        self.replay(self.log.len(), |g| history.push(model.rates(g)));
        WinEstimates {
            from: 0,
            history,
            estimate: model.description(),
        }
    }

    pub fn win_history(&self) -> Vec<Vec<f32>> {
        self.win_estimates().history
    }
}

const N: usize = 76;
type Row = [f64; N];

fn features(g: &Game) -> Row {
    let mut x = [0.; N];
    let own = g.hands[g.turn].len();
    let other = g.hands[1 - g.turn].len();
    let width = g.field.as_ref().map_or(0, |f| f.cards.len());
    let digits = g.field.as_ref().map_or(0, |f| f.value.len());
    let flag = |b: bool| if b { 1. } else { 0. };
    let available = own + usize::from(!g.drew && g.remaining() > 0);
    x[0] = 1.;
    x[36] = flag(g.log.is_empty() && own == 11 && other == 11 && width == 0);
    x[1] = flag(g.drew);
    x[2] = flag(g.revolution);
    x[3] = (g.remaining() as f64 / 40.).clamp(0., 1.);
    x[4] = (g.log.len() as f64 / 30.).clamp(0., 1.);
    x[5] = flag(width == 0);
    for (offset, count) in [(6, own), (14, other)] {
        match count {
            1..=6 => x[offset + count - 1] = 1.,
            7..=9 => x[offset + 6] = 1.,
            13.. => x[offset + 7] = 1.,
            _ => {}
        }
    }
    if width == 0 {
        if (1..=4).contains(&own) {
            x[21 + own] = 1.;
        }
        x[26] = flag(other <= 4);
        x[27] = flag(g.log.last().is_some_and(|r| r.penalty));
    } else {
        x[28] = flag(width > available);
        x[29] = flag(width == available || width == own);
        x[30] = flag(width == 1);
        x[31] = flag(width >= 4);
        x[32] = flag(width >= 5);
        x[33] = flag(digits > width);
        x[34] = flag(digits == 2 * width);
        x[35] = flag(
            g.field
                .as_ref()
                .is_some_and(|f| matches!(f.value.as_str(), "X" | "1213" | "131311" | "13111211")),
        );
    }
    // A cut by X or 57 immediately returns the lead. Distinguish this
    // from earning a lead after the other player voluntarily passes.
    let last = |seat: usize| {
        g.log
            .iter()
            .rev()
            .take(8)
            .find(|r| r.seat == seat && r.action != crate::Action::Draw)
    };
    let mine = last(g.turn);
    let theirs = last(1 - g.turn);
    let short = own <= 4;
    let danger = other <= 4;
    x[37] = flag(mine.is_some_and(|m| m.clear && m.value == "X"));
    x[38] = flag(mine.is_some_and(|m| m.clear && m.value == "57"));
    x[39] = flag(mine.is_some_and(|m| m.action == crate::Action::Pass));
    x[40] = flag(theirs.is_some_and(|m| m.action == crate::Action::Pass));
    x[41] = flag(mine.is_some_and(|m| m.penalty));
    x[42] = flag(theirs.is_some_and(|m| m.penalty));
    x[43] = flag(mine.is_some_and(|m| m.penalty && m.drawn.len() >= 8));
    x[44] = flag(theirs.is_some_and(|m| m.penalty && m.drawn.len() >= 8));
    x[45] = flag(mine.is_some_and(|m| m.clear));
    x[46] = flag(theirs.is_some_and(|m| m.clear));
    x[47] = flag(g.drew && width == 0);
    x[48] = flag(g.drew && short);
    x[49] = flag(g.drew && own >= 12);
    x[50] = flag(g.drew && danger);
    x[51] = flag(g.drew && g.log.len() == 1);
    // Non-linear effects of a large hand after a deliberate foul. A broad
    // choice of replies is especially useful against the next short lead.
    x[52] = flag(own >= 18);
    x[53] = flag(other >= 18);
    x[54] = flag(own >= 25);
    x[55] = flag(other >= 25);
    x[56] = flag(width == 0 && own >= 13);
    x[57] = flag(width == 0 && other >= 13);
    x[58] = flag(short && danger);
    x[59] = flag(width == 0 && short && !g.drew);
    if let Some(field) = &g.field {
        let value = field.value.parse::<u128>().unwrap_or(u128::MAX);
        x[60] = flag(width == 2);
        x[61] = flag(width == 3);
        x[62] = flag(width == 1 && value >= 11);
        x[63] = flag(width == 2 && value < 57);
        x[64] = flag(width == 2 && value >= 1213);
        x[65] = flag(width == 3 && value >= 131011);
        x[66] = flag(width == 4 && value >= 13101211);
        x[67] = flag(digits >= width + 2);
        x[68] = flag(width >= 3 && digits == 2 * width);
        x[69] = flag(width > available && danger);
        x[70] = flag(width == own && width < 5);
        x[71] = flag(width == available && width != own);
        x[72] = flag(own >= 13 && width >= 4);
        x[73] = flag(own >= 18 && digits == 2 * width);
        x[74] = flag(own >= 18 && danger);
        x[75] = flag(g.revolution && digits > width);
    }
    x
}

fn logistic(beta: &[f64], x: &Row) -> f64 {
    let value: f64 = beta.iter().zip(x).map(|(a, b)| a * b).sum();
    1. / (1. + (-value).exp())
}

// Previous public model used for the paired evaluation.
#[cfg(test)]
const ORIGINAL: Row = [
    0.4221121, -0.4118060, -0.0289136, -0.6494125, -0.2041486, -0.0269746, 0.0534614, 0.0960503,
    0.0534739, -0.0420212, 0.0029567, -0.0234254, -0.1142733, -0.2194613, -0.4482635, -0.2463450,
    -0.1365167, -0.0436388, 0.1389001, 0.1234996, 0.2222922, -0.0965442, 0.2830744, 0.0471937,
    0.0087043, -0.0153465, -0.2473138, -0.1926429, 0.2338067, 0.3518092, 0.4495990, -0.6332366,
    -0.6377260, -0.0865167, -0.4607100, 0.4045913, 0.3694472, 0.2471017, -0.0606763, -0.0095341,
    1.0090596, 0.4961664, 0.4286814, -0.2491723, -0.6621778, 0.0978840, -0.0488922, -0.2541269,
    0.3966594, 0.4429639, 0.0571947, 1.3935385, 0.8202465, -0.4312167, 0.0544000, -0.0456047,
    0.2619209, 0.4122021, 0.0415810, 0.3352870, 0.2857203, -0.0751081, 0.3795731, -0.0226176,
    -0.5727328, 0.0784311, 0.2970905, 0.1102624, -0.5679817, -0.2713230, -0.1329281, -0.1232626,
    -0.2701975, -0.1500307, 0.0972164, 0.1478755,
];

// Fit on 15,964 completed games of the AssemblyScript prime bot.
// Reproduce via the ignored calibrate_two_seat training job below.
const WEIGHTS: Row = [
    0.5984056, -0.3210484, -0.0237744, -0.7588266, -0.3309127, 0.3434830, 0.8312382, 0.7169741,
    0.5618591, 0.3342913, 0.2649096, 0.1920424, -0.0946630, 0.0658594, -1.0279018, -0.6920635,
    -0.5340568, -0.2864567, -0.1263482, -0.1039914, 0.2067404, -0.6000779, 0.2995914, 0.1337326,
    0.0735657, 0.0020281, -0.2059669, 0.0196466, -0.4079932, 0.4221151, 0.3302558, -0.5956076,
    -0.5077020, -0.0142073, -0.5235477, 0.4991107, -0.0836665, 0.4280038, 0.3332792, 0.1589242,
    0.3209627, 0.5263289, -0.0952684, 0.4285520, -1.1949886, 0.1698029, 0.1050856, -0.3362636,
    0.4095258, -0.3101755, 0.0952710, 0.0000000, 0.1109966, 0.0362466, 0.1098487, -0.3543900,
    0.4683181, 0.6705225, 0.0112236, 0.0963879, 0.2313294, -0.3094606, 0.3531860, -0.0610394,
    -0.5946042, -0.1175007, 0.0829158, -0.0043113, -0.0065112, -0.0675827, -0.3001553, -0.2982493,
    -0.5022958, -0.0554953, 0.6325184, 0.0735613,
];

fn rates(g: &Game) -> Vec<f32> {
    let p = (100. * logistic(&WEIGHTS, &features(g)).clamp(0.02, 0.98)) as f32;
    if g.turn == 0 {
        vec![p, 100. - p]
    } else {
        vec![100. - p, p]
    }
}

#[cfg(test)]
mod train {
    use super::*;
    use crate::Settings;
    use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
    #[derive(Clone)]
    struct Sample {
        x: Row,
        outcome: f64,
        baseline: f64,
    }

    fn game(seed: u64) -> Vec<Sample> {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut deck = vec!["X".to_string(), "X".to_string()];
        for r in "A23456789TJQK".chars() {
            for s in "shdc".chars() {
                deck.push(format!("{r}{s}"));
            }
        }
        deck.shuffle(&mut rng);
        let hands = vec![deck.drain(..11).collect(), deck.drain(..11).collect()];
        let mut g = Game::position(Settings::default(), hands, deck, None, 0, false).unwrap();
        let levels = [rng.gen_range(1..=5), rng.gen_range(1..=5)];
        let mut samples = vec![];
        for _ in 0..150 {
            let i = g.turn;
            let mine = if g.field.is_none() { 1.4 } else { 1.0 } / (g.hands[i].len() as f64 + 2.);
            let theirs = 1. / (g.hands[1 - i].len() as f64 + 2.);
            samples.push((i, features(&g), mine / (mine + theirs)));
            let (action, _) = g.bot_with_rng(levels[i], &mut rng);
            g.act(i, action).unwrap();
            if g.finished() {
                return samples
                    .into_iter()
                    .map(|(i, x, baseline)| Sample {
                        x,
                        outcome: if i == g.rank[0] { 1. } else { 0. },
                        baseline,
                    })
                    .collect();
            }
        }
        vec![]
    }

    // Each deal shares one outcome. Keep its positions together when resampling
    // paired Brier differences, and retain equal weights per position.
    fn paired_interval(deals: &[(f64, usize)]) -> (f64, f64) {
        let mut rng = StdRng::seed_from_u64(20_250_717);
        let mut bootstrap = Vec::with_capacity(2_000);
        for _ in 0..2_000 {
            let (mut sum, mut count) = (0., 0);
            for _ in 0..deals.len() {
                let (difference, positions) = *deals.choose(&mut rng).unwrap();
                sum += difference;
                count += positions;
            }
            bootstrap.push(sum / count as f64);
        }
        bootstrap.sort_unstable_by(f64::total_cmp);
        (bootstrap[50], bootstrap[1950])
    }

    // Full-batch iteratively reweighted least squares, with a small L2
    // penalty. Only the nonzero features of a position contribute to the
    // Hessian. This avoids sensitivity to the order of the final few deals.
    fn fit(examples: &[Sample]) -> Row {
        let mut beta = [0.; N];
        let ridge = examples.len() as f64 * 0.00005;
        let mut indices = [0usize; N];
        for _ in 0..12 {
            let mut h = [[0.; N]; N];
            let mut grad = [0.; N];
            for row in examples {
                let mut n = 0;
                for (i, &v) in row.x.iter().enumerate() {
                    if v != 0. {
                        indices[n] = i;
                        n += 1;
                    }
                }
                let p = logistic(&beta, &row.x);
                for (pos, &i) in indices[..n].iter().enumerate() {
                    let a = row.x[i];
                    grad[i] += (row.outcome - p) * a;
                    for &j in &indices[..=pos] {
                        h[i][j] += p * (1. - p) * a * row.x[j];
                    }
                }
            }
            // Cholesky solve for the regularized Newton step.
            for i in 0..N {
                if i > 0 {
                    h[i][i] += ridge;
                    grad[i] -= ridge * beta[i];
                }
                for j in 0..=i {
                    let prior: f64 = h[i][..j].iter().zip(&h[j][..j]).map(|(a, b)| a * b).sum();
                    let r = h[i][j] - prior;
                    h[i][j] = if i == j { r.sqrt() } else { r / h[j][j] };
                }
                grad[i] = (grad[i]
                    - h[i][..i]
                        .iter()
                        .zip(&grad[..i])
                        .map(|(a, b)| a * b)
                        .sum::<f64>())
                    / h[i][i];
            }
            let mut maximum: f64 = 0.;
            for i in (0..N).rev() {
                let residual: f64 = (i + 1..N).map(|j| h[j][i] * grad[j]).sum();
                grad[i] = (grad[i] - residual) / h[i][i];
                maximum = maximum.max(grad[i].abs());
                beta[i] += grad[i];
            }
            if maximum < 1e-8 {
                break;
            }
        }
        beta
    }

    #[test]
    #[ignore = "offline calibration, 20,000 independent deals"]
    fn calibrate_two_seat() {
        let mut training = vec![];
        let mut held_out = vec![];
        let mut finished = [0, 0];
        for i in 0..20_000 {
            // Separate from the prior models and the paired rating tournament.
            let examples = game(2_001_000 + i);
            if examples.is_empty() {
                continue;
            }
            if i % 5 == 0 {
                held_out.push(examples);
                finished[1] += 1;
            } else {
                training.extend(examples);
                finished[0] += 1;
            }
        }
        let beta = fit(&training);
        // Evaluate the same seven-decimal precision and clipping used in review.
        let beta = beta.map(|w| (w * 1e7).round() / 1e7);
        let predict = |w: &[f64], s: &Sample| logistic(w, &s.x).clamp(0.02, 0.98);
        let (mut baseline, mut previous, mut fitted) = (0., 0., 0.);
        let mut paired = Vec::with_capacity(held_out.len());
        let mut count = 0;
        for deal in &held_out {
            let mut difference = 0.;
            for s in deal {
                let old = (predict(&ORIGINAL, s) - s.outcome).powi(2);
                let new = (predict(&beta, s) - s.outcome).powi(2);
                baseline += (s.baseline - s.outcome).powi(2);
                previous += old;
                fitted += new;
                difference += new - old;
            }
            paired.push((difference, deal.len()));
            count += deal.len();
        }
        let n = count as f64;
        let (lower, upper) = paired_interval(&paired);
        let start = &held_out[0][0];
        let won = held_out.iter().map(|g| g[0].outcome).sum::<f64>() / held_out.len() as f64;
        eprintln!(
            "first-turn outcomes={won:.6}, previous={:.6}, refit={:.6}",
            predict(&ORIGINAL, start),
            predict(&beta, start)
        );
        eprintln!(
            "train={} test={} excluded={} positions={} / {count}",
            finished[0],
            finished[1],
            20_000 - finished[0] - finished[1],
            training.len(),
        );
        eprintln!(
            "Brier baseline={:.9} previous={:.9} refit={:.9}",
            baseline / n,
            previous / n,
            fitted / n
        );
        eprintln!(
            "refit - previous={:.9}, paired 95% interval=[{lower:.9}, {upper:.9}]",
            (fitted - previous) / n
        );
        eprintln!("weights={beta:.7?}");
        assert!(previous < baseline);
        assert!(fitted < baseline);
    }
}

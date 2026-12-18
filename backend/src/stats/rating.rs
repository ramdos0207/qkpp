//! One rating period per finished game. All updates use pre-game values.
//! See Mark Glickman's Glicko-2 worked example and Weng & Lin (2011),
//! Algorithm 4 (Plackett–Luce). Ratings share the same display scale.
use serde::{Deserialize, Serialize};

pub(super) const INITIAL_RATING: i32 = 1500;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct Rating {
    pub rating: f64,
    pub deviation: f64,
    pub(super) volatility: f64,
    pub games: usize,
}
impl Default for Rating {
    fn default() -> Self {
        Self {
            rating: f64::from(INITIAL_RATING),
            deviation: 350.,
            volatility: 0.06,
            games: 0,
        }
    }
}

impl Rating {
    pub(super) fn anchor(value: i32) -> Self {
        Self {
            rating: f64::from(value),
            deviation: 60.,
            ..Self::default()
        }
    }
    fn glicko(self, opponents: &[(Rating, f64)]) -> Self {
        const SCALE: f64 = 173.7178;
        const TAU: f64 = 0.5;
        let phi2 = (self.deviation / SCALE).powi(2);
        let mut information = 0.;
        let mut improvement = 0.;
        for (other, score) in opponents {
            let g = (1. + 3. * (other.deviation / SCALE / std::f64::consts::PI).powi(2))
                .sqrt()
                .recip();
            let expectation = (1. + (g * (other.rating - self.rating) / SCALE).exp()).recip();
            information += g * g * expectation * (1. - expectation);
            improvement += g * (score - expectation);
        }
        let v = information.max(1e-12).recip();
        let delta2 = (improvement * v).powi(2);
        let a0 = self.volatility.powi(2).ln();
        let f = |x: f64| {
            let t = x.exp();
            let sum = phi2 + v + t;
            t * (delta2 - sum) / (2. * sum * sum) - (x - a0) / (TAU * TAU)
        };
        let mut a = a0;
        let mut b = if delta2 > phi2 + v {
            (delta2 - phi2 - v).ln()
        } else {
            let mut b = a0 - TAU;
            while f(b) < 0. {
                b -= TAU
            }
            b
        };
        let (mut fa, mut fb) = (f(a), f(b));
        for _ in 0..100 {
            if (b - a).abs() < 1e-6 {
                break;
            }
            let c = a + (a - b) * fa / (fb - fa);
            let fc = f(c);
            if fc * fb <= 0. {
                a = b;
                fa = fb;
            } else {
                fa /= 2.
            }
            b = c;
            fb = fc;
        }
        let volatility = (a * 0.5).exp();
        let variance = ((phi2 + volatility * volatility).recip() + information).recip();
        Self {
            rating: self.rating + SCALE * variance * improvement,
            deviation: SCALE * variance.sqrt(),
            volatility,
            games: self.games + 1,
        }
    }
}

pub fn update(ratings: &[Rating], order: &[usize], left: &[usize]) -> Vec<Rating> {
    // The engine appends forfeits in reverse exit order for match history.
    debug_assert!(order.iter().rev().take(left.len()).eq(left));
    let mut updated = if ratings.len() == 2 {
        (0..2)
            .map(|i| ratings[i].glicko(&[(ratings[1 - i], if order[0] == i { 1. } else { 0. })]))
            .collect()
    } else {
        plackett_luce(ratings, order, left.len())
    };
    // Even highly expected forfeits cost at least one displayed point.
    for &i in left {
        let before = ratings[i].rating.round();
        if updated[i].rating.round() >= before {
            updated[i].rating = before - 1.;
        }
    }
    updated
}

fn plackett_luce(ratings: &[Rating], order: &[usize], forfeits: usize) -> Vec<Rating> {
    let beta = 175_f64;
    let variance: Vec<_> = ratings
        .iter()
        .map(|r| r.deviation.powi(2) + 3.5_f64.powi(2))
        .collect();
    let c = variance
        .iter()
        .map(|v| v + beta.powi(2))
        .sum::<f64>()
        .sqrt();
    let mut updated = ratings.to_vec();
    let mut omega = vec![0.; ratings.len()];
    let mut delta = vec![0.; ratings.len()];
    // Forfeits lose to every finisher. Stop once only forfeits remain:
    // there is no observed skill comparison among them.
    for start in 0..order.len().saturating_sub(forfeits.max(1)) {
        let remaining = &order[start..];
        let best = remaining
            .iter()
            .map(|&i| ratings[i].rating)
            .fold(f64::NEG_INFINITY, f64::max);
        let weight = |i: usize| ((ratings[i].rating - best) / c).exp();
        let sum = remaining.iter().map(|&i| weight(i)).sum::<f64>();
        for &i in remaining {
            let p = weight(i) / sum;
            omega[i] += (if remaining[0] == i { 1. } else { 0. }) - p;
            delta[i] += p * (1. - p);
        }
    }
    for (i, r) in updated.iter_mut().enumerate() {
        r.rating += variance[i] / c * omega[i];
        let gamma = variance[i].sqrt() / c;
        r.deviation =
            (variance[i] * (1. - gamma * variance[i] / c.powi(2) * delta[i]).max(0.0001)).sqrt();
        r.games += 1;
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_glicko_example() {
        let r = |rating, deviation| Rating {
            rating,
            deviation,
            ..Rating::default()
        };
        let after = r(1500., 200.).glicko(&[
            (r(1400., 30.), 1.),
            (r(1550., 100.), 0.),
            (r(1700., 300.), 0.),
        ]);
        assert!((after.rating - 1464.06).abs() < 0.01);
        assert!((after.deviation - 151.52).abs() < 0.01);
        assert!((after.volatility - 0.059996).abs() < 0.000001);
    }
    #[test]
    fn equal_opponents_follow_finish_order() {
        for n in 2..=12 {
            let order: Vec<_> = (0..n).rev().collect();
            let after = update(&vec![Rating::default(); n], &order, &[]);
            assert!(after.windows(2).all(|p| p[0].rating < p[1].rating));
            assert!(after.iter().all(|r| r.deviation < 350. && r.deviation > 0.));
        }
    }

    #[test]
    fn forfeits_are_unordered_below_the_finishers() {
        let ratings = [Rating::default(); 4];
        let normal = update(&ratings, &[2, 0, 1, 3], &[]);
        let result = update(&ratings, &[2, 0, 1, 3], &[3, 1]);
        for i in [2, 0] {
            assert_eq!(result[i].rating, normal[i].rating);
            assert_eq!(result[i].deviation, normal[i].deviation);
        }
        assert!(result[1].rating < 1500.);
        assert_eq!(result[3].rating, result[1].rating);
        assert_eq!(result[3].deviation, result[1].deviation);
    }

    #[test]
    fn only_forfeits_have_a_minimum_displayed_loss() {
        let player = |rating| Rating {
            rating,
            deviation: 50.,
            ..Rating::default()
        };
        let ratings = [player(700.25), player(2500.), player(2500.)];
        for order in [&[1, 0][..], &[1, 2, 0][..]] {
            let before = &ratings[..order.len()];
            let normal = update(before, order, &[]);
            let forfeited = update(before, order, &[0]);
            assert_eq!(normal[0].rating.round(), 700.);
            assert_eq!(forfeited[0].rating.round(), 699.);
            assert_eq!(forfeited[0].deviation, normal[0].deviation);
            assert_eq!(forfeited[1].rating, normal[1].rating);
        }
    }
}

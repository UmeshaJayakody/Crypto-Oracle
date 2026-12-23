//! Walk-forward test of the direction model.
//!
//! The calendar from 2020 on is cut into 60-day blocks. Before each block the model is trained
//! from scratch, using only rows whose outcome was already known, then it predicts the block.

use rayon::prelude::*;

use super::metrics::log_loss;
use crate::features::{Rows, WARMUP};
use crate::market::{BASE_DAY, Market};
use crate::model::trees::Params;
use crate::model::{Direction, Training, sigmoid};

/// 2020-01-01 as a calendar index.
pub const TEST_START: usize = (18_262 - BASE_DAY) as usize;
pub const BLOCK: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Will the price be higher after the horizon?
    Up,
    /// Will this coin do better than the median coin?
    Beat,
}

impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Target::Up => "up",
            Target::Beat => "beat",
        }
    }
}

/// One out-of-sample forecast and what really happened.
#[derive(Clone, Copy, Debug)]
pub struct Pred {
    pub coin: u16,
    pub day: u32,
    pub block: u16,
    pub y: bool,
    pub z_line: f64,
    pub z_tree: f64,
    /// Share of "yes" in the training rows: the forecast of someone with no skill.
    pub base: f64,
}

impl Pred {
    /// Average log-odds of the two models.
    pub fn z(&self) -> f64 {
        (self.z_line + self.z_tree) / 2.0
    }
}

/// Median future return across coins, per day. NaN when fewer than four coins traded.
pub fn median_future(m: &Market, h: usize) -> Vec<f64> {
    let mut v = Vec::with_capacity(m.coins.len());
    (0..m.days)
        .map(|d| {
            v.clear();
            v.extend(
                m.coins
                    .iter()
                    .filter(|c| d >= c.first + WARMUP)
                    .map(|c| c.future(d, h))
                    .filter(|f| !f.is_nan()),
            );
            if v.len() < 4 {
                return f64::NAN;
            }
            v.sort_unstable_by(f64::total_cmp);
            let n = v.len();
            if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
        })
        .collect()
}

/// What happened after each row: the future return, minus the median coin for `Beat`.
/// NaN when the outcome is not known yet.
pub fn outcomes(m: &Market, rows: &Rows, h: usize, target: Target) -> Vec<f64> {
    let median = (target == Target::Beat).then(|| median_future(m, h));
    (0..rows.len())
        .map(|i| {
            let (c, d) = (rows.coin[i] as usize, rows.day[i] as usize);
            let f = m.coins[c].future(d, h);
            match &median {
                Some(med) => f - med[d],
                None => f,
            }
        })
        .collect()
}

/// Forecasts of a model that learned from more coins, kept for the tested coins only and scored
/// against the same answers as the tested coins' own model: beating the middle tested coin.
/// The tested coins must come first in `wide`, in the same order as in `m`.
pub fn on_tested_coins(wide_preds: Vec<Pred>, m: &Market, rows: &Rows, h: usize) -> Vec<Pred> {
    let out = outcomes(m, rows, h, Target::Beat);
    let truth: std::collections::HashMap<(u16, u32), bool> = (0..rows.len())
        .filter(|&i| !out[i].is_nan() && out[i] != 0.0)
        .map(|i| ((rows.coin[i], rows.day[i]), out[i] > 0.0))
        .collect();
    wide_preds
        .into_iter()
        .filter(|q| (q.coin as usize) < m.coins.len())
        .filter_map(|q| truth.get(&(q.coin, q.day)).map(|&y| Pred { y, ..q }))
        .collect()
}

pub struct Setup {
    pub horizon: usize,
    pub target: Target,
    pub params: Params,
    /// Mixes up the answers, to prove the test itself cannot produce skill.
    pub shuffle: bool,
    /// Changes the random choices of the trees. 0 gives the published results.
    pub seed: u32,
}

impl Setup {
    pub fn new(horizon: usize, target: Target) -> Self {
        Self { horizon, target, params: Params::default(), shuffle: false, seed: 0 }
    }
}

/// Picks training rows whose outcome was known before calendar index `before`.
pub fn known_before(rows: &Rows, out: &[f64], h: usize, before: usize) -> Vec<u32> {
    (0..rows.len())
        .filter(|&i| rows.day[i] as usize + h < before && !out[i].is_nan())
        .map(|i| i as u32)
        .collect()
}

pub fn run(m: &Market, rows: &Rows, setup: &Setup) -> Vec<Pred> {
    let h = setup.horizon;
    let mut out = outcomes(m, rows, h, setup.target);
    if setup.shuffle {
        shuffle_days(rows, &mut out);
    }
    if m.days < TEST_START + h + 2 {
        return vec![];
    }
    let blocks = (m.days - 1 - h - TEST_START) / BLOCK + 1;
    let parts: Vec<Vec<Pred>> = (0..blocks)
        .into_par_iter()
        .map(|b| {
            let start = TEST_START + b * BLOCK;
            let picked = known_before(rows, &out, h, start);
            if picked.len() < 1000 {
                return vec![];
            }
            let y: Vec<u8> = picked.iter().map(|&i| (out[i as usize] > 0.0) as u8).collect();
            let day: Vec<u32> = picked.iter().map(|&i| rows.day[i as usize]).collect();
            let t = Training { k: rows.k, x: &rows.x, rows: &picked, y: &y, day: &day, days: m.days };
            let seed = 1_000_003u32
                .wrapping_mul(b as u32 + 1)
                .wrapping_add(h as u32)
                .wrapping_add(setup.seed.wrapping_mul(7_919));
            let model = Direction::fit(&t, &setup.params, seed);
            (0..rows.len())
                .filter(|&i| {
                    let d = rows.day[i] as usize;
                    // A tie with the median is neither better nor worse, so it is left out.
                    d >= start
                        && d < start + BLOCK
                        && !out[i].is_nan()
                        && !(setup.target == Target::Beat && out[i] == 0.0)
                })
                .map(|i| {
                    let (z_line, z_tree) = model.log_odds(rows.row(i));
                    Pred {
                        coin: rows.coin[i],
                        day: rows.day[i],
                        block: b as u16,
                        y: out[i] > 0.0,
                        z_line,
                        z_tree,
                        base: model.base_rate,
                    }
                })
                .collect()
        })
        .collect();
    parts.into_iter().flatten().collect()
}

/// Gives every day the outcomes of some other day.
fn shuffle_days(rows: &Rows, out: &mut [f64]) {
    let mut rng = crate::rng::Rng::new(2024);
    let known: Vec<usize> = (0..rows.len()).filter(|&i| !out[i].is_nan()).collect();
    for i in (1..known.len()).rev() {
        out.swap(known[i], known[rng.below(i + 1)]);
    }
}

// ---------------------------------------------------------------------------
// Turning model scores into honest probabilities
// ---------------------------------------------------------------------------

/// The raw model is too sure of itself. This scale shrinks its log-odds toward 50/50.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Calibration {
    pub scale: f64,
}

impl Calibration {
    /// Used until enough past forecasts exist to measure the scale.
    pub const DEFAULT: Self = Self { scale: 0.5 };

    pub fn probability(&self, z: f64) -> f64 {
        sigmoid(self.scale * z)
    }

    /// Finds the scale that would have given the best probabilities on past forecasts.
    pub fn fit(past: &[(f64, bool)]) -> Self {
        if past.len() < 2000 {
            return Self::DEFAULT;
        }
        let loss = |s: f64| -> f64 {
            past.iter().map(|&(z, y)| log_loss(sigmoid(s * z), y)).sum::<f64>() / past.len() as f64
        };
        // The loss has a single low point, so narrowing the interval finds it.
        let (mut lo, mut hi) = (0.0f64, 1.5f64);
        for _ in 0..30 {
            let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if loss(a) < loss(b) { hi = b } else { lo = a }
        }
        Self { scale: (lo + hi) / 2.0 }
    }
}

/// Probability for every forecast, calibrated only on forecasts already settled at the time.
pub fn calibrated(preds: &[Pred], h: usize) -> Vec<f64> {
    let blocks = preds.iter().map(|p| p.block).max().map_or(0, |b| b as usize + 1);
    let scales: Vec<Calibration> = (0..blocks)
        .into_par_iter()
        .map(|b| {
            let start = TEST_START + b * BLOCK;
            let past: Vec<(f64, bool)> = preds
                .iter()
                .filter(|p| p.day as usize + h < start)
                .map(|p| (p.z(), p.y))
                .collect();
            Calibration::fit(&past)
        })
        .collect();
    preds.iter().map(|p| scales[p.block as usize].probability(p.z())).collect()
}

/// For each forecast: was it among the `share` most confident, judged only by earlier blocks?
/// The first four blocks have no history to compare with, so they are never chosen.
pub fn most_confident(preds: &[Pred], share: f64) -> Vec<bool> {
    let blocks = preds.iter().map(|p| p.block).max().map_or(0, |b| b as usize + 1);
    let cuts: Vec<f64> = (0..blocks)
        .into_par_iter()
        .map(|b| if b < 4 { f64::INFINITY } else { confidence_cut(&preds_before(preds, b), share) })
        .collect();
    preds.iter().map(|p| p.z().abs() >= cuts[p.block as usize]).collect()
}

fn preds_before(preds: &[Pred], block: usize) -> Vec<f64> {
    preds.iter().filter(|p| (p.block as usize) < block).map(|p| p.z().abs()).collect()
}

/// The confidence a forecast needs to be in the top `share` of `strengths`.
pub fn confidence_cut(strengths: &[f64], share: f64) -> f64 {
    let mut v = strengths.to_vec();
    if v.is_empty() {
        return f64::INFINITY;
    }
    v.sort_unstable_by(f64::total_cmp);
    v[((1.0 - share) * (v.len() - 1) as f64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::metrics::hit_rate;
    use crate::testing::random_market;

    fn accuracy(preds: &[Pred]) -> super::super::metrics::Score {
        hit_rate(preds.iter().map(|p| (p.day, (p.z() > 0.0) == p.y)), 30)
    }

    #[test]
    fn finds_nothing_in_pure_noise() {
        let m = random_market(8, 1500, 21, 0.0);
        let rows = Rows::build(&m);
        let s = accuracy(&run(&m, &rows, &Setup::new(1, Target::Up)));
        assert!((s.accuracy - 0.5).abs() < 0.03, "{s:?}");
    }

    #[test]
    fn finds_a_planted_pattern_and_shuffling_kills_it() {
        let m = random_market(8, 1500, 22, 0.35);
        let rows = Rows::build(&m);
        let mut setup = Setup::new(1, Target::Up);
        let real = accuracy(&run(&m, &rows, &setup));
        assert!(real.low > 0.55, "{real:?}");
        setup.shuffle = true;
        let mixed = accuracy(&run(&m, &rows, &setup));
        assert!((mixed.accuracy - 0.5).abs() < 0.03, "{mixed:?}");
    }

    #[test]
    fn training_rows_are_settled_before_the_block() {
        let m = random_market(4, 1200, 9, 0.0);
        let rows = Rows::build(&m);
        for h in [1usize, 7, 30] {
            let out = outcomes(&m, &rows, h, Target::Up);
            let picked = known_before(&rows, &out, h, 1000);
            assert!(picked.iter().all(|&i| rows.day[i as usize] as usize + h < 1000));
            assert!(picked.iter().any(|&i| rows.day[i as usize] as usize + h == 999));
        }
    }

    #[test]
    fn calibration_shrinks_an_overconfident_model() {
        let mut rng = crate::rng::Rng::new(8);
        // True log-odds are only 0.3 of what the model claims.
        let past: Vec<(f64, bool)> = (0..40_000)
            .map(|_| {
                let z = (rng.unit() - 0.5) * 4.0;
                (z, rng.unit() < sigmoid(0.3 * z))
            })
            .collect();
        let c = Calibration::fit(&past);
        assert!((c.scale - 0.3).abs() < 0.05, "{c:?}");
    }
}

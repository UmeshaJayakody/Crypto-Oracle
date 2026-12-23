//! How far the price may move.
//!
//! Direction is close to a coin flip, but the size of moves is predictable: calm follows calm
//! and storms follow storms. A regression forecasts volatility, then the range comes from how
//! far prices really moved in the last four years, measured in units of that forecast.
//!
//! The range is centred on today's price. Tests showed that carrying the average drift of past
//! years forward makes the range worse, so no drift is assumed.

use super::logistic::solve;
use crate::market::{Coin, Market, mean};

pub const INPUTS: usize = 8;
/// A coin needs this much history before it gets a range.
pub const MIN_HISTORY: usize = 91;
/// Past moves from this many days set the width of the range: one full four-year cycle.
pub const MEMORY: usize = 1460;

/// Volatility of the last day, week, month and quarter, Bitcoin's week and month, and how much
/// more (or less) options traders expect Bitcoin to move than it did last month. That last input
/// is 0 when the options index is unknown, as before March 2021.
pub fn inputs(m: &Market, c: &Coin, d: usize) -> Option<[f64; INPUTS]> {
    if d < c.first + MIN_HISTORY || d > c.last {
        return None;
    }
    let btc = &m.coins[0];
    let implied = m.signal(crate::data::signals::DVOL_BTC, d, 0, 3);
    let gap = if implied > 0.0 {
        ((implied / 100.0).powi(2) / 365.0).ln() - mean(&btc.range_var, d, 30).ln()
    } else {
        0.0
    };
    let x = [
        1.0,
        c.range_var[d].ln(),
        mean(&c.range_var, d, 7).ln(),
        mean(&c.range_var, d, 30).ln(),
        mean(&c.range_var, d, 90).ln(),
        mean(&btc.range_var, d, 7).ln(),
        mean(&btc.range_var, d, 30).ln(),
        gap,
    ];
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// One day of one coin: what was known, and what followed.
#[derive(Clone, Copy)]
pub struct Case {
    pub coin: usize,
    pub day: usize,
    pub x: [f64; INPUTS],
    /// Log of the average daily variance over the horizon.
    pub y: f64,
    /// Log return over the horizon.
    pub move_: f64,
}

pub fn cases(m: &Market, h: usize) -> Vec<Case> {
    let mut out = Vec::new();
    for d in 0..m.days {
        for (ci, c) in m.coins.iter().enumerate() {
            if d + h > c.last {
                continue;
            }
            let Some(x) = inputs(m, c, d) else { continue };
            let variance = (1..=h).map(|k| c.range_var[d + k]).sum::<f64>() / h as f64;
            let move_ = c.future(d, h);
            if variance.is_finite() && move_.is_finite() {
                out.push(Case { coin: ci, day: d, x, y: variance.ln(), move_ });
            }
        }
    }
    out
}

/// Volatility forecast and typical moves for one horizon.
#[derive(Clone, Debug)]
pub struct Horizon {
    pub h: usize,
    pub weights: [f64; INPUTS],
    /// Past moves divided by the volatility forecast for that day, sorted and centred on zero.
    pub moves: Vec<f64>,
}

impl Horizon {
    /// Learns from cases that were settled before calendar index `before`.
    pub fn fit(cases: &[Case], h: usize, before: usize) -> Self {
        let width = INPUTS + 1;
        let mut a = vec![0.0; INPUTS * width];
        for c in cases.iter().filter(|c| c.day + h < before) {
            for r in 0..INPUTS {
                for k in 0..INPUTS {
                    a[r * width + k] += c.x[r] * c.x[k];
                }
                a[r * width + INPUTS] += c.x[r] * c.y;
            }
        }
        for r in 0..INPUTS {
            a[r * width + r] += 1e-3;
        }
        solve(&mut a, INPUTS);
        let mut weights = [0.0; INPUTS];
        for (r, w) in weights.iter_mut().enumerate() {
            *w = a[r * width + INPUTS];
        }
        let mut model = Self { h, weights, moves: vec![] };
        let mut moves: Vec<f64> = cases
            .iter()
            .filter(|c| c.day + h < before && c.day + h + MEMORY >= before)
            .map(|c| c.move_ / model.sigma(&c.x))
            .collect();
        moves.sort_unstable_by(f64::total_cmp);
        let middle = quantile(&moves, 0.5);
        moves.iter_mut().for_each(|v| *v -= middle);
        model.moves = moves;
        model
    }

    pub fn log_variance(&self, x: &[f64; INPUTS]) -> f64 {
        self.weights.iter().zip(x).map(|(w, v)| w * v).sum()
    }

    /// Expected size of the move over the whole horizon, as a log return.
    pub fn sigma(&self, x: &[f64; INPUTS]) -> f64 {
        (self.h as f64 * self.log_variance(x).exp()).sqrt()
    }

    /// Share of past standardized moves below `lo` or above `hi`.
    pub fn share_outside(&self, lo: f64, hi: f64) -> f64 {
        let n = self.moves.len() as f64;
        let below = self.moves.partition_point(|&v| v < lo) as f64;
        let above = n - self.moves.partition_point(|&v| v <= hi) as f64;
        (below + above) / n
    }

    /// Standardized move at quantile `q` (0 to 1), interpolated between past moves.
    pub fn quantile(&self, q: f64) -> f64 {
        quantile(&self.moves, q)
    }
}

/// Value at quantile `q` of a sorted list, interpolated.
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let at = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let low = at.floor() as usize;
    let high = (low + 1).min(sorted.len() - 1);
    sorted[low] + (sorted[high] - sorted[low]) * (at - low as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::random_market;

    #[test]
    fn range_holds_about_as_often_as_it_claims() {
        let m = random_market(6, 1400, 4, 0.0);
        for h in [1usize, 7] {
            let all = cases(&m, h);
            let model = Horizon::fit(&all, h, 1000);
            let (lo, hi) = (model.quantile(0.1), model.quantile(0.9));
            let later: Vec<&Case> = all.iter().filter(|c| c.day >= 1000).collect();
            let held = later
                .iter()
                .filter(|c| {
                    let s = model.sigma(&c.x);
                    c.move_ >= lo * s && c.move_ <= hi * s
                })
                .count() as f64
                / later.len() as f64;
            assert!((held - 0.8).abs() < 0.08, "horizon {h}: held {held}");
        }
    }

    #[test]
    fn quantiles_interpolate() {
        let v = [0.0, 1.0, 2.0, 3.0];
        assert_eq!(quantile(&v, 0.0), 0.0);
        assert_eq!(quantile(&v, 0.5), 1.5);
        assert_eq!(quantile(&v, 1.0), 3.0);
        assert!(quantile(&[], 0.5).is_nan());
    }
}

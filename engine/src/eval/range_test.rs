//! Walk-forward test of the price range: how often did the price really stay inside?

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::walk_forward::{BLOCK, TEST_START};
use crate::market::Market;
use crate::model::range::{Case, Horizon, cases};
use crate::util::year_of;

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct RangeReport {
    #[ts(type = "number")]
    pub horizon: usize,
    /// How often the 80% range held. The goal is 0.80.
    pub held80: f64,
    /// How often the 50% range held. The goal is 0.50.
    pub held50: f64,
    pub worst_year: f64,
    pub best_year: f64,
    pub years: Vec<YearHeld>,
    /// Share of the ups and downs in volatility that the forecast explains.
    pub volatility_r2: f64,
    /// Range error compared with using each coin's whole history (negative is better).
    pub error_vs_history: f64,
    /// Range error compared with using only the last 90 days (negative is better).
    pub error_vs_last90: f64,
    #[ts(type = "number")]
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct YearHeld {
    #[ts(type = "number")]
    pub year: i64,
    pub held80: f64,
    #[ts(type = "number")]
    pub count: usize,
}

/// Penalty for an 80% range: wide ranges cost a little, misses cost a lot.
pub fn range_error(r: f64, lo: f64, hi: f64) -> f64 {
    let low_side = if r < lo { (lo - r) * 0.9 } else { (r - lo) * 0.1 };
    let high_side = if r > hi { (r - hi) * 0.9 } else { (hi - r) * 0.1 };
    low_side + high_side
}

fn sorted_band(v: &mut [f64]) -> (f64, f64) {
    v.sort_unstable_by(f64::total_cmp);
    let at = |q: f64| v[(q * (v.len() - 1) as f64) as usize];
    (at(0.1), at(0.9))
}

/// One range from the test, and what the price really did.
#[derive(Clone, Copy, Debug)]
pub struct Checked {
    pub coin: usize,
    pub day: usize,
    pub held80: bool,
    pub held50: bool,
    /// Penalty of the model's 80% range, and of the two simple ranges it is compared with.
    pub error: f64,
    pub error_history: f64,
    pub error_last90: f64,
    /// Volatility forecast error, and the error of always forecasting the coin's usual level.
    pub miss: f64,
    pub plain: f64,
}

/// Every range of the walk-forward test, each made only from days settled before its block.
pub fn check(m: &Market, h: usize) -> Vec<Checked> {
    let all = cases(m, h);
    let coins = m.coins.len();
    let blocks = (m.days - 1 - h - TEST_START) / BLOCK + 1;
    let mut out = vec![];
    for b in 0..blocks {
        let start = TEST_START + b * BLOCK;
        let model = Horizon::fit(&all, h, start);
        let mut history: Vec<Vec<f64>> = vec![vec![]; coins];
        let mut recent: Vec<Vec<f64>> = vec![vec![]; coins];
        let mut usual = vec![(0.0, 0usize); coins];
        for c in all.iter().filter(|c| c.day + h < start) {
            history[c.coin].push(c.move_);
            usual[c.coin].0 += c.y;
            usual[c.coin].1 += 1;
            if c.day + h + 90 >= start {
                recent[c.coin].push(c.move_);
            }
        }
        let bands: Vec<Option<((f64, f64), (f64, f64))>> = (0..coins)
            .map(|c| {
                (history[c].len() >= 200 && recent[c].len() >= 30)
                    .then(|| (sorted_band(&mut history[c]), sorted_band(&mut recent[c])))
            })
            .collect();
        let (lo80, hi80) = (model.quantile(0.1), model.quantile(0.9));
        let (lo50, hi50) = (model.quantile(0.25), model.quantile(0.75));
        let test = |c: &&Case| c.day >= start && c.day < start + BLOCK;
        for c in all.iter().filter(test) {
            let Some((whole, last90)) = bands[c.coin] else { continue };
            let s = model.sigma(&c.x);
            let r = c.move_;
            out.push(Checked {
                coin: c.coin,
                day: c.day,
                held80: r >= lo80 * s && r <= hi80 * s,
                held50: r >= lo50 * s && r <= hi50 * s,
                error: range_error(r, lo80 * s, hi80 * s),
                error_history: range_error(r, whole.0, whole.1),
                error_last90: range_error(r, last90.0, last90.1),
                miss: c.y - model.log_variance(&c.x),
                plain: c.y - usual[c.coin].0 / usual[c.coin].1 as f64,
            });
        }
    }
    out
}

pub fn run(m: &Market, h: usize) -> RangeReport {
    let checked = check(m, h);
    let n = checked.len();
    let share = |f: fn(&Checked) -> bool| checked.iter().filter(|c| f(c)).count() as f64 / n as f64;
    let sum = |f: fn(&Checked) -> f64| checked.iter().map(f).sum::<f64>();
    let mut years: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for c in &checked {
        let y = years.entry(year_of(m.day_number(c.day))).or_default();
        y.0 += c.held80 as usize;
        y.1 += 1;
    }
    let years: Vec<YearHeld> = years
        .into_iter()
        .filter(|(_, (_, count))| *count > 500)
        .map(|(year, (held, count))| YearHeld { year, held80: held as f64 / count as f64, count })
        .collect();
    let edge = |f: fn(f64, f64) -> f64, start: f64| years.iter().map(|y| y.held80).fold(start, f);
    let err = sum(|c| c.error);
    RangeReport {
        horizon: h,
        held80: share(|c| c.held80),
        held50: share(|c| c.held50),
        worst_year: edge(f64::min, 1.0),
        best_year: edge(f64::max, 0.0),
        volatility_r2: 1.0 - sum(|c| c.miss * c.miss) / sum(|c| c.plain * c.plain),
        error_vs_history: err / sum(|c| c.error_history) - 1.0,
        error_vs_last90: err / sum(|c| c.error_last90) - 1.0,
        years,
        count: n,
    }
}

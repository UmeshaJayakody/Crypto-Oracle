//! Walk-forward test of the big-move chance: the share of past moves, scaled by today's volatility
//! forecast, that went further than the threshold, compared with how often the coin usually moves
//! that much.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::metrics::{Score, auc, average, block_days, log_loss};
use super::report::Bucket;
use super::walk_forward::{BLOCK, TEST_START};
use crate::market::Market;
use crate::model::range::{Horizon, cases};

/// Days ahead, and the size of move in percent that counts as big.
pub const BIG_MOVES: [(usize, f64); 2] = [(1, 5.0), (7, 10.0)];

/// A coin needs this many settled moves before its usual share is trusted.
const MIN_HISTORY: usize = 200;

/// Log-return limits of a move of `pct` percent down and up.
fn limits(pct: f64) -> (f64, f64) {
    ((1.0 - pct / 100.0).ln(), (1.0 + pct / 100.0).ln())
}

/// Whether a move, as a log return, went more than `pct` percent up or down.
pub fn is_big(move_: f64, pct: f64) -> bool {
    let (down, up) = limits(pct);
    move_ < down || move_ > up
}

/// The model's chance of a move beyond `pct` percent, given the volatility forecast `sigma`.
pub fn chance(model: &Horizon, sigma: f64, pct: f64) -> f64 {
    let (down, up) = limits(pct);
    model.share_outside(down / sigma, up / sigma).clamp(0.002, 0.998)
}

/// The coin's usual share of big moves. One big and one small move are added, so a short
/// history never says 0% or 100%.
pub fn usual(big: usize, all: usize) -> f64 {
    (big as f64 + 1.0) / (all as f64 + 2.0)
}

/// One test forecast and what happened.
#[derive(Clone, Copy, Debug)]
pub struct BigCase {
    pub day: usize,
    pub chance: f64,
    pub usual: f64,
    pub big: bool,
}

/// Every big-move chance of the walk-forward test, each made only from days settled before its
/// block.
pub fn check(m: &Market, h: usize, pct: f64) -> Vec<BigCase> {
    let all = cases(m, h);
    let blocks = (m.days - 1 - h - TEST_START) / BLOCK + 1;
    let mut out = vec![];
    for b in 0..blocks {
        let start = TEST_START + b * BLOCK;
        let model = Horizon::fit(&all, h, start);
        let mut past = vec![(0usize, 0usize); m.coins.len()];
        for c in all.iter().filter(|c| c.day + h < start) {
            past[c.coin].0 += is_big(c.move_, pct) as usize;
            past[c.coin].1 += 1;
        }
        for c in all.iter().filter(|c| c.day >= start && c.day < start + BLOCK) {
            let (big, n) = past[c.coin];
            if n < MIN_HISTORY {
                continue;
            }
            out.push(BigCase {
                day: c.day,
                chance: chance(&model, model.sigma(&c.x), pct),
                usual: usual(big, n),
                big: is_big(c.move_, pct),
            });
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct BigMoveReport {
    #[ts(type = "number")]
    pub horizon: usize,
    pub threshold_pct: f64,
    /// Share of test forecasts followed by a big move.
    pub happened: f64,
    /// How often a forecast followed by a big move had a higher chance than one that was not.
    /// 0.5 is no skill.
    pub auc: f64,
    /// The same score for each coin's usual share.
    pub usual_auc: f64,
    /// Log-loss gain over the usual share, per forecast, with its 95% interval (in `accuracy`,
    /// `low` and `high`). Above 0 is better.
    pub gain: Score,
    /// Forecasts sorted by chance into five equal groups: what was said, what happened.
    pub buckets: Vec<Bucket>,
    #[ts(type = "number")]
    pub count: usize,
}

impl BigMoveReport {
    /// Clearly better than the coin's usual share: the whole interval of the gain is above 0.
    pub fn beats_usual(&self) -> bool {
        self.gain.low > 0.0
    }
}

pub fn run(m: &Market, h: usize, pct: f64) -> BigMoveReport {
    let cases = check(m, h, pct);
    let n = cases.len().max(1);
    let gain = average(
        cases.iter().map(|c| (c.day as u32, log_loss(c.usual, c.big) - log_loss(c.chance, c.big))),
        block_days(h),
    );
    let ranked = |f: fn(&BigCase) -> f64| auc(&cases.iter().map(|c| (f(c), c.big)).collect::<Vec<_>>());
    let mut order: Vec<&BigCase> = cases.iter().collect();
    order.sort_unstable_by(|a, b| a.chance.total_cmp(&b.chance));
    let buckets = order
        .chunks(n.div_ceil(5))
        .map(|part| Bucket {
            said: part.iter().map(|c| c.chance).sum::<f64>() / part.len() as f64,
            happened: part.iter().filter(|c| c.big).count() as f64 / part.len() as f64,
            count: part.len(),
        })
        .collect();
    BigMoveReport {
        horizon: h,
        threshold_pct: pct,
        happened: cases.iter().filter(|c| c.big).count() as f64 / n as f64,
        auc: ranked(|c| c.chance),
        usual_auc: ranked(|c| c.usual),
        gain,
        buckets,
        count: cases.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_move_is_measured_in_percent_both_ways() {
        assert!(is_big((1.051f64).ln(), 5.0));
        assert!(!is_big((1.049f64).ln(), 5.0));
        assert!(is_big((0.949f64).ln(), 5.0));
        assert!(!is_big((0.951f64).ln(), 5.0));
        assert_eq!(usual(0, 0), 0.5);
        assert!((usual(9, 98) - 0.1).abs() < 1e-12);
    }
}

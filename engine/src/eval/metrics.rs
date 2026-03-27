//! Scores with error margins.
//!
//! Coins move together and long horizons overlap, so rows are not independent. Every margin
//! here comes from resampling whole blocks of calendar days, not single rows.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::rng::Rng;

const REPEATS: usize = 2000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, TS)]
pub struct Score {
    /// Share of right answers, 0 to 1.
    pub accuracy: f64,
    /// 95% interval.
    pub low: f64,
    pub high: f64,
    #[ts(type = "number")]
    pub count: usize,
}

impl Score {
    /// Clearly better than a coin flip: the whole interval is above 50%.
    pub fn beats_coin_flip(&self) -> bool {
        self.low > 0.5
    }
}

/// Block length in days for a forecast horizon.
pub fn block_days(horizon: usize) -> usize {
    if horizon >= 14 { 2 * horizon } else { 30 }
}

/// Weighted mean of `value` over rows, with a 95% interval from resampled day blocks.
fn block_mean(rows: impl Iterator<Item = (u32, f64)>, block: usize) -> Score {
    let mut sum: Vec<f64> = vec![];
    let mut count: Vec<f64> = vec![];
    for (day, v) in rows {
        let g = day as usize / block;
        if g >= sum.len() {
            sum.resize(g + 1, 0.0);
            count.resize(g + 1, 0.0);
        }
        sum[g] += v;
        count[g] += 1.0;
    }
    let groups: Vec<(f64, f64)> =
        sum.into_iter().zip(count).filter(|(_, c)| *c > 0.0).collect();
    let total: f64 = groups.iter().map(|g| g.1).sum();
    let mean = groups.iter().map(|g| g.0).sum::<f64>() / total;
    if groups.len() < 3 {
        return Score { accuracy: mean, low: f64::NAN, high: f64::NAN, count: total as usize };
    }
    let mut rng = Rng::new(12345);
    let mut means: Vec<f64> = (0..REPEATS)
        .map(|_| {
            let (mut s, mut c) = (0.0, 0.0);
            for _ in 0..groups.len() {
                let g = groups[rng.below(groups.len())];
                s += g.0;
                c += g.1;
            }
            s / c
        })
        .collect();
    means.sort_unstable_by(f64::total_cmp);
    Score {
        accuracy: mean,
        low: means[REPEATS / 40],
        high: means[REPEATS - REPEATS / 40 - 1],
        count: total as usize,
    }
}

/// Hit rate of (day, hit) pairs.
pub fn hit_rate(rows: impl Iterator<Item = (u32, bool)>, block: usize) -> Score {
    block_mean(rows.map(|(d, hit)| (d, hit as u8 as f64)), block)
}

/// Average of any per-row number, with the same kind of margin. Used for loss differences.
pub fn average(rows: impl Iterator<Item = (u32, f64)>, block: usize) -> Score {
    block_mean(rows, block)
}

pub fn log_loss(p: f64, y: bool) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    if y { -p.ln() } else { -(1.0 - p).ln() }
}

/// How well scores rank "yes" above "no": 0.5 is a coin flip, 1.0 is perfect.
pub fn auc(scored: &[(f64, bool)]) -> f64 {
    let mut s = scored.to_vec();
    s.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let yes = s.iter().filter(|r| r.1).count() as f64;
    let no = s.len() as f64 - yes;
    let ranks: f64 = s.iter().enumerate().filter(|(_, r)| r.1).map(|(i, _)| i as f64 + 1.0).sum();
    (ranks - yes * (yes + 1.0) / 2.0) / (yes * no)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fair_coin_interval_covers_half() {
        let mut rng = Rng::new(77);
        let rows: Vec<(u32, bool)> =
            (0..9000).map(|i| (i / 6, rng.next_u32() % 2 == 0)).collect();
        let s = hit_rate(rows.into_iter(), 30);
        assert!(s.low < 0.5 && s.high > 0.5 && s.high - s.low < 0.05, "{s:?}");
        assert!(!s.beats_coin_flip());
    }

    #[test]
    fn copied_rows_do_not_shrink_the_margin() {
        let mut rng = Rng::new(5);
        let days: Vec<bool> = (0..1500).map(|_| rng.next_u32() % 2 == 0).collect();
        let once = hit_rate(days.iter().enumerate().map(|(d, h)| (d as u32, *h)), 30);
        let copied = hit_rate(
            days.iter().enumerate().flat_map(|(d, h)| std::iter::repeat_n((d as u32, *h), 12)),
            30,
        );
        assert!(((once.high - once.low) - (copied.high - copied.low)).abs() < 1e-9);
    }

    #[test]
    fn auc_knows_perfect_and_useless() {
        let good: Vec<(f64, bool)> = (0..100).map(|i| (i as f64, i >= 50)).collect();
        assert_eq!(auc(&good), 1.0);
        let flat: Vec<(f64, bool)> = (0..100).map(|i| (i as f64, i % 2 == 0)).collect();
        assert!((auc(&flat) - 0.5).abs() < 0.02);
    }
}

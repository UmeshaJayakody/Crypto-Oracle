//! The forecasting models.

pub mod logistic;
pub mod paths;
pub mod range;
pub mod trees;

use logistic::Logistic;
use trees::{Binner, Params, Trees};

pub fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// Yes/no model: a logistic regression and small boosted trees, averaged.
pub struct Direction {
    line: Logistic,
    binner: Binner,
    trees: Trees,
    /// Share of "yes" answers in the training rows.
    pub base_rate: f64,
}

/// Training rows picked out of the full table.
pub struct Training<'a> {
    /// Number of inputs per row.
    pub k: usize,
    /// Full table of inputs.
    pub x: &'a [f32],
    /// Which rows of the table to learn from.
    pub rows: &'a [u32],
    /// Answer for each picked row.
    pub y: &'a [u8],
    /// Calendar day of each picked row.
    pub day: &'a [u32],
    /// Number of calendar days, for sampling whole days.
    pub days: usize,
}

impl Direction {
    pub fn fit(t: &Training, params: &Params, seed: u32) -> Self {
        let line = Logistic::fit(t);
        let binner = Binner::fit(t);
        let trees = Trees::fit(&binner.table(t), t, params, seed);
        let base_rate = t.y.iter().map(|&v| v as f64).sum::<f64>() / t.y.len() as f64;
        Self { line, binner, trees, base_rate }
    }

    /// Log-odds from each of the two models.
    pub fn log_odds(&self, x: &[f32]) -> (f64, f64) {
        (self.line.log_odds(x), self.trees.log_odds(&self.binner.row(x)))
    }

    /// How much each input pushed the averaged forecast, in log-odds.
    pub fn pushes(&self, x: &[f32]) -> Vec<f64> {
        let trees = self.trees.pushes(&self.binner.row(x), x.len());
        self.line.pushes(x).iter().zip(trees).map(|(a, b)| (a + b) / 2.0).collect()
    }
}

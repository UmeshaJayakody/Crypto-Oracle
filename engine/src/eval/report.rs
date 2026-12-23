//! The full accuracy report behind `oracle backtest` and the Track record page.

use std::collections::BTreeMap;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::metrics::{Score, auc, average, block_days, hit_rate, log_loss};
use super::big_moves::{self, BIG_MOVES, BigMoveReport};
use super::range_test::{self, RangeReport};
use super::trades::{self as trade_test, PlanTest, Source, TradeTest};
use super::walk_forward::{
    Calibration, Pred, Setup, Target, calibrated, confidence_cut, most_confident, on_tested_coins,
    run,
};
use crate::features::Rows;
use crate::forecast::Confidence;
use crate::market::Market;
use crate::trades::Kind;
use crate::util::{day_label, year_of};

pub const HORIZONS: [usize; 5] = [1, 3, 7, 14, 30];

/// "Stronger than the middle coin" learns from every coin in `Market::load_wide` at these
/// horizons, because that tested better; at 14 and 30 days it did not.
pub const WIDE_STRENGTH: [usize; 3] = [1, 3, 7];

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct NamedScore {
    pub name: String,
    pub score: Score,
}

/// "When the model said 54%, how often was it right?"
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct Bucket {
    pub said: f64,
    pub happened: f64,
    #[ts(type = "number")]
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct YearScore {
    #[ts(type = "number")]
    pub year: i64,
    pub accuracy: f64,
    #[ts(type = "number")]
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct DirectionReport {
    #[ts(type = "number")]
    pub horizon: usize,
    /// "up" or "beat".
    pub target: String,
    pub all: Score,
    /// The most confident fifth of forecasts.
    pub confident: Score,
    /// The rest of the more confident half.
    pub lean: Score,
    /// The less confident half.
    pub unsure: Score,
    /// Each model alone.
    pub line: Score,
    pub trees: Score,
    /// What the old app's signals score on the same days.
    pub old_app: Vec<NamedScore>,
    pub auc: f64,
    /// Log-loss gain over always forecasting the base rate, before and after calibration.
    pub raw_skill: Score,
    pub skill: Score,
    pub buckets: Vec<Bucket>,
    pub years: Vec<YearScore>,
    /// Settings the live forecast uses, learned from these same past forecasts.
    pub scale: f64,
    pub lean_cut: f64,
    pub confident_cut: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct BacktestReport {
    pub made_at: String,
    /// Changes whenever the model changes, so saved reports are never mixed up.
    pub model: String,
    pub first_day: String,
    pub last_day: String,
    pub coins: Vec<String>,
    #[ts(type = "number")]
    pub rows: usize,
    pub direction: Vec<DirectionReport>,
    pub strength: Vec<DirectionReport>,
    pub range: Vec<RangeReport>,
    /// How many coins the 1 to 7-day strength model learned from (from model v2.3).
    #[serde(default)]
    #[ts(type = "number")]
    pub strength_coins: usize,
    /// The chance of a big move up or down (from model v2.3).
    #[serde(default)]
    pub big_moves: Vec<BigMoveReport>,
    /// Each kind of trade plan with its stop and target rule, after costs (from model v2.4).
    #[serde(default)]
    pub trades: Vec<TradeTest>,
    /// The passing kinds traded together, one plan per coin per day.
    #[serde(default)]
    pub plans: PlanTest,
}

impl BacktestReport {
    pub fn find(&self, target: Target, horizon: usize) -> Option<&DirectionReport> {
        let list = match target {
            Target::Up => &self.direction,
            Target::Beat => &self.strength,
        };
        list.iter().find(|r| r.horizon == horizon)
    }

    pub fn trade_test(&self, kind: Kind, horizon: usize, level: Confidence) -> Option<&TradeTest> {
        self.trades.iter().find(|t| t.kind == kind && t.horizon == horizon && t.level == level)
    }
}

fn buckets(preds: &[Pred], p: &[f64]) -> Vec<Bucket> {
    let mut order: Vec<usize> = (0..preds.len()).collect();
    order.sort_unstable_by(|&a, &b| p[a].total_cmp(&p[b]));
    order
        .chunks(preds.len().div_ceil(10).max(1))
        .map(|part| Bucket {
            said: part.iter().map(|&i| p[i]).sum::<f64>() / part.len() as f64,
            happened: part.iter().filter(|&&i| preds[i].y).count() as f64 / part.len() as f64,
            count: part.len(),
        })
        .collect()
}

pub fn summarize(m: &Market, preds: &[Pred], h: usize, target: Target) -> DirectionReport {
    let block = block_days(h);
    let hits = |keep: &dyn Fn(usize) -> bool, z: &dyn Fn(&Pred) -> f64| -> Score {
        hit_rate(
            preds
                .iter()
                .enumerate()
                .filter(|(i, _)| keep(*i))
                .map(|(_, p)| (p.day, (z(p) > 0.0) == p.y)),
            block,
        )
    };
    let everyone = |_: usize| true;
    let (half, fifth) = (most_confident(preds, 0.5), most_confident(preds, 0.2));
    let p = calibrated(preds, h);
    let skill = |prob: &dyn Fn(usize) -> f64| -> Score {
        average(
            preds
                .iter()
                .enumerate()
                .map(|(i, q)| (q.day, log_loss(q.base, q.y) - log_loss(prob(i), q.y))),
            block,
        )
    };

    let mut old_app = vec![];
    if target == Target::Up {
        let score = |call: &dyn Fn(&Pred) -> Option<bool>| {
            hit_rate(preds.iter().filter_map(|q| call(q).map(|c| (q.day, c == q.y))), block)
        };
        old_app.push(NamedScore {
            name: "Old app: recent trend continues".into(),
            score: score(&|q| {
                let c = &m.coins[q.coin as usize];
                let d = q.day as usize;
                Some(c.close[d] > c.close[d - 6])
            }),
        });
        old_app.push(NamedScore {
            name: "Old app: Fear & Greed".into(),
            score: score(&|q| {
                let v = m.fear_greed[q.day as usize];
                (!v.is_nan() && v != 50.0).then_some(v > 50.0)
            }),
        });
    }

    let mut years: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for q in preds {
        let year = year_of(m.day_number(q.day as usize));
        let y = years.entry(year).or_default();
        y.0 += ((q.z() > 0.0) == q.y) as usize;
        y.1 += 1;
    }

    let strengths: Vec<f64> = preds.iter().map(|q| q.z().abs()).collect();
    let past: Vec<(f64, bool)> = preds.iter().map(|q| (q.z(), q.y)).collect();
    DirectionReport {
        horizon: h,
        target: target.name().into(),
        all: hits(&everyone, &Pred::z),
        confident: hits(&|i| fifth[i], &Pred::z),
        lean: hits(&|i| half[i] && !fifth[i], &Pred::z),
        unsure: hits(&|i| !half[i], &Pred::z),
        line: hits(&everyone, &|q| q.z_line),
        trees: hits(&everyone, &|q| q.z_tree),
        old_app,
        auc: auc(&past),
        raw_skill: skill(&|i| crate::model::sigmoid(preds[i].z())),
        skill: skill(&|i| p[i]),
        buckets: buckets(preds, &p),
        years: years
            .into_iter()
            .map(|(year, (hit, count))| YearScore {
                year,
                accuracy: hit as f64 / count as f64,
                count,
            })
            .collect(),
        scale: Calibration::fit(&past).scale,
        lean_cut: confidence_cut(&strengths, 0.5),
        confident_cut: confidence_cut(&strengths, 0.2),
    }
}

/// The whole test. `wide` is the market of `Market::load_wide`, whose first coins are `m`'s.
pub fn backtest(m: &Market, rows: &Rows, wide: &Market, wide_rows: &Rows, model: &str) -> BacktestReport {
    let preds = |target: Target| -> Vec<Vec<Pred>> {
        HORIZONS
            .iter()
            .map(|&h| {
                if target == Target::Beat && WIDE_STRENGTH.contains(&h) {
                    on_tested_coins(run(wide, wide_rows, &Setup::new(h, target)), m, rows, h)
                } else {
                    run(m, rows, &Setup::new(h, target))
                }
            })
            .collect()
    };
    let (up, beat) = (preds(Target::Up), preds(Target::Beat));
    let test = |target: Target, all: &[Vec<Pred>]| -> Vec<DirectionReport> {
        HORIZONS.iter().zip(all).map(|(&h, p)| summarize(m, p, h, target)).collect()
    };
    // The trade test uses the same forecasts: next-day calls and "stronger than the middle coin".
    let mut sources = vec![Source { kind: Kind::NextDay, horizon: HORIZONS[0], preds: &up[0] }];
    sources.extend(HORIZONS.iter().zip(&beat).map(|(&h, p)| Source { kind: Kind::VsCoins, horizon: h, preds: p }));
    let (trades, plans) = trade_test::run(m, &sources);
    BacktestReport {
        made_at: crate::util::iso_ms(crate::util::now_ms()),
        model: model.into(),
        first_day: day_label(m.day_number(super::walk_forward::TEST_START)),
        last_day: day_label(m.day_number(m.days - 1)),
        coins: m.coins.iter().map(|c| c.symbol.clone()).collect(),
        rows: rows.len(),
        direction: test(Target::Up, &up),
        strength: test(Target::Beat, &beat),
        range: HORIZONS.par_iter().map(|&h| range_test::run(m, h)).collect(),
        strength_coins: wide.coins.len(),
        big_moves: BIG_MOVES.par_iter().map(|&(h, pct)| big_moves::run(m, h, pct)).collect(),
        trades,
        plans,
    }
}

fn line(name: &str, s: &Score) -> String {
    let mark = if s.beats_coin_flip() { "  better than a coin flip" } else { "" };
    format!(
        "  {name:<34} {:>5.1}%  [{:>4.1} - {:>4.1}]  n={}{mark}",
        100.0 * s.accuracy,
        100.0 * s.low,
        100.0 * s.high,
        s.count
    )
}

pub fn print(r: &BacktestReport) {
    println!("Tested {} to {} on {} coins, {} coin-days.", r.first_day, r.last_day, r.coins.len(), r.rows);
    println!("50% is a coin flip. Brackets show the 95% interval.\n");
    for (title, list) in
        [("UP OR DOWN", &r.direction), ("BEATS THE MEDIAN COIN", &r.strength)]
    {
        for d in list {
            println!("{title}, {} day{}", d.horizon, if d.horizon == 1 { "" } else { "s" });
            for o in &d.old_app {
                println!("{}", line(&o.name, &o.score));
            }
            println!("{}", line("Straight-line model", &d.line));
            println!("{}", line("Tree model", &d.trees));
            println!("{}", line("Both together", &d.all));
            println!("{}", line("  most confident fifth", &d.confident));
            println!("{}", line("  rest of the confident half", &d.lean));
            println!("{}", line("  unsure half", &d.unsure));
            println!(
                "  ranking {:.3} | log-loss gain over base rate: raw {:+.5}, calibrated {:+.5} [{:+.5} .. {:+.5}] | scale {:.2}\n",
                d.auc, d.raw_skill.accuracy, d.skill.accuracy, d.skill.low, d.skill.high, d.scale
            );
        }
    }
    println!("PRICE RANGE (80% range should hold 80% of the time, 50% range 50%)");
    for x in &r.range {
        println!(
            "  {:>2}d  80% range held {:.1}% (worst year {:.0}%, best {:.0}%)  50% range held {:.1}%  volatility R2 {:.2}  error vs whole history {:+.1}%, vs last 90 days {:+.1}%",
            x.horizon, 100.0 * x.held80, 100.0 * x.worst_year, 100.0 * x.best_year,
            100.0 * x.held50, x.volatility_r2, 100.0 * x.error_vs_history, 100.0 * x.error_vs_last90
        );
    }
    println!("\nBIG MOVES (chance of a move larger than the threshold, against the coin's usual share)");
    for b in &r.big_moves {
        let groups: Vec<String> = b
            .buckets
            .iter()
            .map(|g| format!("{:.0}%->{:.0}%", 100.0 * g.said, 100.0 * g.happened))
            .collect();
        println!(
            "  {:>2}d over {:.0}%: happened {:.1}%  ranking {:.3} (usual share {:.3})  log-loss gain {:+.4} [{:+.4} .. {:+.4}]  said->happened {}",
            b.horizon, b.threshold_pct, 100.0 * b.happened, b.auc, b.usual_auc,
            b.gain.accuracy, b.gain.low, b.gain.high, groups.join(" ")
        );
    }
    trade_test::print(&r.trades, &r.plans);
}

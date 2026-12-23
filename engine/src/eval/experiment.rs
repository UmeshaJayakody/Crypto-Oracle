//! Accuracy experiments. Each idea is tested against the current model on the same past
//! forecasts. It is kept only when the whole 95% margin of the error it saves is above zero.

use std::collections::HashMap;

use anyhow::{Result, bail};
use rayon::prelude::*;

use super::gate::{self, Experiment};
use super::metrics::{average, block_days, hit_rate, log_loss};
use super::big_moves::{self as big, BIG_MOVES};
use crate::data::signals;
use crate::features::tidy;
use super::range_test;
use super::report::HORIZONS;
use super::walk_forward::{BLOCK, Pred, Setup, TEST_START, Target, calibrated, on_tested_coins, run};
use crate::features::Rows;
use crate::market::Market;
use crate::store::Store;
use crate::util::{iso_ms, now_ms};

pub const NAMES: [&str; 10] = [
    "tree-seeds",
    "more-coins",
    "trend-rule",
    "hourly-volatility",
    "implied-volatility",
    "stablecoins",
    "stocks-dollar",
    "etf-flows",
    "more-coins-strength",
    "big-moves",
];

/// Forecasts with the probability each one gave.
struct Scored {
    preds: Vec<Pred>,
    p: Vec<f64>,
}

impl Scored {
    fn model(preds: Vec<Pred>, h: usize) -> Self {
        let p = calibrated(&preds, h);
        Self { preds, p }
    }
}

/// Scores `new` against `base` on the coin-days both have.
fn judge(name: &str, note: &str, target: Target, h: usize, base: &Scored, new: &Scored) -> Experiment {
    let index: HashMap<(u16, u32), usize> =
        new.preds.iter().enumerate().map(|(i, q)| ((q.coin, q.day), i)).collect();
    let (mut gains, mut hits_base, mut hits_new) = (vec![], vec![], vec![]);
    let (mut loss_base, mut loss_new) = (0.0, 0.0);
    for (i, q) in base.preds.iter().enumerate() {
        let Some(&j) = index.get(&(q.coin, q.day)) else { continue };
        debug_assert_eq!(q.y, new.preds[j].y, "both sides must forecast the same outcome");
        let (a, b) = (log_loss(base.p[i], q.y), log_loss(new.p[j], q.y));
        loss_base += a;
        loss_new += b;
        gains.push((q.day, a - b));
        hits_base.push((q.day, (base.p[i] > 0.5) == q.y));
        hits_new.push((q.day, (new.p[j] > 0.5) == q.y));
    }
    let n = gains.len();
    let block = block_days(h);
    let gain = average(gains.into_iter(), block);
    Experiment {
        run_at: iso_ms(now_ms()),
        name: name.into(),
        target: target.name().into(),
        horizon: h as i64,
        rows: n as i64,
        base_loss: loss_base / n as f64,
        new_loss: loss_new / n as f64,
        gain: gain.accuracy,
        gain_low: gain.low,
        gain_high: gain.high,
        base_accuracy: hit_rate(hits_base.into_iter(), block).accuracy,
        new_accuracy: hit_rate(hits_new.into_iter(), block).accuracy,
        passed: gain.low > 0.0,
        note: note.into(),
    }
}

/// The current model, for one target and horizon.
/// The model as the experiments compare it: learning from the coins of `m` only. (From v2.3 the
/// live strength model for 1 to 7 days also learns from the extra coins; an idea is still judged
/// with and without it, on the same setup.)
fn current(m: &Market, rows: &Rows, h: usize, target: Target) -> Vec<Pred> {
    run(m, rows, &Setup::new(h, target))
}

/// Three sets of trees with different random choices, averaged.
fn tree_seeds(m: &Market, rows: &Rows) -> Vec<Experiment> {
    let note = "Averages the trees of three runs with different random choices, to make them steadier.";
    let mut out = vec![];
    for target in [Target::Up, Target::Beat] {
        for h in HORIZONS {
            let base = current(m, rows, h, target);
            let mut sum: Vec<f64> = base.iter().map(|q| q.z_tree).collect();
            for seed in [1, 2] {
                let other = run(m, rows, &Setup { seed, ..Setup::new(h, target) });
                assert_eq!(other.len(), base.len());
                for (s, q) in sum.iter_mut().zip(&other) {
                    *s += q.z_tree;
                }
            }
            let mixed: Vec<Pred> =
                base.iter().zip(&sum).map(|(q, s)| Pred { z_tree: s / 3.0, ..*q }).collect();
            let e = judge("Average of 3 tree runs", note, target, h, &Scored::model(base, h), &Scored::model(mixed, h));
            eprintln!("  {} {h}d: gain {:+.5} [{:+.5} .. {:+.5}]", target.name(), e.gain, e.gain_low, e.gain_high);
            out.push(e);
        }
    }
    out
}

/// Trains on many more coins, including dead ones, and tests on the same 12 coins as now.
fn more_coins(m: &Market, rows: &Rows, wide: &Market) -> Vec<Experiment> {
    let ended = wide.coins.iter().filter(|c| c.last + 1 < wide.days).count();
    let note = format!(
        "Learns from {} coins instead of {}; {ended} of them stopped trading or collapsed. Tested on the \
         same 12 coins. Only up or down: \"stronger than the middle coin\" would change meaning.",
        wide.coins.len(),
        m.coins.len()
    );
    let name = format!("Learn from {} coins, dead ones too", wide.coins.len());
    let wide_rows = Rows::build(wide);
    let core = m.coins.len() as u16;
    HORIZONS
        .iter()
        .map(|&h| {
            let base = current(m, rows, h, Target::Up);
            let new: Vec<Pred> =
                current(wide, &wide_rows, h, Target::Up).into_iter().filter(|q| q.coin < core).collect();
            let e = judge(&name, &note, Target::Up, h, &Scored::model(base, h), &Scored::model(new, h));
            eprintln!("  up {h}d: gain {:+.5} [{:+.5} .. {:+.5}]", e.gain, e.gain_low, e.gain_high);
            e
        })
        .collect()
}

/// The old app's rule, "the price is above where it was 6 days ago, so it keeps going up",
/// turned into a probability from how often it was right before each test block.
fn trend_rule(m: &Market, rows: &Rows) -> Vec<Experiment> {
    let note = "The old app's rule: price above 6 days ago means up. Its chance is how often it was right \
                before each test block.";
    HORIZONS
        .iter()
        .map(|&h| {
            let base = current(m, rows, h, Target::Up);
            let rising = |q: &Pred| {
                let c = &m.coins[q.coin as usize];
                c.close[q.day as usize] > c.close[q.day as usize - 6]
            };
            let blocks = base.iter().map(|q| q.block as usize + 1).max().unwrap_or(0);
            // For each block: [rising][up] counts from forecasts settled before it started.
            let counts: Vec<[[f64; 2]; 2]> = (0..blocks)
                .map(|b| {
                    let start = TEST_START + b * BLOCK;
                    let mut k = [[1.0; 2]; 2];
                    for q in base.iter().filter(|q| q.day as usize + h < start) {
                        k[rising(q) as usize][q.y as usize] += 1.0;
                    }
                    k
                })
                .collect();
            let p: Vec<f64> = base
                .iter()
                .map(|q| {
                    let k = counts[q.block as usize][rising(q) as usize];
                    k[1] / (k[0] + k[1])
                })
                .collect();
            let rule = Scored { preds: base.clone(), p };
            let e = judge("Old app: recent trend continues", note, Target::Up, h, &Scored::model(base, h), &rule);
            eprintln!("  up {h}d: gain {:+.5} [{:+.5} .. {:+.5}]", e.gain, e.gain_low, e.gain_high);
            e
        })
        .collect()
}

/// The same market with the range measured from daily candles only, as before model v2.2.
pub fn without_hourly(m: &Market) -> Market {
    let mut out = m.clone();
    for c in &mut out.coins {
        c.range_var = c.gk.clone();
    }
    out
}

/// Volatility from the day's 24 hourly candles instead of the one daily candle, for the range.
fn hourly_volatility(m: &Market, hourly: &Market) -> Vec<Experiment> {
    let note = "Measures each day's volatility from its 24 hourly candles instead of the daily candle. \
                The error is the range penalty, and accuracy is how often the 80% range held.";
    HORIZONS
        .par_iter()
        .map(|&h| {
            let base = range_test::check(m, h);
            let new: HashMap<(usize, usize), range_test::Checked> =
                range_test::check(hourly, h).into_iter().map(|c| ((c.coin, c.day), c)).collect();
            let pairs: Vec<_> =
                base.iter().filter_map(|a| new.get(&(a.coin, a.day)).map(|b| (a, b))).collect();
            let n = pairs.len() as f64;
            let block = block_days(h);
            let gain = average(pairs.iter().map(|(a, b)| (a.day as u32, a.error - b.error)), block);
            let held = |f: fn(&(&range_test::Checked, &range_test::Checked)) -> bool| {
                pairs.iter().filter(|p| f(p)).count() as f64 / n
            };
            Experiment {
                run_at: iso_ms(now_ms()),
                name: "Volatility from hourly candles".into(),
                target: "range".into(),
                horizon: h as i64,
                rows: pairs.len() as i64,
                base_loss: pairs.iter().map(|p| p.0.error).sum::<f64>() / n,
                new_loss: pairs.iter().map(|p| p.1.error).sum::<f64>() / n,
                gain: gain.accuracy,
                gain_low: gain.low,
                gain_high: gain.high,
                base_accuracy: held(|p| p.0.held80),
                new_accuracy: held(|p| p.1.held80),
                passed: gain.low > 0.0,
                note: note.into(),
            }
        })
        .collect()
}

/// Runs one experiment and saves every result. `other` is the wider market "more-coins" needs.
pub fn run_named(
    store: &Store,
    name: &str,
    m: &Market,
    other: Option<&Market>,
) -> Result<Vec<Experiment>> {
    let rows = Rows::build(m);
    let results = match (name, other) {
        ("tree-seeds", _) => tree_seeds(m, &rows),
        ("more-coins", Some(wide)) => more_coins(m, &rows, wide),
        ("trend-rule", _) => trend_rule(m, &rows),
        ("hourly-volatility", _) => hourly_volatility(&without_hourly(m), m),
        ("implied-volatility", _) => implied_volatility(m),
        ("stablecoins", _) => new_inputs(
            "Stablecoin supply",
            "Adds the 7 and 30-day change in the total value of US-dollar stablecoins (DefiLlama), known a day late.",
            m,
            &rows,
            &[stablecoins_7d, stablecoins_30d],
        ),
        ("stocks-dollar", _) => new_inputs(
            "US stocks and the dollar",
            "Adds the S&P 500's last daily move, the Nasdaq's 5-day move and the dollar index's 20-day change \
             (FRED), each as late as it is published.",
            m,
            &rows,
            &[sp500_1d, nasdaq_5d, dollar_20d],
        ),
        ("etf-flows", _) => new_inputs(
            "Bitcoin ETF flows",
            "Adds the money that went into or out of US spot Bitcoin ETFs on the last trading day and over \
             the last 7 days (Farside, from January 2024).",
            m,
            &rows,
            &[etf_1d, etf_7d],
        ),
        ("more-coins-strength", Some(wide)) => more_coins_strength(m, &rows, wide),
        ("big-moves", _) => big_moves(m),
        _ => bail!("unknown experiment {name}; try one of: {}", NAMES.join(", ")),
    };
    for e in &results {
        gate::log(store, e)?;
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::random_market;

    #[test]
    fn an_idea_equal_to_the_model_saves_nothing() {
        let m = random_market(6, 1400, 4, 0.0);
        let rows = Rows::build(&m);
        let base = Scored::model(current(&m, &rows, 1, Target::Up), 1);
        let same = Scored { preds: base.preds.clone(), p: base.p.clone() };
        let e = judge("same", "", Target::Up, 1, &base, &same);
        assert!(e.rows > 0);
        assert_eq!(e.gain, 0.0);
        assert!(!e.passed);
    }

    #[test]
    fn a_better_idea_passes_and_a_worse_one_fails() {
        let m = random_market(6, 1400, 5, 0.0);
        let rows = Rows::build(&m);
        let base = Scored::model(current(&m, &rows, 1, Target::Up), 1);
        // Knowing the answer is better; being sure of the wrong answer is worse.
        let p = |good: bool| base.preds.iter().map(|q| if q.y == good { 0.7 } else { 0.3 }).collect();
        let better = Scored { preds: base.preds.clone(), p: p(true) };
        let worse = Scored { preds: base.preds.clone(), p: p(false) };
        assert!(judge("better", "", Target::Up, 1, &base, &better).passed);
        let w = judge("worse", "", Target::Up, 1, &base, &worse);
        assert!(!w.passed && w.gain_high < 0.0);
    }
}

/// How the method does on coins it was never tested on, many of them dead. Not an idea for the
/// gate: a check that the 12 surviving coins do not flatter the published results.
pub fn other_coins(m: &Market, wide: &Market) -> Vec<String> {
    use super::walk_forward::most_confident;
    let core = m.coins.len();
    let rows = Rows::build(wide);
    let mut out = vec![];
    for h in HORIZONS {
        let preds = run(wide, &rows, &Setup::new(h, Target::Up));
        let fifth = most_confident(&preds, 0.2);
        let block = block_days(h);
        let pick = |dead: bool, only_confident: bool| {
            hit_rate(
                preds
                    .iter()
                    .zip(&fifth)
                    .filter(|(q, f)| {
                        let c = &wide.coins[q.coin as usize];
                        q.coin as usize >= core && (c.last + 1 < wide.days) == dead && (**f || !only_confident)
                    })
                    .map(|(q, _)| (q.day, (q.z() > 0.0) == q.y)),
                block,
            )
        };
        let ranges: Vec<_> = range_test::check(wide, h).into_iter().filter(|c| c.coin >= core).collect();
        let held = |dead: bool| {
            let v: Vec<_> =
                ranges.iter().filter(|c| (wide.coins[c.coin].last + 1 < wide.days) == dead).collect();
            (v.iter().filter(|c| c.held80).count() as f64 / v.len() as f64, v.len())
        };
        for dead in [true, false] {
            let (all, sure, (range, n)) = (pick(dead, false), pick(dead, true), held(dead));
            out.push(format!(
                "{:>2}d {:<6} up/down {:.1}% [{:.1}-{:.1}] n={}  confident {:.1}% [{:.1}-{:.1}] n={}  80% range held {:.1}% n={n}",
                h,
                if dead { "dead" } else { "alive" },
                100.0 * all.accuracy, 100.0 * all.low, 100.0 * all.high, all.count,
                100.0 * sure.accuracy, 100.0 * sure.low, 100.0 * sure.high, sure.count,
                100.0 * range
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Outside signals. Each one uses only values published before the forecast is made.
// ---------------------------------------------------------------------------

/// One extra input, the same for every coin on a day.
type Extra = fn(&Market, usize) -> f64;

/// Percent change of a signal over `span` days, ending `lag` days before day `d`.
fn change(m: &Market, name: &str, d: usize, lag: usize, span: usize, stale: usize) -> f64 {
    100.0 * (m.signal(name, d, lag, stale) / m.signal(name, d, lag + span, stale)).ln()
}

fn stablecoins_7d(m: &Market, d: usize) -> f64 {
    change(m, signals::STABLECOINS, d, 1, 7, 3)
}
fn stablecoins_30d(m: &Market, d: usize) -> f64 {
    change(m, signals::STABLECOINS, d, 1, 30, 3)
}
/// FRED posts a US close the next day, after the crypto close: so the day before is used.
fn sp500_1d(m: &Market, d: usize) -> f64 {
    change(m, signals::SP500, d, 1, 1, 4)
}
fn nasdaq_5d(m: &Market, d: usize) -> f64 {
    change(m, signals::NASDAQ, d, 1, 5, 4)
}
/// The dollar index is published weekly, so it is used 10 days late.
fn dollar_20d(m: &Market, d: usize) -> f64 {
    change(m, signals::DOLLAR, d, 10, 20, 7)
}
/// Flows are posted after the US close, so the last 7 days up to yesterday, in billions.
fn etf_7d(m: &Market, d: usize) -> f64 {
    let Some(v) = m.signals.get(signals::ETF_FLOWS) else { return f64::NAN };
    let known: Vec<f64> = (1..=7).filter(|&i| d >= i).map(|i| v[d - i]).filter(|x| !x.is_nan()).collect();
    if known.is_empty() { f64::NAN } else { known.iter().sum::<f64>() / 1000.0 }
}
fn etf_1d(m: &Market, d: usize) -> f64 {
    m.signal(signals::ETF_FLOWS, d, 1, 3) / 1000.0
}

/// The same rows with extra inputs added at the end.
fn with_extra(rows: &Rows, m: &Market, extra: &[Extra]) -> Rows {
    let k = rows.k + extra.len();
    let mut x = Vec::with_capacity(rows.len() * k);
    for i in 0..rows.len() {
        x.extend_from_slice(rows.row(i));
        let d = rows.day[i] as usize;
        x.extend(extra.iter().map(|f| tidy(f(m, d))));
    }
    Rows { k, coin: rows.coin.clone(), day: rows.day.clone(), x }
}

/// New inputs for the direction models, tested for both targets at every horizon.
fn new_inputs(name: &str, note: &str, m: &Market, rows: &Rows, extra: &[Extra]) -> Vec<Experiment> {
    let more = with_extra(rows, m, extra);
    let mut out = vec![];
    for target in [Target::Up, Target::Beat] {
        for h in HORIZONS {
            let base = Scored::model(current(m, rows, h, target), h);
            let new = Scored::model(run(m, &more, &Setup::new(h, target)), h);
            let e = judge(name, note, target, h, &base, &new);
            eprintln!("  {} {h}d: gain {:+.5} [{:+.5} .. {:+.5}]", target.name(), e.gain, e.gain_low, e.gain_high);
            out.push(e);
        }
    }
    out
}

/// Implied volatility from Bitcoin options as an input to the range.
fn implied_volatility(m: &Market) -> Vec<Experiment> {
    let mut before = m.clone();
    before.signals.remove(signals::DVOL_BTC);
    let note = "Adds how much more or less Bitcoin options traders expect prices to move than they did last \
                month (Deribit's DVOL, from March 2021). Error is the range penalty; accuracy is how often the \
                80% range held.";
    compare_ranges("Implied volatility from options", note, &before, m)
}

/// Range penalty of two markets' ranges on the same coin-days.
fn compare_ranges(name: &str, note: &str, before: &Market, after: &Market) -> Vec<Experiment> {
    HORIZONS
        .par_iter()
        .map(|&h| {
            let base = range_test::check(before, h);
            let new: HashMap<(usize, usize), range_test::Checked> =
                range_test::check(after, h).into_iter().map(|c| ((c.coin, c.day), c)).collect();
            let pairs: Vec<_> =
                base.iter().filter_map(|a| new.get(&(a.coin, a.day)).map(|b| (a, b))).collect();
            let n = pairs.len() as f64;
            let gain = average(pairs.iter().map(|(a, b)| (a.day as u32, a.error - b.error)), block_days(h));
            Experiment {
                run_at: iso_ms(now_ms()),
                name: name.into(),
                target: "range".into(),
                horizon: h as i64,
                rows: pairs.len() as i64,
                base_loss: pairs.iter().map(|p| p.0.error).sum::<f64>() / n,
                new_loss: pairs.iter().map(|p| p.1.error).sum::<f64>() / n,
                gain: gain.accuracy,
                gain_low: gain.low,
                gain_high: gain.high,
                base_accuracy: pairs.iter().filter(|p| p.0.held80).count() as f64 / n,
                new_accuracy: pairs.iter().filter(|p| p.1.held80).count() as f64 / n,
                passed: gain.low > 0.0,
                note: note.into(),
            }
        })
        .collect()
}

/// "Stronger than the middle coin" learned from 53 coins, scored on the same 12 with the same answers.
fn more_coins_strength(m: &Market, rows: &Rows, wide: &Market) -> Vec<Experiment> {
    let note = format!(
        "Learns which coins tend to beat the others from {} coins instead of {}, many of them dead. \
         Scored on the same 12 coins and the same answers as now.",
        wide.coins.len(),
        m.coins.len()
    );
    let wide_rows = Rows::build(wide);
    HORIZONS
        .iter()
        .map(|&h| {
            let base = current(m, rows, h, Target::Beat);
            let new = on_tested_coins(current(wide, &wide_rows, h, Target::Beat), m, rows, h);
            let e = judge(
                &format!("Stronger coin learned from {} coins", wide.coins.len()),
                &note,
                Target::Beat,
                h,
                &Scored::model(base, h),
                &Scored::model(new, h),
            );
            eprintln!("  beat {h}d: gain {:+.5} [{:+.5} .. {:+.5}]", e.gain, e.gain_low, e.gain_high);
            e
        })
        .collect()
}

/// Big moves: the range model's chance of a move larger than a threshold, against the coin's
/// usual share of such moves. Accuracy here is the ranking score (AUC): 50% is no skill.
fn big_moves(m: &Market) -> Vec<Experiment> {
    BIG_MOVES
        .par_iter()
        .map(|&(h, pct)| {
            let cases = big::check(m, h, pct);
            let r = big::run(m, h, pct);
            let n = cases.len() as f64;
            Experiment {
                run_at: iso_ms(now_ms()),
                name: format!("Chance of a move over {pct}% in {h} day{}", if h == 1 { "" } else { "s" }),
                target: "big".into(),
                horizon: h as i64,
                rows: cases.len() as i64,
                base_loss: cases.iter().map(|c| log_loss(c.usual, c.big)).sum::<f64>() / n,
                new_loss: cases.iter().map(|c| log_loss(c.chance, c.big)).sum::<f64>() / n,
                gain: r.gain.accuracy,
                gain_low: r.gain.low,
                gain_high: r.gain.high,
                base_accuracy: r.usual_auc,
                new_accuracy: r.auc,
                passed: r.beats_usual(),
                note: "A new forecast: the chance of a big move up or down, from the price range model, \
                       compared with how often the coin usually makes such moves. Accuracy here is the \
                       ranking score (50% is no skill)."
                    .into(),
            }
        })
        .collect()
}

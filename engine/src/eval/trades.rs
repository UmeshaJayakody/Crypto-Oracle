//! The test of trade plans on past data. Every signal of the walk-forward test is traded with each
//! stop and target rule, after fees, slippage and funding. Each kind of trade keeps the rule that
//! did best from 2020 to 2023; the trades from 2024 on, which played no part in that choice, then
//! decide whether the kind gets trade levels on the site.

use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::metrics::{Score, average, block_days, hit_rate};
use super::walk_forward::{BLOCK, Pred, TEST_START, most_confident};
use crate::forecast::Confidence;
use crate::market::Market;
use crate::model::range::{self, Horizon, cases};
use crate::trades::{Exit, Kind, Outcome, RULES, Rule, Side, levels, walk};
use crate::util::civil;

/// 2024-01-01. Rules are chosen on trades that started before it; later trades decide the verdict.
pub const FRESH_START_DAY: i64 = 19_723;
/// A kind needs this many trades from 2024 on before it can pass.
const MIN_FRESH: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Made money after costs from 2024 on, with the whole 95% margin above zero.
    Proven,
    /// Made money after costs on average, but the margin reaches below zero: it could be luck.
    SmallEdge,
    /// Lost money after costs, or too few trades to tell. The site shows no trade levels.
    NotWorth,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct TradeYear {
    #[ts(type = "number")]
    pub year: i64,
    #[ts(type = "number")]
    pub trades: usize,
    /// Share of trades that made money after costs.
    pub win: f64,
    /// Average net result per trade, as a fraction of the position.
    pub net: f64,
    /// Average R per trade.
    pub r: f64,
}

/// Trades that closed in one month, taken one at a time per coin as a trader would: no new trade
/// on a coin while its last one is still open.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct TradeMonth {
    /// "2024-01"
    pub month: String,
    #[ts(type = "number")]
    pub trades: usize,
    #[ts(type = "number")]
    pub wins: usize,
    /// Average net result per trade.
    pub net: f64,
    /// Sum of R: the month's change in percent for an account risking 1% on each trade.
    pub r_sum: f64,
}

/// One kind of trade, for example "next-day call, strong", with its chosen rule.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct TradeTest {
    pub kind: Kind,
    #[ts(type = "number")]
    pub horizon: usize,
    pub level: Confidence,
    pub rule: String,
    /// Stop and target distances in units of the volatility forecast.
    pub stop_sigma: f64,
    pub target_sigma: Option<f64>,
    /// Average R per trade from 2020 to 2023, the years the rule was chosen on.
    pub early_r: Option<Score>,
    /// Average R per trade from 2024 on. This decides the verdict.
    pub fresh_r: Option<Score>,
    /// Average net result per trade from 2024 on, as a fraction of the position.
    pub fresh_net: Option<Score>,
    /// Share of trades from 2024 on that made money after costs.
    pub fresh_win: Option<Score>,
    #[ts(type = "number")]
    pub fresh_trades: usize,
    /// How the trades from 2024 on ended.
    pub target_first: f64,
    pub stop_first: f64,
    pub ended: f64,
    /// Average distance to the stop from 2024 on, as a fraction of the entry.
    pub stop_distance: f64,
    pub verdict: Verdict,
    pub years: Vec<TradeYear>,
    pub months: Vec<TradeMonth>,
}

/// The trade plans together, chosen the way the site chooses them: one open plan per coin at a time.
/// The kinds were picked by their results from 2024 on, so these results flatter a little.
#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
pub struct PlanTest {
    pub fresh_r: Option<Score>,
    pub fresh_net: Option<Score>,
    pub fresh_win: Option<Score>,
    #[ts(type = "number")]
    pub fresh_trades: usize,
    pub months: Vec<TradeMonth>,
}

/// The walk-forward forecasts of one target and horizon.
pub struct Source<'a> {
    pub kind: Kind,
    pub horizon: usize,
    pub preds: &'a [Pred],
}

#[derive(Clone, Copy, Debug)]
struct Done {
    coin: usize,
    /// Calendar index of the entry.
    day: usize,
    side: Side,
    outcome: Outcome,
    stop_distance: f64,
}

/// A score only when it has an answer, so the saved report never holds NaN.
fn known(s: Score) -> Option<Score> {
    [s.accuracy, s.low, s.high].iter().all(|v| v.is_finite()).then_some(s)
}

pub fn run(m: &Market, sources: &[Source]) -> (Vec<TradeTest>, PlanTest) {
    let fresh_start = (FRESH_START_DAY - m.day_number(0)).max(0) as usize;
    let tested: Vec<(TradeTest, Vec<Done>)> =
        sources.par_iter().map(|s| test_source(m, s, fresh_start)).collect::<Vec<_>>().into_iter().flatten().collect();
    let plans = combine(m, &tested, fresh_start);
    (tested.into_iter().map(|t| t.0).collect(), plans)
}

fn test_source(m: &Market, s: &Source, fresh_start: usize) -> Vec<(TradeTest, Vec<Done>)> {
    let h = s.horizon;
    let half = most_confident(s.preds, 0.5);
    let fifth = most_confident(s.preds, 0.2);
    // The volatility forecast for each block learns only from days settled before it.
    let all = cases(m, h);
    let blocks = s.preds.iter().map(|p| p.block).max().map_or(0, |b| b as usize + 1);
    let models: Vec<Horizon> =
        (0..blocks).into_par_iter().map(|b| Horizon::fit(&all, h, TEST_START + b * BLOCK)).collect();
    let mut lists: [Vec<(usize, usize, Side, f64)>; 2] = [vec![], vec![]];
    for (i, p) in s.preds.iter().enumerate() {
        let level = if fifth[i] {
            1
        } else if half[i] {
            0
        } else {
            continue;
        };
        let (coin, day) = (p.coin as usize, p.day as usize);
        let Some(x) = range::inputs(m, &m.coins[coin], day) else { continue };
        let sigma = models[p.block as usize].sigma(&x);
        let side = if p.z() > 0.0 { Side::Long } else { Side::Short };
        lists[level].push((coin, day, side, sigma));
    }
    let early = |done: &[Done]| -> f64 {
        let s = average(done.iter().filter(|t| t.day < fresh_start).map(|t| (t.day as u32, t.outcome.r)), block_days(h));
        if s.accuracy.is_finite() { s.accuracy } else { f64::NEG_INFINITY }
    };
    [Confidence::Lean, Confidence::Clear]
        .into_iter()
        .zip(lists)
        .map(|(level, list)| {
            let (rule, done) = RULES
                .iter()
                .map(|&rule| (rule, trade_all(m, h, &list, rule)))
                .max_by(|a, b| early(&a.1).total_cmp(&early(&b.1)))
                .expect("there is at least one rule");
            (summary(m, s.kind, h, level, rule, &done, fresh_start), done)
        })
        .collect()
}

fn trade_all(m: &Market, h: usize, list: &[(usize, usize, Side, f64)], rule: Rule) -> Vec<Done> {
    list.iter()
        .filter_map(|&(coin, day, side, sigma)| {
            let c = &m.coins[coin];
            let entry = c.close[day];
            let lv = levels(entry, side, sigma, rule);
            let outcome = walk(c, day, h, side, entry, lv, m.days - 1)?;
            Some(Done { coin, day, side, outcome, stop_distance: (1.0 - lv.stop / entry).abs() })
        })
        .collect()
}

fn summary(
    m: &Market,
    kind: Kind,
    h: usize,
    level: Confidence,
    rule: Rule,
    done: &[Done],
    fresh_start: usize,
) -> TradeTest {
    let block = block_days(h);
    let fresh: Vec<&Done> = done.iter().filter(|t| t.day >= fresh_start).collect();
    let n = fresh.len().max(1) as f64;
    let share = |how: Exit| fresh.iter().filter(|t| t.outcome.how == how).count() as f64 / n;
    let fresh_r = known(average(fresh.iter().map(|t| (t.day as u32, t.outcome.r)), block));
    let verdict = match fresh_r {
        Some(r) if fresh.len() >= MIN_FRESH && r.accuracy > 0.0 => {
            if r.low > 0.0 { Verdict::Proven } else { Verdict::SmallEdge }
        }
        _ => Verdict::NotWorth,
    };
    TradeTest {
        kind,
        horizon: h,
        level,
        rule: rule.name.into(),
        stop_sigma: rule.stop,
        target_sigma: rule.target,
        early_r: known(average(done.iter().filter(|t| t.day < fresh_start).map(|t| (t.day as u32, t.outcome.r)), block)),
        fresh_r,
        fresh_net: known(average(fresh.iter().map(|t| (t.day as u32, t.outcome.net)), block)),
        fresh_win: known(hit_rate(fresh.iter().map(|t| (t.day as u32, t.outcome.net > 0.0)), block)),
        fresh_trades: fresh.len(),
        target_first: share(Exit::Target),
        stop_first: share(Exit::Stop),
        ended: share(Exit::End),
        stop_distance: fresh.iter().map(|t| t.stop_distance).sum::<f64>() / n,
        verdict,
        years: years(m, done),
        months: months(m, one_at_a_time(done.iter())),
    }
}

/// Keeps a trade only if the coin's previous kept trade had closed by its entry, the way someone
/// following the plans would trade: one position per coin at a time.
fn one_at_a_time<'a>(done: impl Iterator<Item = &'a Done>) -> Vec<&'a Done> {
    let mut list: Vec<&Done> = done.collect();
    list.sort_by_key(|t| (t.day, t.coin));
    let mut free_from: HashMap<usize, usize> = HashMap::new();
    list.into_iter()
        .filter(|t| {
            let free = free_from.get(&t.coin).is_none_or(|&d| t.day >= d);
            if free {
                free_from.insert(t.coin, t.outcome.day);
            }
            free
        })
        .collect()
}

fn years(m: &Market, done: &[Done]) -> Vec<TradeYear> {
    let mut by: BTreeMap<i64, Vec<&Done>> = BTreeMap::new();
    for t in done {
        by.entry(civil(m.day_number(t.outcome.day)).0).or_default().push(t);
    }
    by.into_iter()
        .map(|(year, list)| {
            let n = list.len() as f64;
            TradeYear {
                year,
                trades: list.len(),
                win: list.iter().filter(|t| t.outcome.net > 0.0).count() as f64 / n,
                net: list.iter().map(|t| t.outcome.net).sum::<f64>() / n,
                r: list.iter().map(|t| t.outcome.r).sum::<f64>() / n,
            }
        })
        .collect()
}

fn months(m: &Market, done: Vec<&Done>) -> Vec<TradeMonth> {
    let mut by: BTreeMap<(i64, i64), Vec<&Done>> = BTreeMap::new();
    for t in done {
        let (y, mo, _) = civil(m.day_number(t.outcome.day));
        by.entry((y, mo)).or_default().push(t);
    }
    by.into_iter()
        .map(|((y, mo), list)| TradeMonth {
            month: format!("{y:04}-{mo:02}"),
            trades: list.len(),
            wins: list.iter().filter(|t| t.outcome.net > 0.0).count(),
            net: list.iter().map(|t| t.outcome.net).sum::<f64>() / list.len() as f64,
            r_sum: list.iter().map(|t| t.outcome.r).sum(),
        })
        .collect()
}

/// The passing kinds traded together as the site gives them: on each day the best passing signal
/// of a coin, and no new plan for a coin while its last one is open.
fn combine(m: &Market, tested: &[(TradeTest, Vec<Done>)], fresh_start: usize) -> PlanTest {
    let mut by_day: HashMap<(usize, usize), Vec<(f64, &Done)>> = HashMap::new();
    for (test, done) in tested.iter().filter(|t| t.0.verdict != Verdict::NotWorth) {
        let score = test.fresh_r.map_or(f64::NEG_INFINITY, |r| r.accuracy);
        for t in done {
            by_day.entry((t.coin, t.day)).or_default().push((score, t));
        }
    }
    let best: Vec<&Done> = by_day
        .into_values()
        .filter(|list| list.iter().all(|(_, t)| t.side == list[0].1.side))
        .filter_map(|list| list.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1))
        .collect();
    let chosen = one_at_a_time(best.into_iter());
    let fresh: Vec<&Done> = chosen.iter().copied().filter(|t| t.day >= fresh_start).collect();
    let block = block_days(1);
    PlanTest {
        fresh_r: known(average(fresh.iter().map(|t| (t.day as u32, t.outcome.r)), block)),
        fresh_net: known(average(fresh.iter().map(|t| (t.day as u32, t.outcome.net)), block)),
        fresh_win: known(hit_rate(fresh.iter().map(|t| (t.day as u32, t.outcome.net > 0.0)), block)),
        fresh_trades: fresh.len(),
        months: months(m, chosen),
    }
}

/// One line per kind for `oracle backtest`.
pub fn print(tests: &[TradeTest], plans: &PlanTest) {
    let pct = |s: Option<Score>| {
        s.map_or("   n/a".to_string(), |s| format!("{:+.3}% [{:+.3} .. {:+.3}]", 100.0 * s.accuracy, 100.0 * s.low, 100.0 * s.high))
    };
    let r = |s: Option<Score>| s.map_or("  n/a".to_string(), |s| format!("{:+.3}R [{:+.3} .. {:+.3}]", s.accuracy, s.low, s.high));
    println!("\nTRADE PLANS (after 0.14% fees and slippage per trade plus funding; rule chosen on 2020-2023, judged on 2024 on)");
    for t in tests {
        println!(
            "  {:<36} rule {}  2020-23 {}  2024+ {} trades: {}  net {}  won {:.1}%  target/stop/end {:.0}/{:.0}/{:.0}%  {:?}",
            crate::trades::kind_label(t.kind, t.horizon, t.level),
            t.rule,
            r(t.early_r),
            t.fresh_trades,
            r(t.fresh_r),
            pct(t.fresh_net),
            100.0 * t.fresh_win.map_or(f64::NAN, |s| s.accuracy),
            100.0 * t.target_first,
            100.0 * t.stop_first,
            100.0 * t.ended,
            t.verdict
        );
    }
    let worst = plans.months.iter().map(|m| m.r_sum).fold(f64::INFINITY, f64::min);
    println!(
        "  All plans together, 2024+: {} trades, {}, net {}; worst month {:+.1}% at 1% risk per trade",
        plans.fresh_trades,
        r(plans.fresh_r),
        pct(plans.fresh_net),
        if worst.is_finite() { worst } else { 0.0 }
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::walk_forward::{Setup, Target, run as walk_forward};
    use crate::features::Rows;
    use crate::testing::random_market;

    #[test]
    fn one_trade_per_coin_at_a_time() {
        let o = |day| Outcome { day, price: 1.0, how: Exit::End, gross: 0.0, funding: 0.0, net: 0.0, r: 0.0 };
        let t = |coin, day, exit| Done { coin, day, side: Side::Long, outcome: o(exit), stop_distance: 0.1 };
        let list = [t(0, 10, 17), t(0, 11, 18), t(1, 11, 12), t(0, 17, 20), t(1, 12, 13)];
        let kept: Vec<(usize, usize)> = one_at_a_time(list.iter()).iter().map(|d| (d.coin, d.day)).collect();
        assert_eq!(kept, vec![(0, 10), (1, 11), (1, 12), (0, 17)]);
    }

    /// With no pattern in the prices, trading the signals loses about the costs.
    #[test]
    fn random_signals_lose_about_the_costs() {
        let m = random_market(6, 1700, 31, 0.0);
        let rows = Rows::build(&m);
        let preds = walk_forward(&m, &rows, &Setup::new(1, Target::Up));
        assert!(!preds.is_empty());
        let fresh_start = m.days - 400;
        let done: Vec<Done> = trade_all(
            &m,
            1,
            &preds.iter().map(|p| (p.coin as usize, p.day as usize, if p.z() > 0.0 { Side::Long } else { Side::Short }, 0.03)).collect::<Vec<_>>(),
            RULES[0],
        );
        let avg = done.iter().map(|t| t.outcome.net).sum::<f64>() / done.len() as f64;
        let costs = crate::trades::COSTS;
        assert!(avg < 0.0 && avg > -3.0 * costs, "average {avg}");
        let t = summary(&m, Kind::NextDay, 1, Confidence::Clear, RULES[0], &done, fresh_start);
        assert_eq!(t.verdict, Verdict::NotWorth);
    }

    /// The volatility forecast and the confidence level of a trade use only earlier days.
    #[test]
    fn a_trade_is_planned_with_earlier_days_only() {
        let m = random_market(5, 1500, 17, 0.2);
        let rows = Rows::build(&m);
        let preds = walk_forward(&m, &rows, &Setup::new(1, Target::Up));
        let source = Source { kind: Kind::NextDay, horizon: 1, preds: &preds };
        let full = test_source(&m, &source, m.days - 300);
        // Change everything after day 1200: trades that started and ended before it must not move.
        let mut later = m.clone();
        for c in &mut later.coins {
            for d in 1200..later.days {
                for v in [&mut c.open, &mut c.high, &mut c.low, &mut c.close] {
                    v[d] *= 1.5;
                }
            }
            c.derive();
        }
        let early_preds: Vec<Pred> = preds.iter().copied().filter(|p| (p.day as usize) + 1 < 1200).collect();
        let a = Source { kind: Kind::NextDay, horizon: 1, preds: &early_preds };
        let first = test_source(&m, &a, m.days - 300);
        let second = test_source(&later, &a, m.days - 300);
        for ((_, x), (_, y)) in first.iter().zip(&second) {
            assert_eq!(x.len(), y.len());
            for (p, q) in x.iter().zip(y) {
                assert_eq!((p.day, p.outcome.how), (q.day, q.outcome.how));
                assert!((p.outcome.net - q.outcome.net).abs() < 1e-12);
            }
        }
        assert!(!full.is_empty());
    }
}

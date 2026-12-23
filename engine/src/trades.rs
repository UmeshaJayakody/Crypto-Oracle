//! Trade plans: an entry, a stop-loss and a target for signals whose kind made money in tests
//! after costs, and the result of every signal once it ends.
//!
//! The same rules run in the test on past data (`eval::trades`) and on live signals, so a live
//! trade is judged exactly as the tested ones were. Saved signals and results can never be edited.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::coins::CORE;
use crate::eval::big_moves::is_big;
use crate::eval::report::BacktestReport;
use crate::eval::trades::Verdict;
use crate::forecast::{CoinForecast, Confidence, Engine, MODEL};
use crate::market::{Coin, Market};
use crate::service::ForecastSet;
use crate::store::Store;
use crate::util::{day_label, last_closed_day, month_start, next_month_start, now_ms, week_start};

/// Futures taker fee and an allowance for slippage, each paid on entry and again on exit.
pub const FEE: f64 = 0.0005;
pub const SLIPPAGE: f64 = 0.0002;
pub const COSTS: f64 = 2.0 * (FEE + SLIPPAGE);
/// Binance futures charge funding every 8 hours.
const FUNDINGS_PER_DAY: f64 = 3.0;
/// Closed trades shown on the Signals page.
const RECENT_DAYS: i64 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Long,
    Short,
}

impl Side {
    pub fn sign(self) -> f64 {
        match self {
            Side::Long => 1.0,
            Side::Short => -1.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Long => "long",
            Side::Short => "short",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        [Side::Long, Side::Short].into_iter().find(|v| v.name() == s)
    }
}

/// Where a signal comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The next-day up or down call.
    NextDay,
    /// Stronger or weaker than the middle coin over the horizon.
    VsCoins,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::NextDay => "next-day",
            Kind::VsCoins => "vs-coins",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        [Kind::NextDay, Kind::VsCoins].into_iter().find(|v| v.name() == s)
    }
}

/// How a trade ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Exit {
    Target,
    Stop,
    /// Neither level was reached: closed at the last day's close.
    End,
}

impl Exit {
    fn name(self) -> &'static str {
        match self {
            Exit::Target => "target",
            Exit::Stop => "stop",
            Exit::End => "end",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        [Exit::Target, Exit::Stop, Exit::End].into_iter().find(|v| v.name() == s)
    }
}

fn level_name(c: Confidence) -> &'static str {
    match c {
        Confidence::None => "none",
        Confidence::Lean => "lean",
        Confidence::Clear => "clear",
    }
}

fn level_from_name(s: &str) -> Option<Confidence> {
    [Confidence::Lean, Confidence::Clear].into_iter().find(|&c| level_name(c) == s)
}

/// "Next-day call, strong" or "7-day vs other coins, moderate".
pub fn kind_label(kind: Kind, horizon: usize, level: Confidence) -> String {
    let what = match kind {
        Kind::NextDay => "Next-day call".to_string(),
        Kind::VsCoins => format!("{horizon}-day vs other coins"),
    };
    let how = if level == Confidence::Clear { "strong" } else { "moderate" };
    format!("{what}, {how}")
}

/// Stop and target distances, in units of the volatility forecast for the holding period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub name: &'static str,
    pub stop: f64,
    pub target: Option<f64>,
}

/// The rules every kind of trade is tested with. Each kind keeps the one that did best before 2024.
pub const RULES: [Rule; 3] = [
    Rule { name: "A", stop: 1.0, target: Some(1.5) },
    Rule { name: "B", stop: 1.5, target: Some(2.0) },
    Rule { name: "C", stop: 2.0, target: None },
];

pub fn rule(name: &str) -> Option<Rule> {
    RULES.iter().copied().find(|r| r.name == name)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub stop: f64,
    pub target: Option<f64>,
}

/// Stop and target prices for a trade entered at `entry`, with `sigma` the volatility forecast
/// for the whole holding period as a log return.
pub fn levels(entry: f64, side: Side, sigma: f64, rule: Rule) -> Levels {
    let s = side.sign();
    Levels {
        stop: entry * (-s * rule.stop * sigma).exp(),
        target: rule.target.map(|k| entry * (s * k * sigma).exp()),
    }
}

/// What happened to one trade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// Calendar index of the day the trade closed.
    pub day: usize,
    pub price: f64,
    pub how: Exit,
    /// Price change in the trade's favour, before costs, as a fraction of the entry.
    pub gross: f64,
    /// Funding received (positive) or paid (negative), as a fraction of the position.
    pub funding: f64,
    /// After fees, slippage and funding.
    pub net: f64,
    /// The net result in units of the loss planned at the stop, costs included ("R").
    /// Risking 1% of an account per trade, the account changes by `r` percent.
    pub r: f64,
}

/// Follows a trade opened at the close of calendar day `at` through the daily candles for up to
/// `h` days. Days after `last` have not closed yet, so None means the trade is still open.
///
/// Daily candles do not show what came first within a day, so the rules lean against the trade:
/// a day that touched both the stop and the target counts as stopped out, a day that opened past
/// the stop fills at its open, and a target is never filled better than its own price.
pub fn walk(c: &Coin, at: usize, h: usize, side: Side, entry: f64, lv: Levels, last: usize) -> Option<Outcome> {
    let s = side.sign();
    let mut paid = 0.0; // funding rates summed over the days held, positive when longs pay
    for d in at + 1..=at + h {
        if d > last || d > c.last {
            return None;
        }
        let (open, high, low, close) = (c.open[d], c.high[d], c.low[d], c.close[d]);
        if ![open, high, low, close].iter().all(|v| v.is_finite()) {
            return None;
        }
        let rate = if c.funding[d].is_finite() { c.funding[d] / 1e4 * FUNDINGS_PER_DAY } else { 0.0 };
        let (worst, best) = match side {
            Side::Long => (low, high),
            Side::Short => (high, low),
        };
        let past_stop = |p: f64| s * (p - lv.stop) <= 0.0;
        let exit = if past_stop(open) {
            Some((Exit::Stop, open))
        } else if past_stop(worst) {
            Some((Exit::Stop, lv.stop))
        } else if let Some(t) = lv.target.filter(|&t| s * (best - t) >= 0.0) {
            Some((Exit::Target, t))
        } else if d == at + h {
            Some((Exit::End, close))
        } else {
            None
        };
        match exit {
            Some((how, price)) => {
                // A trade closed during the day paid about half that day's funding.
                paid += rate * if how == Exit::End { 1.0 } else { 0.5 };
                return Some(finish(d, price, how, entry, s, -s * paid, lv.stop));
            }
            None => paid += rate,
        }
    }
    None
}

fn finish(day: usize, price: f64, how: Exit, entry: f64, s: f64, funding: f64, stop: f64) -> Outcome {
    let gross = s * (price / entry - 1.0);
    let net = gross - COSTS + funding;
    let risk = (1.0 - stop / entry).abs() + COSTS;
    Outcome { day, price, how, gross, funding, net, r: net / risk }
}

// ---------------------------------------------------------------------------
// Today's signals
// ---------------------------------------------------------------------------

/// One signal of today's forecasts, with the trade it stands for.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct TradeSignal {
    pub coin_id: String,
    pub name: String,
    pub ticker: String,
    pub pair: String,
    pub kind: Kind,
    #[ts(type = "number")]
    pub horizon: usize,
    pub level: Confidence,
    pub side: Side,
    /// Chance of a higher close (next-day call) or of beating the middle coin.
    pub chance: f64,
    /// The daily close the forecast used, which is the entry.
    pub entry: f64,
    /// The day of that close, and the day whose close ends the trade (UTC).
    pub made_for: String,
    pub ends: String,
    /// The tested rule for this kind of trade, and the prices it gives.
    pub rule: String,
    pub stop: f64,
    pub target: Option<f64>,
    /// Volatility forecast for the holding period, as a log return.
    pub sigma: f64,
    /// What the test on past data said about this kind of trade.
    pub verdict: Verdict,
    /// Whether this is the coin's trade plan: its kind made money in tests, and it did best of
    /// the coin's signals.
    pub plan: bool,
    /// Why a passing signal is not the plan, or a warning that goes with the plan.
    pub note: Option<String>,
}

impl TradeSignal {
    pub fn in_currency(mut self, rate: f64) -> Self {
        self.entry *= rate;
        self.stop *= rate;
        self.target = self.target.map(|t| t * rate);
        self
    }
}

/// Every signal of today's forecasts that the test could judge, with at most one trade plan per
/// coin. A coin whose last plan is still open (`open`: pair to the day it was made) gets no new
/// one, as in the test: one position per coin at a time.
pub fn today(
    engine: &Engine,
    forecasts: &[CoinForecast],
    report: &BacktestReport,
    open: &HashMap<String, i64>,
) -> Vec<TradeSignal> {
    let as_of = engine.as_of_day();
    let mut out = vec![];
    for f in forecasts {
        let calls =
            std::iter::once((Kind::NextDay, &f.direction)).chain(f.strength.iter().map(|c| (Kind::VsCoins, c)));
        let mut mine: Vec<TradeSignal> = vec![];
        for (kind, call) in calls {
            if call.confidence == Confidence::None {
                continue;
            }
            let Some(test) = report.trade_test(kind, call.horizon, call.confidence) else { continue };
            let Some(rule) = rule(&test.rule) else { continue };
            let Some(sigma) = engine.sigma(&f.pair, call.horizon) else { continue };
            let side = if call.chance > 0.5 { Side::Long } else { Side::Short };
            let lv = levels(f.price, side, sigma, rule);
            mine.push(TradeSignal {
                coin_id: f.coin_id.clone(),
                name: f.name.clone(),
                ticker: f.ticker.clone(),
                pair: f.pair.clone(),
                kind,
                horizon: call.horizon,
                level: call.confidence,
                side,
                chance: call.chance,
                entry: f.price,
                made_for: day_label(as_of),
                ends: day_label(as_of + call.horizon as i64),
                rule: rule.name.into(),
                stop: lv.stop,
                target: lv.target,
                sigma,
                verdict: test.verdict,
                plan: false,
                note: None,
            });
        }
        // A plan made today is today's own plan: the app can work the same day out again.
        if let Some(since) = blocking_plan(open, &f.pair, as_of) {
            let note = format!("The trade plan from {} is still open, so there is no new plan today.", day_label(since));
            for s in mine.iter_mut().filter(|s| s.verdict != Verdict::NotWorth) {
                s.note = Some(note.clone());
            }
            out.extend(mine);
            continue;
        }
        choose(&mut mine, report);
        if let Some(p) = mine.iter_mut().find(|s| s.plan)
            && f.big_moves.iter().any(|b| b.horizon == 1 && b.chance >= 1.3 * b.usual)
        {
            p.note = Some(
                "A big move is more likely than usual: a smaller position keeps the money at risk the same.".into(),
            );
        }
        out.extend(mine);
    }
    out
}

/// Marks the coin's trade plan: the passing signal with the best tested result. Passing signals
/// that point opposite ways cancel out, so the coin gets no plan.
fn choose(mine: &mut [TradeSignal], report: &BacktestReport) {
    let tested = |s: &TradeSignal| {
        report
            .trade_test(s.kind, s.horizon, s.level)
            .and_then(|t| t.fresh_r)
            .map_or(f64::NEG_INFINITY, |r| r.accuracy)
    };
    let passing: Vec<usize> = (0..mine.len()).filter(|&i| mine[i].verdict != Verdict::NotWorth).collect();
    let Some(&first) = passing.first() else { return };
    if passing.iter().any(|&i| mine[i].side != mine[first].side) {
        for &i in &passing {
            mine[i].note = Some("Other signals for this coin point the other way, so there is no plan today.".into());
        }
        return;
    }
    let best = passing.iter().copied().max_by(|&a, &b| tested(&mine[a]).total_cmp(&tested(&mine[b]))).unwrap_or(first);
    for &i in &passing {
        if i == best {
            mine[i].plan = true;
        } else {
            mine[i].note = Some("Another signal for this coin did better in tests, so that one is the plan.".into());
        }
    }
}

// ---------------------------------------------------------------------------
// Saving and judging
// ---------------------------------------------------------------------------

/// Saves today's signals. A signal saved earlier is left untouched.
pub fn record(store: &Store, as_of_day: i64, signals: &[TradeSignal]) -> Result<usize> {
    let mut conn = store.lock();
    let tx = conn.transaction()?;
    let mut saved = 0;
    {
        let mut q = tx.prepare_cached(
            "INSERT OR IGNORE INTO trade_signals
             (symbol,made_day,kind,horizon,level,side,model,rule,chance,sigma,entry,stop,target,plan,made_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        )?;
        for s in signals {
            saved += q.execute(params![
                s.pair,
                as_of_day,
                s.kind.name(),
                s.horizon as i64,
                level_name(s.level),
                s.side.name(),
                MODEL,
                s.rule,
                s.chance,
                s.sigma,
                s.entry,
                s.stop,
                s.target,
                s.plan,
                now_ms()
            ])?;
        }
    }
    tx.commit()?;
    Ok(saved)
}

/// Coins with a trade plan that has not ended yet: pair to the day the plan was made.
/// The day of an open plan made before `as_of`, which keeps a coin from getting a new plan.
fn blocking_plan(open: &HashMap<String, i64>, pair: &str, as_of: i64) -> Option<i64> {
    open.get(pair).copied().filter(|&since| since < as_of)
}

pub fn open_plans(store: &Store) -> Result<HashMap<String, i64>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(
        "SELECT s.symbol,MIN(s.made_day) FROM trade_signals s LEFT JOIN trade_results r ON r.signal_id=s.id
         WHERE s.plan=1 AND r.signal_id IS NULL GROUP BY s.symbol",
    )?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Judges every saved signal whose stop, target or last day has been reached.
pub fn settle(store: &Store, m: &Market) -> Result<usize> {
    struct Open {
        id: i64,
        symbol: String,
        day: i64,
        horizon: i64,
        side: String,
        entry: f64,
        stop: f64,
        target: Option<f64>,
    }
    let open: Vec<Open> = {
        let conn = store.lock();
        let mut q = conn.prepare_cached(
            "SELECT s.id,s.symbol,s.made_day,s.horizon,s.side,s.entry,s.stop,s.target
             FROM trade_signals s LEFT JOIN trade_results r ON r.signal_id=s.id
             WHERE r.signal_id IS NULL",
        )?;
        let rows = q.query_map([], |r| {
            Ok(Open {
                id: r.get(0)?,
                symbol: r.get(1)?,
                day: r.get(2)?,
                horizon: r.get(3)?,
                side: r.get(4)?,
                entry: r.get(5)?,
                stop: r.get(6)?,
                target: r.get(7)?,
            })
        })?;
        rows.collect::<Result<_, _>>()?
    };
    let coin: HashMap<&str, usize> = m.coins.iter().enumerate().map(|(i, c)| (c.symbol.as_str(), i)).collect();
    let mut done = 0;
    for t in open {
        let (Some(&ci), Some(side)) = (coin.get(t.symbol.as_str()), Side::from_name(&t.side)) else { continue };
        let Ok(at) = usize::try_from(t.day - m.day_number(0)) else { continue };
        let lv = Levels { stop: t.stop, target: t.target };
        let Some(o) = walk(&m.coins[ci], at, t.horizon as usize, side, t.entry, lv, m.days - 1) else { continue };
        done += store.lock().execute(
            "INSERT OR IGNORE INTO trade_results VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![t.id, m.day_number(o.day), o.price, o.how.name(), o.gross, o.funding, o.net, o.r, now_ms()],
        )?;
    }
    Ok(done)
}

// ---------------------------------------------------------------------------
// Lists and reports
// ---------------------------------------------------------------------------

/// A saved signal and, once it ended, its result.
#[derive(Clone, Debug, Serialize, TS)]
pub struct TradeRow {
    #[ts(type = "number")]
    pub id: i64,
    pub coin_id: String,
    pub name: String,
    pub ticker: String,
    pub kind: Kind,
    #[ts(type = "number")]
    pub horizon: usize,
    pub level: Confidence,
    pub side: Side,
    pub rule: String,
    pub chance: f64,
    pub made_for: String,
    pub ends: String,
    pub entry: f64,
    pub stop: f64,
    pub target: Option<f64>,
    /// Whether it was shown as a trade plan.
    pub plan: bool,
    pub result: Option<TradeResult>,
    #[serde(skip)]
    #[ts(skip)]
    made_day: i64,
    #[serde(skip)]
    #[ts(skip)]
    closed_day: Option<i64>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct TradeResult {
    /// The day the trade closed (UTC).
    pub closed: String,
    pub price: f64,
    pub how: Exit,
    /// As fractions of the position: price move, funding, and the net after all costs.
    pub gross: f64,
    pub funding: f64,
    pub net: f64,
    /// The net in units of the loss planned at the stop.
    pub r: f64,
}

impl TradeRow {
    fn in_currency(mut self, rate: f64) -> Self {
        self.entry *= rate;
        self.stop *= rate;
        self.target = self.target.map(|t| t * rate);
        if let Some(r) = &mut self.result {
            r.price *= rate;
        }
        self
    }
}

fn rows(store: &Store) -> Result<Vec<TradeRow>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(
        "SELECT s.id,s.symbol,s.made_day,s.kind,s.horizon,s.level,s.side,s.rule,s.chance,s.entry,
                s.stop,s.target,s.plan,r.exit_day,r.exit_price,r.how,r.gross,r.funding,r.net,r.r
         FROM trade_signals s LEFT JOIN trade_results r ON r.signal_id=s.id ORDER BY s.made_day,s.id",
    )?;
    let found = q.query_map([], |r| {
        let symbol: String = r.get(1)?;
        let day: i64 = r.get(2)?;
        let horizon: i64 = r.get(4)?;
        let def = CORE.iter().find(|c| c.pair == symbol);
        let closed: Option<i64> = r.get(13)?;
        let how: Option<String> = r.get(15)?;
        let result = match (closed, how.as_deref().and_then(Exit::from_name)) {
            (Some(closed), Some(how)) => Some(TradeResult {
                closed: day_label(closed),
                price: r.get(14)?,
                how,
                gross: r.get(16)?,
                funding: r.get(17)?,
                net: r.get(18)?,
                r: r.get(19)?,
            }),
            _ => None,
        };
        let kind: String = r.get(3)?;
        let level: String = r.get(5)?;
        let side: String = r.get(6)?;
        Ok((
            Kind::from_name(&kind),
            level_from_name(&level),
            Side::from_name(&side),
            TradeRow {
                id: r.get(0)?,
                coin_id: def.map_or(symbol.clone(), |d| d.id.into()),
                name: def.map_or(symbol.clone(), |d| d.name.into()),
                ticker: def.map_or(symbol.clone(), |d| d.ticker.into()),
                kind: Kind::NextDay,
                horizon: horizon as usize,
                level: Confidence::Lean,
                side: Side::Long,
                rule: r.get(7)?,
                chance: r.get(8)?,
                made_for: day_label(day),
                ends: day_label(day + horizon),
                entry: r.get(9)?,
                stop: r.get(10)?,
                target: r.get(11)?,
                plan: r.get(12)?,
                result,
                made_day: day,
                closed_day: closed,
            },
        ))
    })?;
    let mut out = vec![];
    for row in found {
        // A row from a newer version of the program, with names this one does not know, is skipped.
        if let (Some(kind), Some(level), Some(side), row) = row? {
            out.push(TradeRow { kind, level, side, ..row });
        }
    }
    Ok(out)
}

/// Results added up.
#[derive(Clone, Debug, Default, Serialize, TS)]
pub struct Totals {
    #[ts(type = "number")]
    pub trades: usize,
    /// Trades that made money after costs.
    #[ts(type = "number")]
    pub wins: usize,
    #[ts(type = "number")]
    pub target: usize,
    #[ts(type = "number")]
    pub stop: usize,
    #[ts(type = "number")]
    pub ended: usize,
    /// Net result per trade, summed and averaged, as fractions of the position.
    pub net_sum: f64,
    pub net_average: f64,
    /// Sum of R: an account risking 1% on each trade would have changed by this many percent.
    pub r_sum: f64,
}

fn totals<'a>(rows: impl Iterator<Item = &'a TradeRow>) -> Totals {
    let mut t = Totals::default();
    for r in rows.filter_map(|row| row.result.as_ref()) {
        t.trades += 1;
        t.wins += (r.net > 0.0) as usize;
        match r.how {
            Exit::Target => t.target += 1,
            Exit::Stop => t.stop += 1,
            Exit::End => t.ended += 1,
        }
        t.net_sum += r.net;
        t.r_sum += r.r;
    }
    t.net_average = if t.trades > 0 { t.net_sum / t.trades as f64 } else { 0.0 };
    t
}

/// Everything the Signals page shows.
#[derive(Clone, Debug, Serialize, TS)]
pub struct SignalBoard {
    pub currency: String,
    /// The close today's signals come from (UTC).
    pub as_of: Option<String>,
    pub today: Vec<TradeSignal>,
    /// Trade plans still running, oldest first.
    pub open: Vec<TradeRow>,
    /// Trade plans closed in the last two weeks, newest first.
    pub closed: Vec<TradeRow>,
    /// Trade plans closed this week (Monday to Sunday, UTC).
    pub week: Totals,
    /// The first day with saved signals.
    pub first_day: Option<String>,
}

pub fn board(store: &Store, set: Option<&ForecastSet>, currency: &str, rate: f64) -> Result<SignalBoard> {
    let all = rows(store)?;
    let today = last_closed_day() + 1;
    let monday = week_start(today);
    let mut closed: Vec<TradeRow> = all
        .iter()
        .filter(|r| r.plan && r.closed_day.is_some_and(|d| d > today - RECENT_DAYS))
        .cloned()
        .collect();
    closed.sort_by_key(|r| std::cmp::Reverse((r.closed_day, r.id)));
    Ok(SignalBoard {
        currency: currency.into(),
        as_of: set.map(|s| s.as_of.clone()),
        today: set.map_or(vec![], |s| s.signals.iter().map(|x| x.clone().in_currency(rate)).collect()),
        open: all.iter().filter(|r| r.plan && r.result.is_none()).cloned().map(|r| r.in_currency(rate)).collect(),
        week: totals(all.iter().filter(|r| r.plan && r.closed_day.is_some_and(|d| d >= monday))),
        closed: closed.into_iter().map(|r| r.in_currency(rate)).collect(),
        first_day: all.first().map(|r| day_label(r.made_day)),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Week,
    Month,
}

impl Period {
    /// First and last day of the period that holds `day`.
    pub fn bounds(self, day: i64) -> (i64, i64) {
        match self {
            Period::Week => (week_start(day), week_start(day) + 6),
            Period::Month => (month_start(day), next_month_start(day) - 1),
        }
    }
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Group {
    pub name: String,
    pub totals: Totals,
}

#[derive(Clone, Debug, Default, Serialize, TS)]
pub struct PeriodCalls {
    /// Next-day up or down calls whose day closed in the period, and how many were right.
    #[ts(type = "number")]
    pub settled: usize,
    #[ts(type = "number")]
    pub right: usize,
}

#[derive(Clone, Debug, Default, Serialize, TS)]
pub struct PeriodBig {
    #[ts(type = "number")]
    pub horizon: usize,
    pub threshold_pct: f64,
    #[ts(type = "number")]
    pub settled: usize,
    #[ts(type = "number")]
    pub happened: usize,
    /// Average chance those forecasts gave.
    pub said: f64,
}

/// A week or a month of signals and their results.
#[derive(Clone, Debug, Serialize, TS)]
pub struct SignalReport {
    /// "week" or "month".
    pub period: String,
    pub from: String,
    pub to: String,
    /// A day in the period before and after, for moving through reports. No next period in the
    /// future.
    pub previous: String,
    pub next: Option<String>,
    pub currency: String,
    pub first_day: Option<String>,
    /// Signals and trade plans given in the period.
    #[ts(type = "number")]
    pub signals_given: usize,
    #[ts(type = "number")]
    pub plans_given: usize,
    /// Plans given in the period that are still running.
    #[ts(type = "number")]
    pub still_open: usize,
    /// Trade plans that closed in the period.
    pub plans: Totals,
    /// Signals without a plan that closed in the period, judged by the same rules.
    pub others: Totals,
    pub by_kind: Vec<Group>,
    pub by_coin: Vec<Group>,
    /// The closed trade plans, oldest first.
    pub closed: Vec<TradeRow>,
    pub calls: PeriodCalls,
    pub big_moves: Vec<PeriodBig>,
    /// Days of the period (up to the last closed day) with and without saved forecasts.
    #[ts(type = "number")]
    pub days_recorded: usize,
    #[ts(type = "number")]
    pub days_missed: usize,
}

pub fn report(store: &Store, period: Period, day: i64, currency: &str, rate: f64) -> Result<SignalReport> {
    let (from, to) = period.bounds(day);
    let all = rows(store)?;
    let inside = |d: i64| d >= from && d <= to;
    let closed: Vec<&TradeRow> = all.iter().filter(|r| r.closed_day.is_some_and(inside)).collect();
    let plans: Vec<&TradeRow> = closed.iter().copied().filter(|r| r.plan).collect();
    let group = |key: &dyn Fn(&TradeRow) -> String| -> Vec<Group> {
        let mut map: BTreeMap<String, Vec<&TradeRow>> = BTreeMap::new();
        for r in &plans {
            map.entry(key(r)).or_default().push(r);
        }
        let mut out: Vec<Group> =
            map.into_iter().map(|(name, list)| Group { name, totals: totals(list.into_iter()) }).collect();
        out.sort_by(|a, b| b.totals.r_sum.total_cmp(&a.totals.r_sum));
        out
    };
    let given: Vec<&TradeRow> = all.iter().filter(|r| inside(r.made_day)).collect();
    let last = last_closed_day();
    let today = last + 1;

    let (calls, big_moves, recorded) = {
        let conn = store.lock();
        let mut calls = PeriodCalls::default();
        let mut q = conn.prepare_cached(
            "SELECT f.call,o.went_up FROM forecasts f JOIN outcomes o ON o.forecast_id=f.id
             WHERE f.horizon=1 AND f.as_of_day+1 BETWEEN ?1 AND ?2",
        )?;
        let found = q.query_map(params![from, to], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<bool>>(1)?)))?;
        for row in found {
            let (call, up) = row?;
            let said_up = match call.as_deref() {
                Some("up" | "lean up") => true,
                Some("down" | "lean down") => false,
                _ => continue,
            };
            if let Some(up) = up {
                calls.settled += 1;
                calls.right += (up == said_up) as usize;
            }
        }
        let mut big: Vec<PeriodBig> = crate::eval::big_moves::BIG_MOVES
            .iter()
            .map(|&(horizon, threshold_pct)| PeriodBig { horizon, threshold_pct, ..Default::default() })
            .collect();
        let mut q = conn.prepare_cached(
            "SELECT f.horizon,b.threshold_pct,b.chance,f.price,o.close
             FROM big_forecasts b JOIN forecasts f ON f.id=b.forecast_id JOIN outcomes o ON o.forecast_id=f.id
             WHERE f.as_of_day+f.horizon BETWEEN ?1 AND ?2",
        )?;
        let found = q.query_map(params![from, to], |r| {
            Ok((r.get::<_, i64>(0)? as usize, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, f64>(4)?))
        })?;
        for row in found {
            let (h, pct, chance, price, close) = row?;
            if let Some(line) = big.iter_mut().find(|l| l.horizon == h && l.threshold_pct == pct) {
                line.settled += 1;
                line.happened += is_big((close / price).ln(), pct) as usize;
                line.said += chance;
            }
        }
        for l in &mut big {
            l.said /= l.settled.max(1) as f64;
        }
        let first: Option<i64> = conn.query_row("SELECT MIN(as_of_day) FROM forecasts", [], |r| r.get(0))?;
        let start = first.map_or(i64::MAX, |f| f.max(from));
        let end = to.min(last);
        let recorded: i64 = conn.query_row(
            "SELECT COUNT(DISTINCT as_of_day) FROM forecasts WHERE as_of_day BETWEEN ?1 AND ?2",
            params![start, end],
            |r| r.get(0),
        )?;
        let days = if end >= start { (end - start + 1) as usize } else { 0 };
        (calls, big, (recorded as usize, days))
    };

    let next_from = to + 1;
    Ok(SignalReport {
        period: match period {
            Period::Week => "week",
            Period::Month => "month",
        }
        .into(),
        from: day_label(from),
        to: day_label(to),
        previous: day_label(from - 1),
        next: (next_from <= today).then(|| day_label(next_from)),
        currency: currency.into(),
        first_day: all.first().map(|r| day_label(r.made_day)),
        signals_given: given.len(),
        plans_given: given.iter().filter(|r| r.plan).count(),
        still_open: given.iter().filter(|r| r.plan && r.result.is_none()).count(),
        plans: totals(plans.iter().copied()),
        others: totals(closed.iter().copied().filter(|r| !r.plan)),
        by_kind: group(&|r| kind_label(r.kind, r.horizon, r.level)),
        by_coin: group(&|r| r.name.clone()),
        closed: plans.iter().map(|r| (*r).clone().in_currency(rate)).collect(),
        calls,
        big_moves,
        days_recorded: recorded.0,
        days_missed: recorded.1.saturating_sub(recorded.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::random_market;

    /// A coin with hand-made candles: (open, high, low, close) for days 1, 2, ...
    fn coin(days: &[(f64, f64, f64, f64)]) -> Coin {
        let mut m = random_market(1, days.len() + 1, 1, 0.0);
        let mut c = m.coins.remove(0);
        c.first = 0;
        c.last = days.len();
        c.close[0] = 100.0;
        for (i, &(o, h, l, cl)) in days.iter().enumerate() {
            c.open[i + 1] = o;
            c.high[i + 1] = h;
            c.low[i + 1] = l;
            c.close[i + 1] = cl;
        }
        c.funding.fill(f64::NAN);
        c
    }

    const LV: Levels = Levels { stop: 95.0, target: Some(110.0) };
    const SHORT: Levels = Levels { stop: 105.0, target: Some(90.0) };

    #[test]
    fn a_long_trade_reaches_its_target() {
        let c = coin(&[(100.0, 104.0, 97.0, 103.0), (103.0, 111.0, 101.0, 109.0)]);
        let o = walk(&c, 0, 3, Side::Long, 100.0, LV, 2).unwrap();
        assert_eq!((o.day, o.how, o.price), (2, Exit::Target, 110.0));
        assert!((o.gross - 0.10).abs() < 1e-12);
        assert!((o.net - (0.10 - COSTS)).abs() < 1e-12);
        assert!((o.r - (0.10 - COSTS) / (0.05 + COSTS)).abs() < 1e-12);
    }

    #[test]
    fn a_day_that_touches_both_levels_counts_as_stopped_out() {
        let c = coin(&[(100.0, 112.0, 94.0, 105.0)]);
        let o = walk(&c, 0, 3, Side::Long, 100.0, LV, 1).unwrap();
        assert_eq!((o.how, o.price), (Exit::Stop, 95.0));
        assert!((o.r - -1.0).abs() < 1e-12, "a stop costs one R: {}", o.r);
    }

    #[test]
    fn a_gap_past_the_stop_fills_at_the_open() {
        let c = coin(&[(92.0, 93.0, 90.0, 91.0)]);
        let o = walk(&c, 0, 3, Side::Long, 100.0, LV, 1).unwrap();
        assert_eq!((o.how, o.price), (Exit::Stop, 92.0));
        assert!(o.r < -1.0);
    }

    #[test]
    fn a_trade_without_a_level_ends_at_the_last_close_and_waits_until_then() {
        let c = coin(&[(100.0, 102.0, 98.0, 101.0), (101.0, 103.0, 99.0, 102.0), (102.0, 104.0, 100.0, 97.0)]);
        // Day 3 has not closed yet: still open.
        assert_eq!(walk(&c, 0, 3, Side::Long, 100.0, LV, 2), None);
        let o = walk(&c, 0, 3, Side::Long, 100.0, LV, 3).unwrap();
        assert_eq!((o.day, o.how, o.price), (3, Exit::End, 97.0));
        assert!((o.gross - -0.03).abs() < 1e-12);
    }

    #[test]
    fn short_trades_mirror_long_ones() {
        let c = coin(&[(100.0, 101.0, 89.0, 90.5)]);
        let o = walk(&c, 0, 3, Side::Short, 100.0, SHORT, 1).unwrap();
        assert_eq!((o.how, o.price), (Exit::Target, 90.0));
        assert!((o.gross - 0.10).abs() < 1e-12);
        let c = coin(&[(100.0, 106.0, 89.0, 100.0)]);
        assert_eq!(walk(&c, 0, 3, Side::Short, 100.0, SHORT, 1).unwrap().how, Exit::Stop);
        let lv = levels(100.0, Side::Short, 0.04, RULES[0]);
        assert!(lv.stop > 100.0 && lv.target.unwrap() < 100.0);
    }

    #[test]
    fn longs_pay_funding_and_shorts_receive_it() {
        let mut c = coin(&[(100.0, 101.0, 99.0, 100.0), (100.0, 101.0, 99.0, 100.0)]);
        c.funding[1] = 1.0; // one hundredth of a percent per payment, three payments a day
        c.funding[2] = 1.0;
        let long = walk(&c, 0, 2, Side::Long, 100.0, LV, 2).unwrap();
        assert!((long.funding - -0.0006).abs() < 1e-12, "{}", long.funding);
        assert!((long.net - (-COSTS - 0.0006)).abs() < 1e-12);
        let short = walk(&c, 0, 2, Side::Short, 100.0, SHORT, 2).unwrap();
        assert!((short.funding - 0.0006).abs() < 1e-12);
    }

    #[test]
    fn saved_signals_are_judged_once_and_never_changed() {
        let m = random_market(3, 120, 5, 0.0);
        let store = Store::in_memory().unwrap();
        let at = 100usize;
        let c = &m.coins[0];
        let signal = TradeSignal {
            coin_id: "x".into(),
            name: "x".into(),
            ticker: "X".into(),
            pair: c.symbol.clone(),
            kind: Kind::VsCoins,
            horizon: 7,
            level: Confidence::Clear,
            side: Side::Long,
            chance: 0.6,
            entry: c.close[at],
            made_for: String::new(),
            ends: String::new(),
            rule: "C".into(),
            stop: c.close[at] * 0.5,
            target: None,
            sigma: 0.1,
            verdict: Verdict::SmallEdge,
            plan: true,
            note: None,
        };
        assert_eq!(record(&store, m.day_number(at), std::slice::from_ref(&signal)).unwrap(), 1);
        assert_eq!(record(&store, m.day_number(at), &[signal]).unwrap(), 0);
        // The market ends at index 119, so the 7-day trade has ended at its last close.
        assert_eq!(settle(&store, &m).unwrap(), 1);
        assert_eq!(settle(&store, &m).unwrap(), 0);
        let row = &rows(&store).unwrap()[0];
        let r = row.result.as_ref().unwrap();
        assert_eq!((r.how, r.price), (Exit::End, c.close[at + 7]));
        let conn = store.lock();
        assert!(conn.execute("UPDATE trade_signals SET stop=1", []).is_err());
        assert!(conn.execute("DELETE FROM trade_signals", []).is_err());
        assert!(conn.execute("UPDATE trade_results SET net=1", []).is_err());
        assert!(conn.execute("DELETE FROM trade_results", []).is_err());
    }

    #[test]
    fn periods_cover_whole_weeks_and_months() {
        let day = crate::util::parse_day("2026-12-23").unwrap();
        let (from, to) = Period::Week.bounds(day);
        assert_eq!((day_label(from), day_label(to)), ("2026-12-21".into(), "2026-12-27".into()));
        let (from, to) = Period::Month.bounds(day);
        assert_eq!((day_label(from), day_label(to)), ("2026-12-01".into(), "2026-12-31".into()));
    }

    #[test]
    fn only_an_earlier_open_plan_blocks_a_new_one() {
        let open = HashMap::from([("BTCUSDT".to_string(), 100)]);
        assert_eq!(blocking_plan(&open, "BTCUSDT", 101), Some(100));
        // Worked out again on the day it was made, it is still that day's plan.
        assert_eq!(blocking_plan(&open, "BTCUSDT", 100), None);
        assert_eq!(blocking_plan(&open, "ETHUSDT", 101), None);
    }
}

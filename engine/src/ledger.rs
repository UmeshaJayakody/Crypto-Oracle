//! The live track record. Each forecast is saved before its result is known, can never be
//! edited, and is scored once the day it was about has closed.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::eval::metrics::{Score, block_days, hit_rate};
use crate::eval::report::HORIZONS;
use crate::forecast::{CoinForecast, Confidence, MODEL};
use crate::market::Market;
use crate::store::Store;
use crate::util::{day_label, now_ms};

/// Saves today's forecasts. A forecast that already exists is left untouched.
pub fn record(store: &Store, as_of_day: i64, forecasts: &[CoinForecast]) -> Result<usize> {
    let mut conn = store.lock();
    let tx = conn.transaction()?;
    let mut saved = 0;
    {
        let mut q = tx.prepare_cached(
            "INSERT OR IGNORE INTO forecasts
             (symbol,as_of_day,horizon,made_at,model,price,p_up,p_beat,call,lo80,lo50,median,hi50,hi80)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        )?;
        for f in forecasts {
            for h in HORIZONS {
                let r = &f.range[h - 1];
                let beat = f.strength.iter().find(|s| s.horizon == h);
                let up = (f.direction.horizon == h).then_some(&f.direction);
                let call = up.map(|c| match (c.confidence, c.chance > 0.5) {
                    (Confidence::None, _) => "none",
                    (Confidence::Lean, true) => "lean up",
                    (Confidence::Lean, false) => "lean down",
                    (Confidence::Clear, true) => "up",
                    (Confidence::Clear, false) => "down",
                });
                saved += q.execute(params![
                    f.pair,
                    as_of_day,
                    h as i64,
                    now_ms(),
                    MODEL,
                    f.price,
                    up.map(|c| c.chance),
                    beat.map(|c| c.chance),
                    call,
                    r.low80,
                    r.low50,
                    r.middle,
                    r.high50,
                    r.high80
                ])?;
            }
        }
    }
    tx.commit()?;
    Ok(saved)
}

/// Scores every saved forecast whose day has closed by now.
pub fn settle(store: &Store, m: &Market) -> Result<usize> {
    struct Open {
        id: i64,
        symbol: String,
        day: i64,
        horizon: i64,
        price: f64,
        band: [f64; 4],
    }
    let last = m.day_number(m.days - 1);
    let open: Vec<Open> = {
        let conn = store.lock();
        let mut q = conn.prepare_cached(
            "SELECT f.id,f.symbol,f.as_of_day,f.horizon,f.price,f.lo80,f.lo50,f.hi50,f.hi80
             FROM forecasts f LEFT JOIN outcomes o ON o.forecast_id=f.id
             WHERE o.forecast_id IS NULL AND f.as_of_day+f.horizon<=?1",
        )?;
        let rows = q.query_map([last], |r| {
            Ok(Open {
                id: r.get(0)?,
                symbol: r.get(1)?,
                day: r.get(2)?,
                horizon: r.get(3)?,
                price: r.get(4)?,
                band: [r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?],
            })
        })?;
        rows.collect::<Result<_, _>>()?
    };
    let coin: HashMap<&str, usize> =
        m.coins.iter().enumerate().map(|(i, c)| (c.symbol.as_str(), i)).collect();
    let mut medians: HashMap<i64, Vec<f64>> = HashMap::new();
    let mut done = 0;
    for f in open {
        let Some(&ci) = coin.get(f.symbol.as_str()) else { continue };
        let at = (f.day - m.day_number(0)) as usize;
        let h = f.horizon as usize;
        let close = m.coins[ci].close[at + h];
        if !close.is_finite() {
            continue;
        }
        let median = medians
            .entry(f.horizon)
            .or_insert_with(|| crate::eval::walk_forward::median_future(m, h))[at];
        let moved = (close / f.price).ln();
        let beat = (median.is_finite() && moved != median).then(|| moved > median);
        let [lo80, lo50, hi50, hi80] = f.band;
        done += store.lock().execute(
            "INSERT OR IGNORE INTO outcomes VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                f.id,
                close,
                (close != f.price).then_some(close > f.price),
                beat,
                close >= lo50 && close <= hi50,
                close >= lo80 && close <= hi80,
                now_ms()
            ],
        )?;
    }
    Ok(done)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
pub struct LiveLine {
    #[ts(type = "number")]
    pub horizon: usize,
    /// Settled forecasts and how many were right.
    #[ts(type = "number")]
    pub settled: usize,
    #[ts(type = "number")]
    pub right: usize,
    /// Forecasts still waiting for their day.
    #[ts(type = "number")]
    pub waiting: usize,
    /// 95% interval, once there is enough data for one.
    pub margin: Option<Score>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
pub struct LiveRecord {
    pub first_day: Option<String>,
    #[ts(type = "number")]
    pub days_recorded: usize,
    /// Days without a forecast because the app was not running. Never filled in later.
    #[ts(type = "number")]
    pub days_missed: usize,
    /// Next-day up/down calls the app actually made ("no clear call" is not counted).
    pub calls: LiveLine,
    /// "Beats the median coin", every forecast.
    pub strength: Vec<LiveLine>,
    /// How often the 80% range held.
    pub range: Vec<LiveLine>,
}

/// One saved forecast with its outcome, for the chart's "past forecasts" view.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct PastForecast {
    pub made_for: String,
    pub target: String,
    #[ts(type = "number")]
    pub horizon: i64,
    pub price: f64,
    pub low80: f64,
    pub middle: f64,
    pub high80: f64,
    pub call: Option<String>,
    pub close: Option<f64>,
    pub held: Option<bool>,
}

pub fn past(store: &Store, pair: &str, horizon: i64, limit: usize) -> Result<Vec<PastForecast>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(
        "SELECT f.as_of_day,f.price,f.lo80,f.median,f.hi80,f.call,o.close,o.in80
         FROM forecasts f LEFT JOIN outcomes o ON o.forecast_id=f.id
         WHERE f.symbol=?1 AND f.horizon=?2 ORDER BY f.as_of_day DESC LIMIT ?3",
    )?;
    let rows = q.query_map(params![pair, horizon, limit as i64], |r| {
        let day: i64 = r.get(0)?;
        Ok(PastForecast {
            made_for: day_label(day),
            target: day_label(day + horizon),
            horizon,
            price: r.get(1)?,
            low80: r.get(2)?,
            middle: r.get(3)?,
            high80: r.get(4)?,
            call: r.get(5)?,
            close: r.get(6)?,
            held: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn live(store: &Store) -> Result<LiveRecord> {
    struct Row {
        day: i64,
        horizon: usize,
        p_beat: Option<f64>,
        call: Option<String>,
        up: Option<bool>,
        beat: Option<bool>,
        in80: Option<bool>,
    }
    let rows: Vec<Row> = {
        let conn = store.lock();
        let mut q = conn.prepare_cached(
            "SELECT f.as_of_day,f.horizon,f.p_beat,f.call,o.went_up,o.beat_median,o.in80
             FROM forecasts f LEFT JOIN outcomes o ON o.forecast_id=f.id ORDER BY f.as_of_day",
        )?;
        let rows = q.query_map([], |r| {
            Ok(Row {
                day: r.get(0)?,
                horizon: r.get::<_, i64>(1)? as usize,
                p_beat: r.get(2)?,
                call: r.get(3)?,
                up: r.get(4)?,
                beat: r.get(5)?,
                in80: r.get(6)?,
            })
        })?;
        rows.collect::<Result<_, _>>()?
    };
    let days: BTreeSet<i64> = rows.iter().map(|r| r.day).collect();
    let (Some(&first), Some(&last)) = (days.first(), days.last()) else {
        return Ok(LiveRecord::default());
    };

    // Each entry: the day, and whether it was right (None while waiting).
    let line = |horizon: usize, entries: Vec<(i64, Option<bool>)>| -> LiveLine {
        let settled: Vec<(u32, bool)> = entries
            .iter()
            .filter_map(|(d, hit)| hit.map(|hit| ((d - first) as u32, hit)))
            .collect();
        let score = hit_rate(settled.iter().copied(), block_days(horizon));
        LiveLine {
            horizon,
            settled: settled.len(),
            right: settled.iter().filter(|s| s.1).count(),
            waiting: entries.len() - settled.len(),
            margin: (!settled.is_empty() && score.low.is_finite()).then_some(score),
        }
    };
    let calls = rows
        .iter()
        .filter_map(|r| match r.call.as_deref() {
            Some("up" | "lean up") => Some((r.day, r.up)),
            Some("down" | "lean down") => Some((r.day, r.up.map(|u| !u))),
            _ => None,
        })
        .collect();
    let per_horizon = |pick: &dyn Fn(&Row) -> Option<(i64, Option<bool>)>| -> Vec<LiveLine> {
        HORIZONS
            .iter()
            .map(|&h| line(h, rows.iter().filter(|r| r.horizon == h).filter_map(pick).collect()))
            .collect()
    };
    Ok(LiveRecord {
        first_day: Some(day_label(first)),
        days_recorded: days.len(),
        days_missed: (last - first + 1) as usize - days.len(),
        calls: line(1, calls),
        strength: per_horizon(&|r| {
            r.p_beat.map(|p| (r.day, r.beat.map(|won| won == (p > 0.5))))
        }),
        range: per_horizon(&|r| Some((r.day, r.in80))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forecast::{Call, DayRange, Volatility};
    use crate::testing::random_market;

    fn forecast(pair: &str, price: f64, chance: f64) -> CoinForecast {
        let call = |h: usize| Call {
            horizon: h,
            chance,
            confidence: Confidence::Clear,
            measured: None,
        };
        CoinForecast {
            coin_id: pair.into(),
            name: pair.into(),
            ticker: pair.into(),
            pair: pair.into(),
            as_of: String::new(),
            made_at: String::new(),
            model: MODEL.into(),
            price,
            tested: true,
            direction: call(1),
            strength: HORIZONS.iter().map(|&h| call(h)).collect(),
            range: (1..=30)
                .map(|day| DayRange {
                    date: String::new(),
                    day,
                    low80: price * 0.5,
                    low50: price * 0.9,
                    middle: price,
                    high50: price * 1.1,
                    high80: price * 2.0,
                    reliable: true,
                })
                .collect(),
            examples: vec![],
            drivers: vec![],
            strength_drivers: vec![],
            volatility: Volatility { next_day_pct: 1.0, usual_pct: 1.0, mood: "normal".into() },
        }
    }

    #[test]
    fn forecasts_are_saved_once_and_scored_correctly() {
        let m = random_market(5, 200, 3, 0.0);
        let store = Store::in_memory().unwrap();
        let at = 190usize;
        let day = m.day_number(at);
        let made: Vec<CoinForecast> =
            m.coins.iter().map(|c| forecast(&c.symbol, c.close[at], 0.6)).collect();
        assert_eq!(record(&store, day, &made).unwrap(), 5 * HORIZONS.len());
        // A second, different forecast for the same day must not replace the first.
        let changed: Vec<CoinForecast> =
            m.coins.iter().map(|c| forecast(&c.symbol, 1.0, 0.1)).collect();
        assert_eq!(record(&store, day, &changed).unwrap(), 0);

        // Only 1, 3 and 7 days ahead have closed (the market ends at index 199).
        assert_eq!(settle(&store, &m).unwrap(), 5 * 3);
        assert_eq!(settle(&store, &m).unwrap(), 0);

        let live = live(&store).unwrap();
        let ups = m.coins.iter().filter(|c| c.close[at + 1] > c.close[at]).count();
        assert_eq!((live.calls.settled, live.calls.right), (5, ups));
        assert_eq!(live.range[0].settled, 5);
        assert_eq!(live.range[4].waiting, 5);
        // With five coins the median coin ties with itself, so four results remain.
        assert_eq!(live.strength[0].settled, 4);
        assert_eq!(live.strength[0].right, 2);
        assert_eq!((live.days_recorded, live.days_missed), (1, 0));
    }

    #[test]
    fn missed_days_are_counted_not_filled() {
        let m = random_market(4, 200, 8, 0.0);
        let store = Store::in_memory().unwrap();
        for at in [150usize, 151, 155] {
            let made = vec![forecast(&m.coins[0].symbol, m.coins[0].close[at], 0.6)];
            record(&store, m.day_number(at), &made).unwrap();
        }
        let live = live(&store).unwrap();
        assert_eq!((live.days_recorded, live.days_missed), (3, 3));
        let past = past(&store, &m.coins[0].symbol, 1, 10).unwrap();
        assert_eq!(past.len(), 3);
        assert_eq!(past[0].made_for, day_label(m.day_number(155)));
    }
}

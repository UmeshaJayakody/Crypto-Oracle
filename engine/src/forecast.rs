//! Live forecasts: learns from everything known so far, then describes the next 30 days.

use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::coins::{CORE, CoinDef};
use crate::eval::metrics::Score;
use crate::eval::report::{BacktestReport, DirectionReport, HORIZONS};
use crate::eval::walk_forward::{Calibration, Target, known_before, outcomes};
use crate::features::{MarketAverages, Rows, group};
use crate::market::{Coin, Market};
use crate::model::range::{self, Horizon, MEMORY, cases};
use crate::model::trees::Params;
use crate::model::{Direction, Training, paths};
use crate::store::Store;
use crate::util::{day_label, iso_ms, now_ms};

/// Names the current inputs and settings. Change it whenever either changes, so old test
/// results are never shown next to a new model.
pub const MODEL: &str = "v2.2";

pub const DAYS: usize = 30;
/// After this many days the range held less steadily in tests, so the chart says so.
pub const RELIABLE_DAYS: usize = 14;
const PATHS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// No proven edge: the app makes no call.
    None,
    /// Among the more confident half.
    Lean,
    /// Among the most confident fifth.
    Clear,
}

/// A yes/no forecast with the track record of forecasts just like it.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct Call {
    #[ts(type = "number")]
    pub horizon: usize,
    /// Chance of "yes", 0 to 1.
    pub chance: f64,
    pub confidence: Confidence,
    /// How often forecasts this confident were right in the backtest.
    pub measured: Option<Score>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct DayRange {
    /// Date of the daily close being forecast.
    pub date: String,
    #[ts(type = "number")]
    pub day: usize,
    pub low80: f64,
    pub low50: f64,
    pub middle: f64,
    pub high50: f64,
    pub high80: f64,
    pub reliable: bool,
}

/// One reason behind a forecast. Positive points push toward "yes".
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct Driver {
    pub name: String,
    /// Change in the chance, in percentage points.
    pub points: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct Volatility {
    /// Expected size of the next day's move, in percent.
    pub next_day_pct: f64,
    /// The same number on a typical day of the last year.
    pub usual_pct: f64,
    /// "calm", "normal" or "rough".
    pub mood: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct CoinForecast {
    pub coin_id: String,
    pub name: String,
    pub ticker: String,
    pub pair: String,
    /// The last closed day (UTC). Nothing after it was used.
    pub as_of: String,
    pub made_at: String,
    pub model: String,
    /// Closing price of `as_of` in US dollars.
    pub price: f64,
    /// Whether this coin was part of the accuracy test.
    pub tested: bool,
    /// Will the next daily close be higher?
    pub direction: Call,
    /// Will it do better than the median tested coin?
    pub strength: Vec<Call>,
    pub range: Vec<DayRange>,
    /// Three possible futures: one that ends low, one in the middle, one high.
    pub examples: Vec<Vec<f64>>,
    pub drivers: Vec<Driver>,
    pub strength_drivers: Vec<Driver>,
    pub volatility: Volatility,
}

impl CoinForecast {
    /// The same forecast in another currency, at `rate` units per US dollar.
    pub fn in_currency(mut self, rate: f64) -> Self {
        self.price *= rate;
        for r in &mut self.range {
            for v in [&mut r.low80, &mut r.low50, &mut r.middle, &mut r.high50, &mut r.high80] {
                *v *= rate;
            }
        }
        self.examples.iter_mut().flatten().for_each(|v| *v *= rate);
        self
    }
}

/// One trained yes/no model with the settings its backtest produced.
struct Trained {
    horizon: usize,
    model: Direction,
    report: DirectionReport,
}

pub struct Engine {
    pub market: Market,
    pub last_day: usize,
    averages: MarketAverages,
    up: Trained,
    strength: Vec<Trained>,
    shapes: Vec<Horizon>,
    /// Past next-day moves of each coin, in units of the volatility forecast.
    past_moves: Vec<Vec<f64>>,
}

impl Trained {
    fn fit(
        m: &Market,
        rows: &Rows,
        target: Target,
        horizon: usize,
        report: &BacktestReport,
    ) -> Result<Self> {
        let out = outcomes(m, rows, horizon, target);
        let picked = known_before(rows, &out, horizon, m.days);
        ensure!(picked.len() >= 1000, "not enough history to train on");
        let y: Vec<u8> = picked.iter().map(|&i| (out[i as usize] > 0.0) as u8).collect();
        let day: Vec<u32> = picked.iter().map(|&i| rows.day[i as usize]).collect();
        let t = Training { k: rows.k, x: &rows.x, rows: &picked, y: &y, day: &day, days: m.days };
        // A fixed seed, so a forecast only changes when the data changes.
        let model = Direction::fit(&t, &Params::default(), 40_961 + horizon as u32);
        let report = report
            .find(target, horizon)
            .with_context(|| format!("the backtest has no {} {horizon}-day test", target.name()))?
            .clone();
        Ok(Self { horizon, model, report })
    }

    fn call(&self, x: &[f32]) -> Call {
        let (line, trees) = self.model.log_odds(x);
        let z = (line + trees) / 2.0;
        let r = &self.report;
        // A confidence level only counts if its own test beat a coin flip.
        let (confidence, measured) = if z.abs() >= r.confident_cut && r.confident.beats_coin_flip()
        {
            (Confidence::Clear, r.confident)
        } else if z.abs() >= r.lean_cut && r.lean.beats_coin_flip() {
            (Confidence::Lean, r.lean)
        } else {
            (Confidence::None, r.unsure)
        };
        Call {
            horizon: self.horizon,
            chance: Calibration { scale: r.scale }.probability(z),
            confidence,
            measured: Some(measured),
        }
    }

    /// The reasons, grouped and turned into percentage points.
    fn drivers(&self, x: &[f32]) -> Vec<Driver> {
        let mut out: Vec<Driver> = vec![];
        for (i, push) in self.model.pushes(x).into_iter().enumerate() {
            // Near 50/50, one unit of log-odds is worth 25 percentage points.
            let points = 25.0 * self.report.scale * push;
            let name = group(i);
            match out.iter_mut().find(|d| d.name == name) {
                Some(d) => d.points += points,
                None => out.push(Driver { name: name.into(), points }),
            }
        }
        out.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
        out
    }
}

impl Engine {
    /// Trains on every row whose outcome is already known.
    pub fn train(store: &Store, report: &BacktestReport) -> Result<Self> {
        ensure!(report.model == MODEL, "the saved backtest belongs to another model version");
        let market = Market::load(store, &CORE)?;
        ensure!(
            market.coins[0].last + 1 == market.days,
            "the newest Bitcoin price is missing; every forecast needs it"
        );
        let rows = Rows::build(&market);
        let jobs: Vec<(Target, usize)> = std::iter::once((Target::Up, 1))
            .chain(HORIZONS.iter().map(|&h| (Target::Beat, h)))
            .collect();
        let mut trained = jobs
            .par_iter()
            .map(|&(target, h)| Trained::fit(&market, &rows, target, h, report))
            .collect::<Result<Vec<_>>>()?;
        let up = trained.remove(0);
        let shapes: Vec<Horizon> = (1..=DAYS)
            .into_par_iter()
            .map(|h| Horizon::fit(&cases(&market, h), h, market.days))
            .collect();
        let from = market.days.saturating_sub(MEMORY);
        let past_moves = market
            .coins
            .iter()
            .map(|c| {
                (from..market.days)
                    .filter_map(|d| {
                        let x = range::inputs(&market, c, d)?;
                        let next = c.future(d, 1);
                        next.is_finite().then(|| next / shapes[0].sigma(&x))
                    })
                    .collect()
            })
            .collect();
        Ok(Self {
            averages: MarketAverages::new(&market),
            last_day: market.days - 1,
            market,
            up,
            strength: trained,
            shapes,
            past_moves,
        })
    }

    pub fn as_of_day(&self) -> i64 {
        self.market.day_number(self.last_day)
    }

    /// Forecasts for all tested coins. A coin whose newest price is missing is left out.
    pub fn all(&self) -> Result<Vec<CoinForecast>> {
        self.market
            .coins
            .iter()
            .zip(&CORE)
            .filter(|(c, _)| c.last == self.last_day)
            .map(|(c, def)| self.one(c, def.into(), true))
            .collect()
    }

    pub fn one(&self, c: &Coin, id: CoinName, tested: bool) -> Result<CoinForecast> {
        let d = self.last_day;
        ensure!(c.last == d, "{} has no price for the last closed day", id.name);
        let too_young = || format!("{} has less than {} days of price history", id.name, range::MIN_HISTORY);
        let x = Rows::one(&self.market, &self.averages, c, d).with_context(too_young)?;
        let v = range::inputs(&self.market, c, d).with_context(too_young)?;

        let price = c.close[d];
        let mut sigmas: Vec<f64> = self.shapes.iter().map(|s| s.sigma(&v)).collect();
        for i in 1..DAYS {
            sigmas[i] = sigmas[i].max(sigmas[i - 1]); // uncertainty never shrinks with time
        }
        let direction = self.up.call(&x);
        // The middle line moves only when the next-day call has earned it, and only a little.
        let nudge = match direction.confidence {
            Confidence::None => 0.0,
            _ => 2.5066 * (direction.chance - 0.5) * sigmas[0],
        };
        let as_of = self.market.day_number(d);
        let range = (0..DAYS)
            .map(|i| {
                let at = |q: f64| price * (self.shapes[i].quantile(q) * sigmas[i]).exp();
                DayRange {
                    date: day_label(as_of + i as i64 + 1),
                    day: i + 1,
                    low80: at(0.1),
                    low50: at(0.25),
                    middle: price * nudge.exp(),
                    high50: at(0.75),
                    high80: at(0.9),
                    reliable: i < RELIABLE_DAYS,
                }
            })
            .collect();
        let seed = c.symbol.bytes().fold(as_of as u32, |h, b| h.wrapping_mul(31) ^ b as u32);
        let simulated =
            paths::simulate(&self.shapes, &sigmas, &self.past_moves, PATHS, seed);
        let examples = paths::examples(&simulated)
            .into_iter()
            .map(|p| p.into_iter().map(|r| price * r.exp()).collect())
            .collect();

        Ok(CoinForecast {
            coin_id: id.id,
            name: id.name,
            ticker: id.ticker,
            pair: c.symbol.clone(),
            as_of: day_label(as_of),
            made_at: iso_ms(now_ms()),
            model: MODEL.into(),
            price,
            tested,
            drivers: self.up.drivers(&x),
            direction,
            strength: self.strength.iter().map(|t| t.call(&x)).collect(),
            strength_drivers: self
                .strength
                .iter()
                .find(|t| t.horizon == 7)
                .map(|t| t.drivers(&x))
                .unwrap_or_default(),
            range,
            examples,
            volatility: self.volatility(c, sigmas[0]),
        })
    }

    fn volatility(&self, c: &Coin, sigma: f64) -> Volatility {
        let d = self.last_day;
        let mut year: Vec<f64> = (d.saturating_sub(365)..d)
            .filter_map(|i| range::inputs(&self.market, c, i))
            .map(|x| self.shapes[0].sigma(&x))
            .collect();
        year.sort_unstable_by(f64::total_cmp);
        let usual = if year.is_empty() { sigma } else { range::quantile(&year, 0.5) };
        let mood = match sigma / usual {
            r if r < 0.8 => "calm",
            r if r > 1.25 => "rough",
            _ => "normal",
        };
        Volatility {
            next_day_pct: 100.0 * sigma,
            usual_pct: 100.0 * usual,
            mood: mood.into(),
        }
    }
}

/// How a coin is shown to people.
#[derive(Clone, Debug)]
pub struct CoinName {
    pub id: String,
    pub name: String,
    pub ticker: String,
}

impl From<&CoinDef> for CoinName {
    fn from(c: &CoinDef) -> Self {
        Self { id: c.id.into(), name: c.name.into(), ticker: c.ticker.into() }
    }
}

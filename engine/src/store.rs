//! Everything the app remembers, in one SQLite file.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::util::now_ms;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candle {
    pub day: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    /// Volume in the coin itself.
    pub volume: f64,
    /// Volume in US dollars (USDT).
    pub quote_volume: f64,
    /// Part of `volume` where the buyer took the sell order.
    pub taker_base: f64,
}

/// Futures positions at the close of `day` (UTC), from Binance. Saved every day so they can be
/// tested once enough history exists: Binance keeps only the last 30 days.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Positioning {
    pub day: i64,
    /// Open contracts, in the coin itself and in US dollars.
    pub open_interest: Option<f64>,
    pub open_interest_usd: Option<f64>,
    /// Accounts holding long positions divided by accounts holding short ones.
    pub long_short: Option<f64>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS candles(
  symbol TEXT NOT NULL, day INTEGER NOT NULL,
  open REAL NOT NULL, high REAL NOT NULL, low REAL NOT NULL, close REAL NOT NULL,
  volume REAL NOT NULL, quote_volume REAL NOT NULL, taker_base REAL NOT NULL,
  PRIMARY KEY(symbol, day)) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS funding(
  symbol TEXT NOT NULL, time INTEGER NOT NULL, rate REAL NOT NULL,
  PRIMARY KEY(symbol, time)) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS hourly_variance(
  symbol TEXT NOT NULL, day INTEGER NOT NULL, variance REAL NOT NULL,
  PRIMARY KEY(symbol, day)) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS series(
  name TEXT NOT NULL, day INTEGER NOT NULL, value REAL NOT NULL,
  PRIMARY KEY(name, day)) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS positioning(
  symbol TEXT NOT NULL, day INTEGER NOT NULL,
  open_interest REAL, open_interest_usd REAL, long_short REAL,
  PRIMARY KEY(symbol, day)) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS fear_greed(
  day INTEGER PRIMARY KEY, value REAL NOT NULL, label TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS news(
  id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE, source TEXT NOT NULL,
  title TEXT NOT NULL, summary TEXT NOT NULL, published INTEGER NOT NULL,
  fetched INTEGER NOT NULL, coins TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS news_published ON news(published);

CREATE TABLE IF NOT EXISTS news_scores(
  news_id INTEGER PRIMARY KEY REFERENCES news(id), score REAL NOT NULL,
  horizon TEXT NOT NULL, reason TEXT NOT NULL, model TEXT NOT NULL,
  scored_at INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS forecasts(
  id INTEGER PRIMARY KEY, symbol TEXT NOT NULL, as_of_day INTEGER NOT NULL,
  horizon INTEGER NOT NULL, made_at INTEGER NOT NULL, model TEXT NOT NULL,
  price REAL NOT NULL, p_up REAL, p_beat REAL, call TEXT,
  lo80 REAL NOT NULL, lo50 REAL NOT NULL, median REAL NOT NULL,
  hi50 REAL NOT NULL, hi80 REAL NOT NULL,
  UNIQUE(symbol, as_of_day, horizon));
CREATE TRIGGER IF NOT EXISTS forecasts_never_edited BEFORE UPDATE ON forecasts
  BEGIN SELECT RAISE(ABORT, 'saved forecasts cannot be edited'); END;
CREATE TRIGGER IF NOT EXISTS forecasts_never_deleted BEFORE DELETE ON forecasts
  BEGIN SELECT RAISE(ABORT, 'saved forecasts cannot be deleted'); END;

CREATE TABLE IF NOT EXISTS big_forecasts(
  forecast_id INTEGER PRIMARY KEY REFERENCES forecasts(id),
  threshold_pct REAL NOT NULL, chance REAL NOT NULL);
CREATE TRIGGER IF NOT EXISTS big_forecasts_never_edited BEFORE UPDATE ON big_forecasts
  BEGIN SELECT RAISE(ABORT, 'saved forecasts cannot be edited'); END;

CREATE TABLE IF NOT EXISTS trade_signals(
  id INTEGER PRIMARY KEY, symbol TEXT NOT NULL, made_day INTEGER NOT NULL,
  kind TEXT NOT NULL, horizon INTEGER NOT NULL, level TEXT NOT NULL, side TEXT NOT NULL,
  model TEXT NOT NULL, rule TEXT NOT NULL, chance REAL NOT NULL, sigma REAL NOT NULL,
  entry REAL NOT NULL, stop REAL NOT NULL, target REAL, plan INTEGER NOT NULL,
  made_at INTEGER NOT NULL,
  UNIQUE(symbol, made_day, kind, horizon));
CREATE TRIGGER IF NOT EXISTS trade_signals_never_edited BEFORE UPDATE ON trade_signals
  BEGIN SELECT RAISE(ABORT, 'saved signals cannot be edited'); END;
CREATE TRIGGER IF NOT EXISTS trade_signals_never_deleted BEFORE DELETE ON trade_signals
  BEGIN SELECT RAISE(ABORT, 'saved signals cannot be deleted'); END;

CREATE TABLE IF NOT EXISTS trade_results(
  signal_id INTEGER PRIMARY KEY REFERENCES trade_signals(id), exit_day INTEGER NOT NULL,
  exit_price REAL NOT NULL, how TEXT NOT NULL, gross REAL NOT NULL, funding REAL NOT NULL,
  net REAL NOT NULL, r REAL NOT NULL, settled_at INTEGER NOT NULL);
CREATE TRIGGER IF NOT EXISTS trade_results_never_edited BEFORE UPDATE ON trade_results
  BEGIN SELECT RAISE(ABORT, 'saved results cannot be edited'); END;
CREATE TRIGGER IF NOT EXISTS trade_results_never_deleted BEFORE DELETE ON trade_results
  BEGIN SELECT RAISE(ABORT, 'saved results cannot be deleted'); END;

CREATE TABLE IF NOT EXISTS outcomes(
  forecast_id INTEGER PRIMARY KEY REFERENCES forecasts(id), close REAL NOT NULL,
  went_up INTEGER, beat_median INTEGER, in50 INTEGER NOT NULL, in80 INTEGER NOT NULL,
  scored_at INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS documents(
  key TEXT PRIMARY KEY, body TEXT NOT NULL, saved_at INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS experiments(
  id INTEGER PRIMARY KEY, run_at INTEGER NOT NULL, name TEXT NOT NULL,
  target TEXT NOT NULL, horizon INTEGER NOT NULL, rows INTEGER NOT NULL,
  base_loss REAL NOT NULL, new_loss REAL NOT NULL,
  gain REAL NOT NULL, gain_low REAL NOT NULL, gain_high REAL NOT NULL,
  base_accuracy REAL NOT NULL, new_accuracy REAL NOT NULL,
  passed INTEGER NOT NULL, note TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS watchlist(
  coin_id TEXT PRIMARY KEY, position INTEGER NOT NULL);
";

pub struct Store {
    conn: Mutex<Connection>,
}

/// A saved web reply or report, with its age.
pub struct Document {
    pub body: String,
    pub saved_at: i64,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        Self::prepare(conn)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Self> {
        // WAL lets the web app and the Claude connector use the file at the same time.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- prices ------------------------------------------------------------

    pub fn save_candles(&self, symbol: &str, rows: &[Candle]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached(
                "INSERT OR REPLACE INTO candles VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            )?;
            for r in rows {
                q.execute(params![
                    symbol, r.day, r.open, r.high, r.low, r.close, r.volume, r.quote_volume,
                    r.taker_base
                ])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    pub fn candles(&self, symbol: &str, from_day: i64) -> Result<Vec<Candle>> {
        let conn = self.lock();
        let mut q = conn.prepare_cached(
            "SELECT day,open,high,low,close,volume,quote_volume,taker_base
             FROM candles WHERE symbol=?1 AND day>=?2 ORDER BY day",
        )?;
        let rows = q.query_map(params![symbol, from_day], |r| {
            Ok(Candle {
                day: r.get(0)?,
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                volume: r.get(5)?,
                quote_volume: r.get(6)?,
                taker_base: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn last_candle_day(&self, symbol: &str) -> Result<Option<i64>> {
        Ok(self.lock().query_row(
            "SELECT MAX(day) FROM candles WHERE symbol=?1",
            [symbol],
            |r| r.get(0),
        )?)
    }

    pub fn save_funding(&self, symbol: &str, rows: &[(i64, f64)]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached("INSERT OR REPLACE INTO funding VALUES(?1,?2,?3)")?;
            for (time, rate) in rows {
                q.execute(params![symbol, time, rate])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    pub fn funding(&self, symbol: &str) -> Result<Vec<(i64, f64)>> {
        let conn = self.lock();
        let mut q =
            conn.prepare_cached("SELECT time,rate FROM funding WHERE symbol=?1 ORDER BY time")?;
        let rows = q.query_map([symbol], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn last_funding_time(&self, symbol: &str) -> Result<Option<i64>> {
        Ok(self.lock().query_row(
            "SELECT MAX(time) FROM funding WHERE symbol=?1",
            [symbol],
            |r| r.get(0),
        )?)
    }

    /// Variance of each day from its 24 hourly candles.
    pub fn save_hourly_variance(&self, symbol: &str, rows: &[(i64, f64)]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached("INSERT OR REPLACE INTO hourly_variance VALUES(?1,?2,?3)")?;
            for (day, v) in rows {
                q.execute(params![symbol, day, v])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    pub fn hourly_variance(&self, symbol: &str) -> Result<Vec<(i64, f64)>> {
        let conn = self.lock();
        let mut q = conn
            .prepare_cached("SELECT day,variance FROM hourly_variance WHERE symbol=?1 ORDER BY day")?;
        let rows = q.query_map([symbol], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn last_hourly_day(&self, symbol: &str) -> Result<Option<i64>> {
        Ok(self.lock().query_row(
            "SELECT MAX(day) FROM hourly_variance WHERE symbol=?1",
            [symbol],
            |r| r.get(0),
        )?)
    }

    /// One number per day from outside the exchanges, such as stablecoin supply or the S&P 500.
    pub fn save_series(&self, name: &str, rows: &[(i64, f64)]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached("INSERT OR REPLACE INTO series VALUES(?1,?2,?3)")?;
            for (day, v) in rows {
                q.execute(params![name, day, v])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    pub fn series(&self, name: &str) -> Result<Vec<(i64, f64)>> {
        let conn = self.lock();
        let mut q = conn.prepare_cached("SELECT day,value FROM series WHERE name=?1 ORDER BY day")?;
        let rows = q.query_map([name], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn last_series_day(&self, name: &str) -> Result<Option<i64>> {
        Ok(self.lock().query_row("SELECT MAX(day) FROM series WHERE name=?1", [name], |r| r.get(0))?)
    }

    /// Saves open interest and long/short ratios. A value missing from one reply keeps the
    /// value saved earlier.
    pub fn save_positioning(&self, symbol: &str, rows: &[Positioning]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached(
                "INSERT INTO positioning VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(symbol, day) DO UPDATE SET
                   open_interest = COALESCE(excluded.open_interest, open_interest),
                   open_interest_usd = COALESCE(excluded.open_interest_usd, open_interest_usd),
                   long_short = COALESCE(excluded.long_short, long_short)",
            )?;
            for p in rows {
                q.execute(params![symbol, p.day, p.open_interest, p.open_interest_usd, p.long_short])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    /// Read by the tests now, and by an experiment once a few months of positions exist.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn positioning(&self, symbol: &str) -> Result<Vec<Positioning>> {
        let conn = self.lock();
        let mut q = conn.prepare_cached(
            "SELECT day,open_interest,open_interest_usd,long_short FROM positioning
             WHERE symbol=?1 ORDER BY day",
        )?;
        let rows = q.query_map([symbol], |r| {
            Ok(Positioning {
                day: r.get(0)?,
                open_interest: r.get(1)?,
                open_interest_usd: r.get(2)?,
                long_short: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_fear_greed(&self, rows: &[(i64, f64, String)]) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        {
            let mut q = tx.prepare_cached("INSERT OR REPLACE INTO fear_greed VALUES(?1,?2,?3)")?;
            for (day, value, label) in rows {
                q.execute(params![day, value, label])?;
            }
        }
        tx.commit()?;
        Ok(rows.len())
    }

    pub fn fear_greed(&self) -> Result<Vec<(i64, f64, String)>> {
        let conn = self.lock();
        let mut q = conn.prepare_cached("SELECT day,value,label FROM fear_greed ORDER BY day")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- saved documents (reports, settings, web replies) ------------------

    pub fn save_document(&self, key: &str, body: &str) -> Result<()> {
        self.lock().execute(
            "INSERT OR REPLACE INTO documents VALUES(?1,?2,?3)",
            params![key, body, now_ms()],
        )?;
        Ok(())
    }

    pub fn document(&self, key: &str) -> Result<Option<Document>> {
        Ok(self
            .lock()
            .query_row("SELECT body,saved_at FROM documents WHERE key=?1", [key], |r| {
                Ok(Document { body: r.get(0)?, saved_at: r.get(1)? })
            })
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_position_value_keeps_the_saved_one() {
        let s = Store::in_memory().unwrap();
        let full = Positioning { day: 20_000, open_interest: Some(5.0), open_interest_usd: Some(9.0), long_short: Some(1.2) };
        s.save_positioning("BTCUSDT", &[full]).unwrap();
        let partial = Positioning { day: 20_000, long_short: Some(1.4), ..Default::default() };
        s.save_positioning("BTCUSDT", &[partial]).unwrap();
        let saved = s.positioning("BTCUSDT").unwrap();
        assert_eq!(saved, vec![Positioning { long_short: Some(1.4), ..full }]);
    }

    #[test]
    fn hourly_variance_reaches_the_range_only() {
        let s = Store::in_memory().unwrap();
        s.save_candles("BTCUSDT", &[candle(17_395, 100.0), candle(17_396, 101.0)]).unwrap();
        s.save_hourly_variance("BTCUSDT", &[(17_396, 0.0004)]).unwrap();
        let c = crate::market::Coin::load(&s, "BTCUSDT", 2).unwrap();
        assert_eq!(c.range_var[1], 0.0004);
        assert_eq!(c.range_var[0], c.gk[0]);
        assert_ne!(c.gk[1], 0.0004);
        assert_eq!(s.last_hourly_day("BTCUSDT").unwrap(), Some(17_396));
    }

    fn candle(day: i64, close: f64) -> Candle {
        Candle {
            day,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close,
            volume: 10.0,
            quote_volume: 15.0,
            taker_base: 6.0,
        }
    }

    #[test]
    fn candles_round_trip_and_replace() {
        let s = Store::in_memory().unwrap();
        s.save_candles("BTCUSDT", &[candle(1, 1.0), candle(2, 1.5)]).unwrap();
        s.save_candles("BTCUSDT", &[candle(2, 1.6)]).unwrap();
        let rows = s.candles("BTCUSDT", 0).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].close, 1.6);
        assert_eq!(s.last_candle_day("BTCUSDT").unwrap(), Some(2));
        assert_eq!(s.last_candle_day("ETHUSDT").unwrap(), None);
    }

    #[test]
    fn saved_forecasts_cannot_be_changed() {
        let s = Store::in_memory().unwrap();
        let conn = s.lock();
        conn.execute(
            "INSERT INTO forecasts(symbol,as_of_day,horizon,made_at,model,price,lo80,lo50,median,hi50,hi80)
             VALUES('BTCUSDT',1,1,1,'m',1,1,1,1,1,1)",
            [],
        )
        .unwrap();
        assert!(conn.execute("UPDATE forecasts SET price=2", []).is_err());
        assert!(conn.execute("DELETE FROM forecasts", []).is_err());
    }
}

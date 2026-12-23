//! Daily history in memory, with every coin on the same calendar.

use anyhow::{Result, ensure};

use crate::coins::CoinDef;
use crate::store::Store;
use crate::util::day_of_ms;

/// Calendar index 0 is 2017-08-17, the first BTC candle on Binance.
pub const BASE_DAY: i64 = 17_395;

#[derive(Clone)]
pub struct Coin {
    pub symbol: String,
    /// First and last calendar index that has a candle.
    pub first: usize,
    pub last: usize,
    pub open: Vec<f64>,
    pub high: Vec<f64>,
    pub low: Vec<f64>,
    pub close: Vec<f64>,
    pub volume: Vec<f64>,
    pub quote_volume: Vec<f64>,
    pub taker_base: Vec<f64>,
    /// Average funding rate of the day, in hundredths of a percent.
    pub funding: Vec<f64>,
    /// Log return of the day.
    pub lr: Vec<f64>,
    /// Garman-Klass variance of the day: volatility measured from the whole candle.
    pub gk: Vec<f64>,
    /// Variance of the day for the price range: from the day's 24 hourly candles where they are
    /// saved, otherwise the same as `gk`. Tests showed it makes the next-day range a little better.
    pub range_var: Vec<f64>,
}

#[derive(Clone)]
pub struct Market {
    /// Number of calendar days. Index `days - 1` is the last closed day.
    pub days: usize,
    /// BTC is always coin 0.
    pub coins: Vec<Coin>,
    pub fear_greed: Vec<f64>,
    /// Outside signals by name (see `data::signals`), on the same calendar. NaN where unknown.
    pub signals: std::collections::BTreeMap<&'static str, Vec<f64>>,
}

impl Market {
    pub fn load(store: &Store, defs: &[CoinDef]) -> Result<Self> {
        Self::load_pairs(store, &defs.iter().map(|d| d.pair).collect::<Vec<_>>())
    }

    /// The 12 tested coins first, in the same order, then every extra coin with saved prices.
    /// An extra coin ends at its first missing day, so a pair that was reused for a new coin
    /// never joins two coins together.
    pub fn load_wide(store: &Store) -> Result<Self> {
        let mut pairs: Vec<&str> = crate::coins::CORE.iter().map(|c| c.pair).collect();
        for p in crate::coins::EXTRA_PAIRS {
            if store.last_candle_day(p)?.is_some() {
                pairs.push(p);
            }
        }
        let mut wide = Self::load_pairs(store, &pairs)?;
        for c in wide.coins.iter_mut().skip(crate::coins::CORE.len()) {
            c.end_at_first_gap();
        }
        Ok(wide)
    }

    pub fn load_pairs(store: &Store, pairs: &[&str]) -> Result<Self> {
        let mut days = 0usize;
        for pair in pairs {
            let last = store.last_candle_day(pair)?.unwrap_or(0);
            ensure!(last >= BASE_DAY, "no prices saved for {pair}; run `oracle sync` first");
            days = days.max((last - BASE_DAY) as usize + 1);
        }
        let coins =
            pairs.iter().map(|p| Coin::load(store, p, days)).collect::<Result<Vec<_>>>()?;
        let mut fear_greed = vec![f64::NAN; days];
        for (day, value, _) in store.fear_greed()? {
            let d = day - BASE_DAY;
            if d >= 0 && (d as usize) < days {
                fear_greed[d as usize] = value;
            }
        }
        Ok(Self { days, coins, fear_greed, signals: Default::default() })
    }

    /// Adds the outside signals, for the experiments only. None of them improved the model, so
    /// the live forecasts and the accuracy test load markets without them (an empty input is
    /// worth nothing to the models).
    pub fn with_signals(mut self, store: &Store) -> Result<Self> {
        for name in crate::data::signals::ALL {
            let mut v = vec![f64::NAN; self.days];
            for (day, value) in store.series(name)? {
                let d = day - BASE_DAY;
                if d >= 0 && (d as usize) < self.days {
                    v[d as usize] = value;
                }
            }
            self.signals.insert(name, v);
        }
        Ok(self)
    }

    /// The newest value of a signal known `lag` days before day `d`, looking back at most
    /// `stale` days (weekends and holidays have no value). NaN if there is none.
    pub fn signal(&self, name: &str, d: usize, lag: usize, stale: usize) -> f64 {
        let Some(v) = self.signals.get(name) else { return f64::NAN };
        if d < lag {
            return f64::NAN;
        }
        let end = d - lag;
        (end.saturating_sub(stale)..=end).rev().map(|i| v[i]).find(|x| !x.is_nan()).unwrap_or(f64::NAN)
    }

    /// The same market as it looked at the close of day `d`. Used to prove nothing leaks.
    #[cfg(test)]
    pub fn truncated(&self, d: usize) -> Self {
        let n = d + 1;
        let cut = |v: &Vec<f64>| v[..n].to_vec();
        let coins = self
            .coins
            .iter()
            .filter(|c| c.first < n)
            .map(|c| Coin {
                symbol: c.symbol.clone(),
                first: c.first,
                last: c.last.min(d),
                open: cut(&c.open),
                high: cut(&c.high),
                low: cut(&c.low),
                close: cut(&c.close),
                volume: cut(&c.volume),
                quote_volume: cut(&c.quote_volume),
                taker_base: cut(&c.taker_base),
                funding: cut(&c.funding),
                lr: cut(&c.lr),
                gk: cut(&c.gk),
                range_var: cut(&c.range_var),
            })
            .collect();
        let signals = self.signals.iter().map(|(k, v)| (*k, cut(v))).collect();
        Self { days: n, coins, fear_greed: cut(&self.fear_greed), signals }
    }

    pub fn day_number(&self, index: usize) -> i64 {
        BASE_DAY + index as i64
    }
}

impl Coin {
    /// Reads one coin from the database onto a calendar of `days` days.
    pub fn load(store: &Store, pair: &str, days: usize) -> Result<Self> {
        let mut rows = store.candles(pair, BASE_DAY)?;
        rows.retain(|r| ((r.day - BASE_DAY) as usize) < days);
        ensure!(!rows.is_empty(), "no prices saved for {pair}");
        let nan = || vec![f64::NAN; days];
        let mut c = Coin {
            symbol: pair.to_string(),
            first: (rows[0].day - BASE_DAY) as usize,
            last: (rows[rows.len() - 1].day - BASE_DAY) as usize,
            open: nan(),
            high: nan(),
            low: nan(),
            close: nan(),
            volume: nan(),
            quote_volume: nan(),
            taker_base: nan(),
            funding: nan(),
            lr: nan(),
            gk: nan(),
            range_var: nan(),
        };
        for r in &rows {
            let d = (r.day - BASE_DAY) as usize;
            c.open[d] = r.open;
            c.high[d] = r.high;
            c.low[d] = r.low;
            c.close[d] = r.close;
            c.volume[d] = r.volume;
            c.quote_volume[d] = r.quote_volume;
            c.taker_base[d] = r.taker_base;
        }
        let mut sum = vec![0.0; days];
        let mut count = vec![0u32; days];
        for (time, rate) in store.funding(pair)? {
            let d = day_of_ms(time) - BASE_DAY;
            if d >= 0 && (d as usize) < days {
                sum[d as usize] += rate;
                count[d as usize] += 1;
            }
        }
        for d in 0..days {
            if count[d] > 0 {
                c.funding[d] = sum[d] / count[d] as f64 * 1e4;
            }
        }
        c.derive();
        for (day, v) in store.hourly_variance(pair)? {
            let d = day - BASE_DAY;
            if d >= c.first as i64 && d <= c.last as i64 {
                c.range_var[d as usize] = v;
            }
        }
        Ok(c)
    }

    pub fn derive(&mut self) {
        for d in self.first..=self.last {
            if d > self.first {
                self.lr[d] = (self.close[d] / self.close[d - 1]).ln();
            }
            let hl = (self.high[d] / self.low[d]).ln();
            let co = (self.close[d] / self.open[d]).ln();
            let gk = 0.5 * hl * hl - (2.0 * 2f64.ln() - 1.0) * co * co;
            self.gk[d] = if gk < 1e-7 { 1e-7 } else { gk };
        }
        self.range_var = self.gk.clone();
    }

    /// Ends the history at the first missing day. A pair that stopped trading and was later
    /// reused for another coin (LUNA in 2022) must not join the two prices. Returns true if cut.
    pub fn end_at_first_gap(&mut self) -> bool {
        let Some(gap) = (self.first + 1..=self.last).find(|&d| self.close[d].is_nan()) else {
            return false;
        };
        self.last = gap - 1;
        for v in [
            &mut self.open,
            &mut self.high,
            &mut self.low,
            &mut self.close,
            &mut self.volume,
            &mut self.quote_volume,
            &mut self.taker_base,
            &mut self.funding,
            &mut self.lr,
            &mut self.gk,
            &mut self.range_var,
        ] {
            v[gap..].fill(f64::NAN);
        }
        true
    }

    /// Log return over the last `k` days, or NaN if the coin is younger than that.
    pub fn ret(&self, d: usize, k: usize) -> f64 {
        if d < self.first + k { f64::NAN } else { (self.close[d] / self.close[d - k]).ln() }
    }

    /// Log return from day `d` to day `d + h`.
    pub fn future(&self, d: usize, h: usize) -> f64 {
        if d + h > self.last { f64::NAN } else { (self.close[d + h] / self.close[d]).ln() }
    }
}

/// Mean of the `n` values ending at `d`, ignoring gaps.
pub fn mean(a: &[f64], d: usize, n: usize) -> f64 {
    let (mut s, mut k) = (0.0, 0u32);
    for i in 0..n.min(d + 1) {
        let v = a[d - i];
        if !v.is_nan() {
            s += v;
            k += 1;
        }
    }
    if k > 0 { s / k as f64 } else { f64::NAN }
}

/// Standard deviation of the `n` values ending at `d`, ignoring gaps.
pub fn sd(a: &[f64], d: usize, n: usize) -> f64 {
    let m = mean(a, d, n);
    let (mut s, mut k) = (0.0, 0u32);
    for i in 0..n.min(d + 1) {
        let v = a[d - i];
        if !v.is_nan() {
            s += (v - m) * (v - m);
            k += 1;
        }
    }
    if k > 1 { (s / (k - 1) as f64).sqrt() } else { f64::NAN }
}

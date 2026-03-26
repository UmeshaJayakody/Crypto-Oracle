//! Model inputs. Every number here is known at the daily close of the day it describes.

use crate::market::{BASE_DAY, Coin, Market, mean, sd};

/// A coin needs this many days of history before it gets a row.
pub const WARMUP: usize = 60;

pub const NAMES: [&str; 39] = [
    "return 1d",
    "return 2d",
    "return 3d",
    "return 5d",
    "return 7d",
    "return 14d",
    "return 30d",
    "return 60d",
    "volatility 7d vs 30d",
    "volatility 30d",
    "candle volatility 7d",
    "volume today vs 30d",
    "volume 7d vs 30d",
    "buyer share today vs 30d",
    "buyer share 7d vs 30d",
    "RSI 14",
    "distance from 20d average",
    "distance from 50d average",
    "distance from 200d average",
    "place in 30d range",
    "below 90d high",
    "close within today's range",
    "BTC return 1d",
    "BTC return 7d",
    "BTC return 30d",
    "BTC volatility 7d vs 30d",
    "market return 1d",
    "market return 7d",
    "return vs market 1d",
    "return vs market 7d",
    "return vs market 30d",
    "Fear & Greed level",
    "Fear & Greed change 1d",
    "Fear & Greed change 7d",
    "funding rate today",
    "funding rate 7d",
    "funding rate change",
    "weekday (sin)",
    "weekday (cos)",
];

/// The groups shown to people as "what is behind this forecast".
pub fn group(index: usize) -> &'static str {
    match index {
        0..=7 | 15..=21 => "Price trend",
        8..=10 => "Volatility",
        11..=14 => "Volume and buyers",
        22..=27 => "Bitcoin and market",
        28..=30 => "Strength vs other coins",
        31..=33 => "Fear & Greed",
        34..=36 => "Funding rates",
        37..=38 => "Day of the week",
        _ => "Extra signals",
    }
}

/// One row per coin per day, stored as one flat table.
#[derive(Clone)]
pub struct Rows {
    pub k: usize,
    pub coin: Vec<u16>,
    pub day: Vec<u32>,
    pub x: Vec<f32>,
}

/// Average return of all coins, per day, over 1, 7 and 30 days.
pub struct MarketAverages {
    r1: Vec<f64>,
    r7: Vec<f64>,
    r30: Vec<f64>,
}

impl MarketAverages {
    pub fn new(m: &Market) -> Self {
        let average = |k: usize| -> Vec<f64> {
            (0..m.days)
                .map(|d| {
                    let (mut s, mut n) = (0.0, 0u32);
                    for c in &m.coins {
                        if d > c.first && d <= c.last {
                            let v = c.ret(d, k);
                            if !v.is_nan() {
                                s += v;
                                n += 1;
                            }
                        }
                    }
                    if n > 0 { s / n as f64 } else { f64::NAN }
                })
                .collect()
        };
        Self { r1: average(1), r7: average(7), r30: average(30) }
    }
}

/// Fills `out` with the 39 inputs for one coin at the close of day `d`.
/// Returns false when the coin is too young or its price never moved.
pub fn fill(m: &Market, avg: &MarketAverages, c: &Coin, d: usize, out: &mut Vec<f64>) -> bool {
    out.clear();
    if d < c.first + WARMUP || d > c.last {
        return false;
    }
    let s = sd(&c.lr, d, 30);
    if !(s > 0.0) {
        return false;
    }
    let s7 = sd(&c.lr, d, 7);
    let btc = &m.coins[0];
    let bs = if d >= btc.first + 31 { sd(&btc.lr, d, 30) } else { f64::NAN };
    let bs7 = if d >= btc.first + 8 { sd(&btc.lr, d, 7) } else { f64::NAN };

    for lag in [1usize, 2, 3, 5, 7, 14, 30, 60] {
        out.push(c.ret(d, lag) / (s * (lag as f64).sqrt()));
    }
    out.push(s7 / s - 1.0);
    out.push(s.ln());
    out.push(mean(&c.gk, d, 7).sqrt() / s);
    out.push((c.quote_volume[d] / mean(&c.quote_volume, d, 30)).ln());
    out.push((mean(&c.quote_volume, d, 7) / mean(&c.quote_volume, d, 30)).ln());

    // Share of volume where the buyer was in a hurry, from -1 (all sellers) to 1 (all buyers).
    let (mut today, mut week, mut month) = (0.0, 0.0, 0.0);
    for i in 0..30 {
        let v = 2.0 * c.taker_base[d - i] / c.volume[d - i] - 1.0;
        if i == 0 {
            today = v;
        }
        if i < 7 {
            week += v / 7.0;
        }
        month += v / 30.0;
    }
    out.push((today - month) * 10.0);
    out.push((week - month) * 10.0);

    let (mut up, mut down) = (0.0, 0.0);
    for i in 0..14 {
        let v = c.lr[d - i];
        if v > 0.0 {
            up += v;
        } else {
            down -= v;
        }
    }
    out.push(up / (up + down + 1e-12) - 0.5);

    for window in [20usize, 50, 200] {
        let n = window.min(d - c.first);
        out.push((c.close[d] / mean(&c.close, d, n)).ln() / (s * (n as f64).sqrt()));
    }

    let (mut high30, mut low30, mut high90) = (0.0f64, 1e18f64, 0.0f64);
    for i in 0..90 {
        if d < c.first + i {
            break;
        }
        if i < 30 {
            high30 = high30.max(c.high[d - i]);
            low30 = low30.min(c.low[d - i]);
        }
        high90 = high90.max(c.high[d - i]);
    }
    out.push((c.close[d] - low30) / (high30 - low30 + 1e-12) - 0.5);
    out.push((c.close[d] / high90).ln() / (s * 9.5));
    out.push((c.close[d] - c.low[d]) / (c.high[d] - c.low[d] + 1e-12) - 0.5);

    out.push(btc.ret(d, 1) / bs);
    out.push(btc.ret(d, 7) / (bs * 2.65));
    out.push(btc.ret(d, 30) / (bs * 5.48));
    out.push(bs7 / bs - 1.0);
    out.push(avg.r1[d] / s);
    out.push(avg.r7[d] / (s * 2.65));
    out.push((c.ret(d, 1) - avg.r1[d]) / s);
    out.push((c.ret(d, 7) - avg.r7[d]) / (s * 2.65));
    out.push((c.ret(d, 30) - avg.r30[d]) / (s * 5.48));

    let fg = &m.fear_greed;
    out.push((fg[d] - 50.0) / 50.0);
    out.push(if d > 0 { (fg[d] - fg[d - 1]) / 10.0 } else { f64::NAN });
    out.push(if d > 6 { (fg[d] - fg[d - 7]) / 20.0 } else { f64::NAN });

    let funding = c.funding[d];
    out.push(funding);
    out.push(mean(&c.funding, d, 7));
    out.push(funding - mean(&c.funding, d, 30));

    let weekday = ((d as i64 + BASE_DAY + 4) % 7) as f64;
    let angle = 2.0 * std::f64::consts::PI * weekday / 7.0;
    out.push(angle.sin());
    out.push(angle.cos());

    debug_assert_eq!(out.len(), NAMES.len());
    true
}

/// Keeps one wild value from dominating. Missing stays missing.
pub fn tidy(v: f64) -> f32 {
    let v = v as f32;
    if v.is_nan() || v.is_infinite() { f32::NAN } else { v.clamp(-8.0, 8.0) }
}

impl Rows {
    pub fn build(m: &Market) -> Self {
        let avg = MarketAverages::new(m);
        let mut rows = Rows { k: NAMES.len(), coin: vec![], day: vec![], x: vec![] };
        let mut buf = Vec::with_capacity(rows.k);
        for d in 0..m.days {
            for (ci, c) in m.coins.iter().enumerate() {
                if fill(m, &avg, c, d, &mut buf) {
                    rows.coin.push(ci as u16);
                    rows.day.push(d as u32);
                    rows.x.extend(buf.iter().map(|v| tidy(*v)));
                }
            }
        }
        rows
    }

    /// The inputs of one coin on one day, if it has enough history.
    pub fn one(m: &Market, avg: &MarketAverages, c: &Coin, d: usize) -> Option<Vec<f32>> {
        let mut buf = Vec::with_capacity(NAMES.len());
        fill(m, avg, c, d, &mut buf).then(|| buf.iter().map(|v| tidy(*v)).collect())
    }

    pub fn len(&self) -> usize {
        self.day.len()
    }

    pub fn row(&self, i: usize) -> &[f32] {
        &self.x[i * self.k..(i + 1) * self.k]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::random_market;

    /// The inputs for day D must be identical whether or not later days exist.
    #[test]
    fn inputs_never_use_the_future() {
        let full = random_market(5, 500, 7, 0.0);
        let all = Rows::build(&full);
        for d in [61usize, 90, 233, 365, 498] {
            let then = full.truncated(d);
            let cut = Rows::build(&then);
            let mut checked = 0;
            for i in 0..cut.len() {
                if cut.day[i] as usize != d {
                    continue;
                }
                let j = (0..all.len())
                    .find(|&j| all.day[j] == cut.day[i] && all.coin[j] == cut.coin[i])
                    .unwrap();
                for (a, b) in cut.row(i).iter().zip(all.row(j)) {
                    assert!(a == b || (a.is_nan() && b.is_nan()), "day {d}: {a} vs {b}");
                }
                checked += 1;
            }
            assert!(checked > 0, "no rows checked for day {d}");
        }
    }

    #[test]
    fn every_input_has_a_name_and_group() {
        let m = random_market(4, 120, 3, 0.0);
        let rows = Rows::build(&m);
        assert_eq!(rows.k, NAMES.len());
        assert_eq!(rows.x.len(), rows.len() * rows.k);
        assert!((0..NAMES.len()).all(|i| group(i) != "Extra signals"));
        assert_eq!(rows.day[0] as usize, WARMUP);
    }
}

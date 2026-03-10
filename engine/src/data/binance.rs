//! Daily candles and funding rates from Binance's public endpoints.

use anyhow::{Context, Result};
use serde_json::Value;

use super::{Http, num};
use crate::store::{Candle, Positioning};
use crate::util::{DAY_MS, day_of_ms, last_closed_day, now_ms};

/// The public mirror first, then the main exchange address.
const SPOT: [&str; 2] = ["https://data-api.binance.vision", "https://api.binance.com"];
const FUTURES: &str = "https://fapi.binance.com";
const PAGE: usize = 1000;

async fn spot(http: &Http, path: &str, query: &[(&str, String)]) -> Result<Value> {
    let mut last = None;
    for host in SPOT {
        match http.json(&format!("{host}{path}"), query).await {
            Ok(v) => return Ok(v),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap())
}

fn parse_candle(row: &Value) -> Result<Candle> {
    let at = |i: usize| row.get(i).with_context(|| format!("candle has no column {i}"));
    Ok(Candle {
        day: day_of_ms(num(at(0)?)? as i64),
        open: num(at(1)?)?,
        high: num(at(2)?)?,
        low: num(at(3)?)?,
        close: num(at(4)?)?,
        volume: num(at(5)?)?,
        quote_volume: num(at(7)?)?,
        taker_base: num(at(9)?)?,
    })
}

/// All closed daily candles from `from_day` (or the coin's first day) until yesterday.
pub async fn daily_candles(http: &Http, pair: &str, from_day: Option<i64>) -> Result<Vec<Candle>> {
    let last = last_closed_day();
    let mut start = from_day.unwrap_or(17_167); // 2017-01-01, before any Binance pair existed
    let mut out: Vec<Candle> = Vec::new();
    while start <= last {
        let page = spot(
            http,
            "/api/v3/klines",
            &[
                ("symbol", pair.to_string()),
                ("interval", "1d".into()),
                ("limit", PAGE.to_string()),
                ("startTime", (start * DAY_MS).to_string()),
            ],
        )
        .await?;
        let rows = page.as_array().context("candle reply is not a list")?;
        for row in rows {
            let candle = parse_candle(row)?;
            if candle.day <= last {
                out.push(candle);
            }
        }
        if rows.len() < PAGE {
            break;
        }
        start = day_of_ms(num(&rows[rows.len() - 1][0])? as i64) + 1;
    }
    Ok(out)
}

/// Binance answers code -1121 when it does not know a pair.
pub fn is_unknown_pair(e: &anyhow::Error) -> bool {
    e.to_string().contains("-1121")
}

/// Today's candle, which is still moving. Only for drawing, never for the model.
pub async fn live_candle(http: &Http, pair: &str) -> Result<Candle> {
    let page = spot(
        http,
        "/api/v3/klines",
        &[("symbol", pair.to_string()), ("interval", "1d".into()), ("limit", "1".into())],
    )
    .await?;
    parse_candle(page.get(0).context("no live candle")?)
}

/// Every funding payment since `from_ms`: (time in ms, rate).
pub async fn funding_rates(
    http: &Http,
    pair: &str,
    from_ms: Option<i64>,
) -> Result<Vec<(i64, f64)>> {
    let mut start = from_ms.unwrap_or(1_567_296_000_000); // 2019-09-01, when the futures market opened
    let mut out = Vec::new();
    while start < now_ms() {
        let page = http
            .json(
                &format!("{FUTURES}/fapi/v1/fundingRate"),
                &[
                    ("symbol", pair.to_string()),
                    ("limit", PAGE.to_string()),
                    ("startTime", start.to_string()),
                ],
            )
            .await?;
        let rows = page.as_array().context("funding reply is not a list")?;
        for row in rows {
            let time = num(&row["fundingTime"])? as i64;
            out.push((time, num(&row["fundingRate"])?));
            start = time + 1;
        }
        if rows.len() < PAGE {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_binance_text_numbers() {
        let row = serde_json::json!([
            1502928000000i64, "4261.48", "4485.39", "4200.74", "4285.08", "795.15",
            1503014399999i64, "3454770.05", 3427, "616.24", "2678216.40", "0"
        ]);
        let c = parse_candle(&row).unwrap();
        assert_eq!(c.day, 17_395);
        assert_eq!(c.close, 4285.08);
        assert_eq!(c.quote_volume, 3454770.05);
        assert_eq!(c.taker_base, 616.24);
        assert!(parse_candle(&serde_json::json!([1])).is_err());
    }
}

/// Variance of each day measured from its 24 hourly candles: the sum of their Garman-Klass
/// variances. Only complete days from `from_day` (or the coin's first day) are returned. The
/// price range uses it, because 24 candles measure a day's swings better than one.
pub async fn hourly_variance(http: &Http, pair: &str, from_day: Option<i64>) -> Result<Vec<(i64, f64)>> {
    const HOUR_MS: i64 = 3_600_000;
    let last = last_closed_day();
    let mut start = from_day.unwrap_or(17_167) * DAY_MS;
    if start > last * DAY_MS {
        return Ok(vec![]);
    }
    let mut days: std::collections::BTreeMap<i64, (f64, u32)> = Default::default();
    loop {
        let page = spot(
            http,
            "/api/v3/klines",
            &[
                ("symbol", pair.to_string()),
                ("interval", "1h".into()),
                ("limit", PAGE.to_string()),
                ("startTime", start.to_string()),
            ],
        )
        .await?;
        let rows = page.as_array().context("candle reply is not a list")?;
        for row in rows {
            let c = parse_candle(row)?;
            if c.day > last || !(c.low > 0.0 && c.open > 0.0) {
                continue;
            }
            let (hl, co) = ((c.high / c.low).ln(), (c.close / c.open).ln());
            let gk = 0.5 * hl * hl - (2.0 * 2f64.ln() - 1.0) * co * co;
            let day = days.entry(c.day).or_default();
            day.0 += gk.max(0.0);
            day.1 += 1;
        }
        if rows.len() < PAGE {
            break;
        }
        start = num(&rows[rows.len() - 1][0])? as i64 + HOUR_MS;
    }
    Ok(days.into_iter().filter(|(_, (_, n))| *n == 24).map(|(d, (v, _))| (d, v.max(1e-7))).collect())
}

/// Open interest and the long/short account ratio for the last 30 days, the most Binance keeps.
/// A reply stamped at 00:00 UTC describes the close of the day before.
pub async fn positioning(http: &Http, pair: &str) -> Result<Vec<Positioning>> {
    let query = [("symbol", pair.to_string()), ("period", "1d".to_string()), ("limit", "30".to_string())];
    let interest = http.json(&format!("{FUTURES}/futures/data/openInterestHist"), &query).await?;
    let ratio = http.json(&format!("{FUTURES}/futures/data/globalLongShortAccountRatio"), &query).await?;
    let mut days: std::collections::BTreeMap<i64, Positioning> = Default::default();
    let day_of = |row: &Value| -> Result<i64> { Ok(day_of_ms(num(&row["timestamp"])? as i64) - 1) };
    for row in interest.as_array().context("open interest reply is not a list")? {
        let day = day_of(row)?;
        let p = days.entry(day).or_insert(Positioning { day, ..Default::default() });
        p.open_interest = num(&row["sumOpenInterest"]).ok();
        p.open_interest_usd = num(&row["sumOpenInterestValue"]).ok();
    }
    for row in ratio.as_array().context("long/short reply is not a list")? {
        let day = day_of(row)?;
        let p = days.entry(day).or_insert(Positioning { day, ..Default::default() });
        p.long_short = num(&row["longShortRatio"]).ok();
    }
    let last = last_closed_day();
    Ok(days.into_values().filter(|p| p.day <= last).collect())
}

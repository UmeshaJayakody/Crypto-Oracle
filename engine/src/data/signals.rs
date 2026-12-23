//! Market signals from outside the crypto exchanges, for the experiments: options volatility
//! (Deribit), stablecoin supply (DefiLlama) and Bitcoin ETF flows (Farside) are downloaded here.
//! The S&P 500, the Nasdaq and the dollar index come from FRED (the St. Louis Fed), whose servers
//! do not answer this program; they were saved once from its CSV download pages
//! (fred.stlouisfed.org/graph/fredgraph.csv?id=SP500, NASDAQCOM and DTWEXBGS).
//!
//! Each is saved as one number per calendar day. Features decide how late each one is known.

use anyhow::{Context, Result, bail};

use super::{Http, num};
use crate::util::{DAY_MS, day_of_ms, last_closed_day, now_ms};

/// The names the series are saved under, with where they come from.
pub const DVOL_BTC: &str = "dvol-btc";
pub const STABLECOINS: &str = "stablecoins";
pub const SP500: &str = "sp500";
pub const NASDAQ: &str = "nasdaq";
pub const DOLLAR: &str = "dollar";
pub const ETF_FLOWS: &str = "etf-flows";
pub const ALL: [&str; 6] = [DVOL_BTC, STABLECOINS, SP500, NASDAQ, DOLLAR, ETF_FLOWS];

/// Day number of a calendar date (days since 1970-01-01).
pub fn day_from_ymd(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Bitcoin's 30-day implied volatility index from Deribit options, in percent a year.
/// Each daily candle closes at 00:00 UTC, so a day's value is known at its close.
pub async fn dvol(http: &Http, currency: &str, from_day: Option<i64>) -> Result<Vec<(i64, f64)>> {
    let last = last_closed_day();
    let start = from_day.unwrap_or(18_628) * DAY_MS; // 2021-01-01; the index begins in March 2021
    let mut end = now_ms();
    let mut out = vec![];
    while end > start {
        let reply = http
            .json(
                "https://www.deribit.com/api/v2/public/get_volatility_index_data",
                &[
                    ("currency", currency.to_string()),
                    ("start_timestamp", start.to_string()),
                    ("end_timestamp", end.to_string()),
                    ("resolution", "1D".to_string()),
                ],
            )
            .await?;
        let result = &reply["result"];
        for row in result["data"].as_array().context("volatility reply has no data")? {
            let day = day_of_ms(num(&row[0])? as i64);
            if day <= last {
                out.push((day, num(&row[4])?));
            }
        }
        match result["continuation"].as_i64() {
            Some(next) if next < end => end = next,
            _ => break,
        }
    }
    out.sort_by_key(|r| r.0);
    out.dedup_by_key(|r| r.0);
    Ok(out)
}

/// Total value of all US-dollar stablecoins, in dollars. A point stamped at 00:00 UTC is a
/// snapshot of the day before, so it is saved on that day.
pub async fn stablecoins(http: &Http) -> Result<Vec<(i64, f64)>> {
    let reply = http.json("https://stablecoins.llama.fi/stablecoincharts/all", &[]).await?;
    let last = last_closed_day();
    let mut out = vec![];
    for point in reply.as_array().context("stablecoin reply is not a list")? {
        let day = num(&point["date"])? as i64 / 86_400 - 1;
        if let Ok(v) = num(&point["totalCirculating"]["peggedUSD"])
            && day <= last
            && v > 0.0
        {
            out.push((day, v));
        }
    }
    Ok(out)
}

/// Net money into all US spot Bitcoin ETFs per trading day, in millions of dollars.
pub async fn etf_flows(http: &Http) -> Result<Vec<(i64, f64)>> {
    let page = http.text("https://farside.co.uk/bitcoin-etf-flow-all-data/", &[]).await?;
    let rows = parse_etf_table(&page);
    if rows.len() < 100 {
        bail!("the ETF flow table was not found on the page");
    }
    Ok(rows)
}

fn parse_etf_table(page: &str) -> Vec<(i64, f64)> {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let strip = |cell: &str| -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for ch in cell.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag => out.push(c),
                _ => {}
            }
        }
        out.replace("&nbsp;", " ").trim().to_string()
    };
    let mut out = vec![];
    for row in page.split("<tr").skip(1) {
        let row = row.split("</tr>").next().unwrap_or("");
        let cells: Vec<String> = row.split("</td>").map(strip).filter(|c| !c.is_empty()).collect();
        let (Some(date), Some(total)) = (cells.first(), cells.last()) else { continue };
        let parts: Vec<&str> = date.split(' ').collect();
        let [d, mon, y] = parts.as_slice() else { continue };
        let (Ok(d), Some(m), Ok(y)) =
            (d.parse::<i64>(), MONTHS.iter().position(|x| x == mon), y.parse::<i64>())
        else {
            continue;
        };
        // Outflows are written in brackets: "(77.3)".
        let negative = total.starts_with('(');
        let Ok(v) = total.trim_matches(|c| c == '(' || c == ')').replace(',', "").parse::<f64>() else {
            continue;
        };
        out.push((day_from_ymd(y, m as i64 + 1, d), if negative { -v } else { v }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::civil;

    #[test]
    fn dates_turn_into_day_numbers() {
        assert_eq!(day_from_ymd(1970, 1, 1), 0);
        assert_eq!(day_from_ymd(2020, 1, 1), 18_262);
        for day in [17_395, 19_000, 20_445] {
            let (y, m, d) = civil(day);
            assert_eq!(day_from_ymd(y, m, d), day);
        }
    }

    #[test]
    fn etf_outflows_in_brackets_are_negative() {
        let page = "<table><tr><th>Date</th><th>Total</th></tr>\
            <tr><td><span>11 Jan 2024</span></td><td>111.7</td><td>655.3</td></tr>\
            <tr><td>22 Dec 2026</td><td>8.3</td><td>(1,077.3)</td></tr>\
            <tr><td>Total</td><td>48,844</td></tr></table>";
        assert_eq!(parse_etf_table(page), vec![(19_733, 655.3), (20_809, -1077.3)]);
    }
}


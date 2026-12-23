//! Public market data. Every source here is free and needs no account or key.

pub mod binance;
pub mod coingecko;
pub mod fear_greed;
pub mod rss;
pub mod signals;

use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

use crate::coins::CoinDef;
use crate::store::Store;

/// A reply that was not a success.
#[derive(Debug)]
pub struct BadReply {
    pub status: u16,
    url: String,
    body: String,
}

impl std::error::Error for BadReply {}

impl std::fmt::Display for BadReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Web pages sent instead of data (such as "Just a moment..." checks) say nothing useful.
        match self.body.trim_start().starts_with('<') {
            true => write!(f, "{} answered {}", self.url, self.status),
            false => write!(f, "{} answered {}: {}", self.url, self.status, self.body.trim()),
        }
    }
}

/// The web status behind an error, if the other side replied at all.
pub fn status_of(e: &anyhow::Error) -> Option<u16> {
    e.downcast_ref::<BadReply>().map(|b| b.status)
}

/// One shared web client with polite retries.
#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
}

impl Http {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent("market-data-client/1.0")
            .timeout(Duration::from_secs(40))
            .connect_timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self { client })
    }

    /// Tries up to four times. For background downloads.
    pub async fn text(&self, url: &str, query: &[(&str, String)]) -> Result<String> {
        self.fetch(url, query, 4).await
    }


    /// Tries once. For requests a person is waiting on, where a saved copy is better than a
    /// long wait.
    pub async fn text_once(&self, url: &str, query: &[(&str, String)]) -> Result<String> {
        self.fetch(url, query, 1).await
    }

    async fn fetch(&self, url: &str, query: &[(&str, String)], tries: u32) -> Result<String> {
        let mut last = anyhow!("no attempt made");
        for attempt in 0..tries {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(700 << attempt)).await;
            }
            match self.client.get(url).query(query).send().await {
                Ok(reply) => {
                    let status = reply.status();
                    if status.is_success() {
                        return Ok(reply.text().await?);
                    }
                    let body = reply.text().await.unwrap_or_default().chars().take(200).collect();
                    last = BadReply { status: status.as_u16(), url: url.into(), body }.into();
                    // Only "busy" and "server broken" are worth another try.
                    if status.as_u16() != 429 && !status.is_server_error() {
                        break;
                    }
                }
                Err(e) => last = anyhow::Error::new(e).context(url.to_string()),
            }
        }
        Err(last)
    }

    pub async fn json(&self, url: &str, query: &[(&str, String)]) -> Result<Value> {
        Ok(serde_json::from_str(&self.text(url, query).await?)?)
    }

    pub async fn json_once(&self, url: &str, query: &[(&str, String)]) -> Result<Value> {
        Ok(serde_json::from_str(&self.text_once(url, query).await?)?)
    }
}

/// Binance sends most numbers as text.
pub(crate) fn num(v: &Value) -> Result<f64> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| anyhow!("bad number {n}")),
        Value::String(s) => Ok(s.parse()?),
        other => bail!("expected a number, got {other}"),
    }
}

#[derive(Debug, Default)]
pub struct SyncReport {
    pub candles: usize,
    pub funding: usize,
    pub fear_greed: usize,
    /// Days of hourly variance and of futures positions saved.
    pub hourly: usize,
    pub positioning: usize,
    /// Days of outside signals saved: options volatility, stablecoins, stocks, ETF flows.
    pub signals: usize,
    pub problems: Vec<String>,
}

/// Brings prices, funding rates and Fear & Greed up to the last closed day.
pub async fn sync(store: &Store, http: &Http, coins: &[CoinDef]) -> Result<SyncReport> {
    let pairs: Vec<&'static str> = coins.iter().map(|c| c.pair).collect();
    let mut report = sync_pairs(store, http, &pairs).await?;
    let mut jobs = tokio::task::JoinSet::new();
    let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    for &pair in &pairs {
        let from = match store.last_hourly_day(pair)? {
            Some(day) => Some(day + 1),
            None => import_hourly(store, pair)?.map(|day| day + 1),
        };
        let (http, gate) = (http.clone(), gate.clone());
        jobs.spawn(async move {
            let _slot = gate.acquire_owned().await;
            let hourly = binance::hourly_variance(&http, pair, from).await;
            let positions = binance::positioning(&http, pair).await;
            (pair, hourly, positions)
        });
    }
    while let Some(done) = jobs.join_next().await {
        let (pair, hourly, positions) = done?;
        match hourly {
            Ok(rows) => report.hourly += store.save_hourly_variance(pair, &rows)?,
            Err(e) => report.problems.push(format!("{pair} hourly prices: {e}")),
        }
        // Positions are only collected for later tests, so a failure is logged, not shown.
        match positions {
            Ok(rows) => report.positioning += store.save_positioning(pair, &rows)?,
            Err(e) => tracing::warn!("{pair} open interest: {e}"),
        }
    }
    Ok(report)
}

/// Prices of the extra coins the strength model also learns from. Each is downloaded in full
/// once; after that only the ones still trading are updated. Their problems are logged, not
/// shown, because the tested coins do not depend on them.
pub async fn sync_extra(store: &Store, http: &Http) -> Result<SyncReport> {
    let recent = crate::util::last_closed_day() - 7;
    let mut pairs = vec![];
    for &pair in &crate::coins::EXTRA_PAIRS {
        if store.last_candle_day(pair)?.is_none_or(|d| d >= recent) {
            pairs.push(pair);
        }
    }
    let report = sync_pairs(store, http, &pairs).await?;
    for p in &report.problems {
        tracing::warn!("extra coin: {p}");
    }
    Ok(report)
}

/// Market signals from outside the exchanges, for the experiments only: none of them improved
/// the model, so the daily download leaves them out. A source that fails keeps its history.
pub async fn sync_signals(store: &Store, http: &Http, report: &mut SyncReport) -> Result<()> {
    use signals::*;
    let from = store.last_series_day(DVOL_BTC)?.map(|d| d + 1);
    // The S&P 500, Nasdaq and dollar series come from FRED, which does not answer this program;
    // they were saved once from its CSV download pages (see signals.rs).
    let (dvol, coins, etf) = tokio::join!(dvol(http, "BTC", from), stablecoins(http), etf_flows(http));
    for (name, rows) in [(DVOL_BTC, dvol), (STABLECOINS, coins), (ETF_FLOWS, etf)] {
        match rows {
            Ok(rows) => report.signals += store.save_series(name, &rows)?,
            Err(e) => report.problems.push(format!("{name} signal: {e:#}")),
        }
    }
    Ok(())
}

/// Moves hourly variance saved by the earlier experiment into its table, so it is not downloaded
/// again. Returns the last day imported.
fn import_hourly(store: &Store, pair: &str) -> Result<Option<i64>> {
    let Some(doc) = store.document(&format!("experiment-hourly-{pair}"))? else { return Ok(None) };
    let rows: Vec<(i64, f64)> = serde_json::from_str(&doc.body)?;
    store.save_hourly_variance(pair, &rows)?;
    Ok(rows.last().map(|r| r.0))
}

/// The same as `sync`, for Binance pairs the app does not know by name (used by experiments).
pub async fn sync_pairs(store: &Store, http: &Http, pairs: &[&'static str]) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let mut jobs = tokio::task::JoinSet::new();
    let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    for &pair in pairs {
        // The last saved day is read again, in case it was saved a moment too early.
        let from_candle = store.last_candle_day(pair)?;
        let from_funding = store.last_funding_time(pair)?.map(|t| t + 1);
        let (http, gate) = (http.clone(), gate.clone());
        jobs.spawn(async move {
            let _slot = gate.acquire_owned().await;
            let candles = binance::daily_candles(&http, pair, from_candle).await;
            let funding = binance::funding_rates(&http, pair, from_funding).await;
            (pair, candles, funding)
        });
    }
    while let Some(done) = jobs.join_next().await {
        let (pair, candles, funding) = done?;
        match candles {
            Ok(rows) => report.candles += store.save_candles(pair, &rows)?,
            Err(e) => report.problems.push(format!("{pair} prices: {e}")),
        }
        match funding {
            Ok(rows) => report.funding += store.save_funding(pair, &rows)?,
            Err(e) => report.problems.push(format!("{pair} funding: {e}")),
        }
    }
    match fear_greed::history(http).await {
        Ok(rows) => report.fear_greed = store.save_fear_greed(&rows)?,
        Err(e) => report.problems.push(format!("Fear & Greed: {e}")),
    }
    Ok(report)
}

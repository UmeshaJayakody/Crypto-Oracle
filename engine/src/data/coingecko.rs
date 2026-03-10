//! Market tables, coin details and currency rates from CoinGecko.
//!
//! The free tier allows only a few calls a minute, so every reply is saved. When CoinGecko is
//! busy or offline, the last saved reply is used instead.

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};

use super::{Http, status_of};
use crate::problem::Problem;
use crate::store::Store;
use crate::util::now_ms;

const API: &str = "https://api.coingecko.com/api/v3";

#[derive(Clone)]
pub struct Gecko {
    http: Http,
    store: Arc<Store>,
    last: Arc<Mutex<Option<Health>>>,
}

/// Whether the last request worked, a short note, and when it was (ms).
pub type Health = (bool, String, i64);

impl Gecko {
    pub fn new(http: Http, store: Arc<Store>) -> Self {
        Self { http, store, last: Arc::default() }
    }

    pub fn health(&self) -> Option<Health> {
        self.last.lock().unwrap().clone()
    }

    /// Fresh data if the saved copy is older than `max_age` seconds, else the saved copy.
    /// On failure the saved copy is returned whatever its age.
    async fn get(&self, path: &str, query: &[(&str, String)], max_age: i64) -> Result<Value> {
        let text: Vec<String> = query.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let key = format!("coingecko:{path}?{}", text.join("&"));
        let saved = self.store.document(&key)?;
        if let Some(doc) = &saved
            && now_ms() - doc.saved_at < max_age * 1000
        {
            return Ok(serde_json::from_str(&doc.body)?);
        }
        let reply = self.http.json_once(&format!("{API}{path}"), query).await;
        let reply = reply.map_err(|e| match status_of(&e) {
            Some(429) => anyhow!("CoinGecko's free limit is used up for the moment. Try again in a minute."),
            _ => e,
        });
        *self.last.lock().unwrap() = Some(match &reply {
            // "Not found" is a proper answer too.
            Err(e) if status_of(e) != Some(404) => (false, format!("{e:#}"), now_ms()),
            _ => (true, "Up to date".into(), now_ms()),
        });
        match reply {
            Ok(fresh) => {
                self.store.save_document(&key, &fresh.to_string())?;
                Ok(fresh)
            }
            Err(e) => match saved {
                Some(doc) => {
                    tracing::warn!("CoinGecko {path}: {e}; using the saved copy");
                    Ok(serde_json::from_str(&doc.body)?)
                }
                None => Err(e),
            },
        }
    }

    /// The 100 largest coins, with 7-day price lines.
    pub async fn markets(&self, currency: &str) -> Result<Vec<Value>> {
        let reply = self
            .get(
                "/coins/markets",
                &[
                    ("vs_currency", currency.to_string()),
                    ("order", "market_cap_desc".into()),
                    ("per_page", "100".into()),
                    ("page", "1".into()),
                    ("sparkline", "true".into()),
                    ("price_change_percentage", "1h,24h,7d".into()),
                ],
                60,
            )
            .await?;
        Ok(reply.as_array().context("market list is not a list")?.clone())
    }

    pub async fn global(&self) -> Result<Value> {
        Ok(self.get("/global", &[], 180).await?["data"].clone())
    }

    pub async fn search(&self, text: &str) -> Result<Value> {
        let reply =
            self.get("/search", &[("query", text.trim().to_lowercase())], 24 * 3600).await?;
        let coins = reply["coins"].as_array().cloned().unwrap_or_default();
        Ok(Value::Array(coins.into_iter().take(10).collect()))
    }

    pub async fn coin(&self, id: &str) -> Result<Value> {
        // Most coins people open are in the market table, which saves a request.
        let table = self.markets("usd").await.unwrap_or_default();
        if let Some(c) = table.into_iter().find(|c| c["id"] == id) {
            return Ok(json!({
                "id": c["id"],
                "name": c["name"],
                "symbol": c["symbol"].as_str().unwrap_or("").to_uppercase(),
                "image": c["image"],
                "market_cap_rank": c["market_cap_rank"],
                "current_price": { "usd": c["current_price"] },
                "market_cap": { "usd": c["market_cap"] },
                "total_volume": { "usd": c["total_volume"] },
                "price_change_24h": c["price_change_percentage_24h_in_currency"],
                "price_change_7d": c["price_change_percentage_7d_in_currency"],
            }));
        }
        let off = || "false".to_string();
        let d = self
            .get(
                &format!("/coins/{id}"),
                &[
                    ("localization", off()),
                    ("tickers", off()),
                    ("market_data", "true".into()),
                    ("community_data", off()),
                    ("developer_data", off()),
                ],
                180,
            )
            .await
            .map_err(|e| match status_of(&e) {
                Some(404) => Problem::new(404, "CoinGecko does not know this coin.").into(),
                _ => e,
            })?;
        let m = &d["market_data"];
        Ok(json!({
            "id": d["id"],
            "name": d["name"],
            "symbol": d["symbol"].as_str().unwrap_or("").to_uppercase(),
            "image": d["image"]["large"],
            "market_cap_rank": d["market_cap_rank"],
            "current_price": m["current_price"],
            "market_cap": m["market_cap"],
            "total_volume": m["total_volume"],
            "price_change_24h": m["price_change_percentage_24h"],
            "price_change_7d": m["price_change_percentage_7d"],
        }))
    }

    /// Four-hour candles of the last 30 days, for coins that Binance does not trade.
    pub async fn recent_candles(&self, id: &str) -> Result<Vec<[f64; 5]>> {
        let reply = self
            .get(
                &format!("/coins/{id}/ohlc"),
                &[("vs_currency", "usd".into()), ("days", "30".into())],
                1800,
            )
            .await?;
        reply
            .as_array()
            .context("candle reply is not a list")?
            .iter()
            .map(|row| {
                let mut out = [0.0; 5];
                for (i, v) in out.iter_mut().enumerate() {
                    *v = super::num(&row[i])?;
                }
                Ok(out)
            })
            .collect()
    }

    /// How many units of `currency` one US dollar buys.
    pub async fn usd_rate(&self, currency: &str) -> Result<f64> {
        let currency = currency.to_lowercase();
        if currency == "usd" {
            return Ok(1.0);
        }
        let rates = self.get("/exchange_rates", &[], 3600).await?;
        let value = |code: &str| rates["rates"][code]["value"].as_f64().filter(|v| *v > 0.0);
        let usd = value("usd").context("no US dollar rate")?;
        let other = value(&currency).with_context(|| format!("no rate for {currency}"))?;
        Ok(other / usd)
    }
}

//! Choices the person made in the app: settings and the watchlist.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::store::Store;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Lower-case code, for example "usd" or "lkr".
    pub currency: String,
    /// For example "Asia/Colombo".
    pub timezone: String,
    /// "24h" or "12h".
    pub time_format: String,
    /// Past days shown on the price chart.
    pub history_days: u32,
    /// Future days drawn on the price chart, up to 30.
    pub forecast_days: u32,
    /// How far back the news list goes.
    pub news_hours: u32,
    /// Draw three example paths on the chart.
    pub show_examples: bool,
    /// Draw earlier forecasts on the chart.
    pub show_past: bool,
    /// Money in the trading account, in `currency`, for the position sizes on the Signals page.
    pub account_size: f64,
    /// Share of the account to lose if a trade plan's stop is hit, in percent.
    pub risk_pct: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            currency: "usd".into(),
            timezone: "Asia/Colombo".into(),
            time_format: "24h".into(),
            history_days: 90,
            forecast_days: 30,
            news_hours: 24,
            show_examples: true,
            show_past: false,
            account_size: 1000.0,
            risk_pct: 1.0,
        }
    }
}

pub fn is_currency(code: &str) -> bool {
    (3..=5).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase())
}

impl Settings {
    fn check(&self) -> Result<()> {
        ensure!(is_currency(&self.currency), "unknown currency: {}", self.currency);
        let zone = |b: u8| b.is_ascii_alphanumeric() || b"/_+-".contains(&b);
        ensure!(
            (1..=40).contains(&self.timezone.len()) && self.timezone.bytes().all(zone),
            "unknown time zone"
        );
        ensure!(["24h", "12h"].contains(&self.time_format.as_str()), "unknown time format");
        ensure!((7..=3000).contains(&self.history_days), "past days must be 7 to 3000");
        ensure!((1..=30).contains(&self.forecast_days), "forecast days must be 1 to 30");
        ensure!((1..=168).contains(&self.news_hours), "news hours must be 1 to 168");
        ensure!(
            self.account_size.is_finite() && self.account_size > 0.0 && self.account_size <= 1e12,
            "the account size must be a positive amount"
        );
        ensure!((0.1..=5.0).contains(&self.risk_pct), "the risk per trade must be 0.1% to 5%");
        Ok(())
    }

    pub fn load(store: &Store) -> Result<Self> {
        let saved = store.document("settings")?;
        Ok(saved.and_then(|d| serde_json::from_str(&d.body).ok()).unwrap_or_default())
    }

    pub fn save(&self, store: &Store) -> Result<()> {
        self.check()?;
        store.save_document("settings", &serde_json::to_string(self)?)
    }
}

/// Shown until the person changes the list.
const FIRST_WATCHLIST: [&str; 5] = ["bitcoin", "ethereum", "solana", "ripple", "cardano"];

pub fn is_coin_id(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && id != "."
        && id != ".."
}

pub fn watchlist(store: &Store) -> Result<Vec<String>> {
    if store.document("watchlist-saved")?.is_none() {
        return Ok(FIRST_WATCHLIST.map(String::from).to_vec());
    }
    let conn = store.lock();
    let mut q = conn.prepare_cached("SELECT coin_id FROM watchlist ORDER BY position")?;
    let rows = q.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_watchlist(store: &Store, ids: &[String]) -> Result<()> {
    ensure!(ids.len() <= 50, "the watchlist can hold 50 coins");
    for id in ids {
        ensure!(is_coin_id(id), "not a coin id: {id}");
    }
    {
        let mut conn = store.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM watchlist", [])?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute("INSERT OR IGNORE INTO watchlist VALUES(?1,?2)", (id, i as i64))?;
        }
        tx.commit()?;
    }
    store.save_document("watchlist-saved", "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_checked_and_remembered() {
        let store = Store::in_memory().unwrap();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
        let mine = Settings { currency: "lkr".into(), forecast_days: 7, ..Settings::default() };
        mine.save(&store).unwrap();
        assert_eq!(Settings::load(&store).unwrap(), mine);
        assert!(Settings { forecast_days: 99, ..mine.clone() }.save(&store).is_err());
        assert!(Settings { timezone: "<script>".into(), ..mine.clone() }.save(&store).is_err());
        assert_eq!(Settings::load(&store).unwrap(), mine);
    }

    #[test]
    fn watchlist_can_be_emptied() {
        let store = Store::in_memory().unwrap();
        assert_eq!(watchlist(&store).unwrap().len(), 5);
        save_watchlist(&store, &["tron".into(), "bitcoin".into(), "tron".into()]).unwrap();
        assert_eq!(watchlist(&store).unwrap(), ["tron", "bitcoin"]);
        save_watchlist(&store, &[]).unwrap();
        assert!(watchlist(&store).unwrap().is_empty());
        assert!(save_watchlist(&store, &["../x".into()]).is_err());
    }
}

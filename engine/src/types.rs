//! Writes the TypeScript types of every API reply, so the pages can never drift from the engine.

use ts_rs::{Config, TS};

use crate::api::*;
use crate::eval::gate::Experiment;
use crate::eval::metrics::Score;
use crate::eval::range_test::{RangeReport, YearHeld};
use crate::eval::report::{BacktestReport, Bucket, DirectionReport, NamedScore, YearScore};
use crate::forecast::{Call, CoinForecast, Confidence, DayRange, Driver, Volatility};
use crate::ledger::{LiveLine, LiveRecord, PastForecast};
use crate::news::{NewsCounts, NewsItem, NewsScore};
use crate::service::{History, PriceDay, SourceStatus, Stage, SystemStatus};
use crate::settings::Settings;

/// Where the file belongs, seen from the engine folder.
pub const FILE: &str = "../frontend/lib/engine-types.ts";

pub fn typescript() -> String {
    let cfg = Config::new().with_large_int("number");
    let mut out = String::from(
        "// Made by the Rust engine from its own types. Do not edit: run `oracle types` instead.\n",
    );
    macro_rules! add {
        ($($t:ty),* $(,)?) => { $( out.push_str(&format!("\nexport {}\n", <$t>::decl(&cfg))); )* };
    }
    add!(
        Score, Confidence, Call, DayRange, Driver, Volatility, CoinForecast, ForecastList,
        ForecastView, PastForecast, NamedScore, Bucket, YearScore, DirectionReport, YearHeld,
        RangeReport, BacktestReport, LiveLine, LiveRecord, Experiment, TrackRecord, MarketCoin,
        MarketList, GlobalStats, CoinHit, CoinInfo, PriceDay, History, NewsScore, NewsItem,
        NewsCounts, FearGreed, Settings, SourceStatus, Stage, SystemStatus,
    );
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pages_use_the_current_types() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(super::FILE);
        let saved = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
        assert!(saved == super::typescript(), "run `oracle types` to refresh engine-types.ts");
    }
}

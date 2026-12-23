//! The running app: keeps prices, news and forecasts up to date and answers questions.
//! The web server and the Claude Code connector both use it.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::coins::{self, CORE};
use crate::data::coingecko::Gecko;
use crate::data::{self, Http, binance, rss};
use crate::eval::report::{self, BacktestReport};
use crate::features::Rows;
use crate::forecast::{CoinForecast, CoinName, Engine, MODEL};
use crate::market::{Coin, Market};
use crate::news::{self, NewsCounts};
use crate::problem::Problem;
use crate::store::{Candle, Store};
use crate::util::{DAY_MS, day_label, day_of_ms, iso_ms, last_closed_day, now_ms};
use crate::trades::{self, TradeSignal};
use crate::{ledger, settings};

/// The accuracy test is repeated after this many days.
const BACKTEST_DAYS: i64 = 30;
const NEWS_EVERY: Duration = Duration::from_secs(600);
const NEWS_PAUSE_MS: i64 = 5 * 60_000;
const TIED: &str = "This coin is tied to another price and hardly moves, so there is nothing to forecast.";

/// Forecasts of all tested coins for one day.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct ForecastSet {
    #[ts(type = "number")]
    pub as_of_day: i64,
    pub as_of: String,
    pub made_at: String,
    pub model: String,
    pub coins: Vec<CoinForecast>,
    /// Today's signals with their trade plans.
    #[serde(default)]
    pub signals: Vec<TradeSignal>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct SourceStatus {
    pub name: String,
    pub ok: bool,
    /// What went wrong, or a short "what came in".
    pub detail: String,
    pub checked_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Forecasts are up to date.
    Ready,
    /// New data is being downloaded or a model is being trained.
    Working,
    /// The last update failed; older forecasts may still be shown.
    Problem,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct SystemStatus {
    pub stage: Stage,
    pub message: String,
    pub model: String,
    /// Last closed day used by the forecasts on screen.
    pub as_of: Option<String>,
    pub forecasts_made_at: Option<String>,
    pub backtest_made_at: Option<String>,
    pub sources: Vec<SourceStatus>,
    pub news: NewsCounts,
    pub database_mb: f64,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct PriceDay {
    /// UTC date.
    pub time: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct History {
    pub coin_id: String,
    /// The currency the prices are really in.
    pub currency: String,
    pub source: String,
    pub candles: Vec<PriceDay>,
    /// True when the last candle is today's and still moving.
    pub live: bool,
}

struct Progress {
    stage: Stage,
    message: String,
}

pub struct App {
    pub store: Arc<Store>,
    pub gecko: Gecko,
    http: Http,
    engine: RwLock<Option<Arc<Engine>>>,
    forecasts: RwLock<Option<Arc<ForecastSet>>>,
    updating: tokio::sync::Mutex<()>,
    progress: Mutex<Progress>,
    sources: Mutex<BTreeMap<String, SourceStatus>>,
    live: Mutex<HashMap<String, (Instant, Candle)>>,
}

impl App {
    pub fn open(store: Arc<Store>) -> Result<Arc<Self>> {
        let http = Http::new()?;
        // Yesterday's forecasts are shown at once while new ones are being made.
        let saved = store
            .document("forecasts")?
            .and_then(|d| serde_json::from_str::<ForecastSet>(&d.body).ok())
            .filter(|f| f.model == MODEL);
        Ok(Arc::new(Self {
            gecko: Gecko::new(http.clone(), store.clone()),
            store,
            http,
            engine: RwLock::new(None),
            forecasts: RwLock::new(saved.map(Arc::new)),
            updating: tokio::sync::Mutex::new(()),
            progress: Mutex::new(Progress { stage: Stage::Working, message: "Starting".into() }),
            sources: Mutex::default(),
            live: Mutex::default(),
        }))
    }

    // ---- staying up to date ------------------------------------------------

    /// Keeps everything fresh until the program ends.
    pub async fn run_forever(self: Arc<Self>) {
        let prices = async {
            loop {
                let pause = match self.update().await {
                    Ok(()) => 60, // cheap: `update` returns at once while nothing new has closed
                    Err(e) => {
                        tracing::error!("update failed: {e:#}");
                        self.say(Stage::Problem, format!("{e:#}"));
                        300
                    }
                };
                tokio::time::sleep(Duration::from_secs(pause)).await;
            }
        };
        let news = async {
            loop {
                self.refresh_news().await;
                tokio::time::sleep(NEWS_EVERY).await;
            }
        };
        tokio::join!(prices, news);
    }

    fn say(&self, stage: Stage, message: impl Into<String>) {
        let message = message.into();
        tracing::info!("{stage:?}: {message}");
        *self.progress.lock().unwrap() = Progress { stage, message };
    }

    fn note(&self, name: &str, problem: Option<String>, good: String) {
        let status = SourceStatus {
            name: name.into(),
            ok: problem.is_none(),
            detail: problem.unwrap_or(good),
            checked_at: iso_ms(now_ms()),
        };
        self.sources.lock().unwrap().insert(name.into(), status);
    }

    pub fn forecasts(&self) -> Option<Arc<ForecastSet>> {
        self.forecasts.read().unwrap().clone()
    }

    /// Downloads new prices and makes today's forecasts, unless that is already done.
    pub async fn update(self: &Arc<Self>) -> Result<()> {
        let _turn = self.updating.lock().await;
        let trained_for = self.engine.read().unwrap().as_ref().map(|e| e.as_of_day());
        if trained_for == Some(last_closed_day()) {
            return Ok(());
        }
        self.say(Stage::Working, "Downloading prices");
        let sync = data::sync(&self.store, &self.http, &CORE).await?;
        // The extra coins only help the strength model learn, so their problems are not shown.
        if let Err(e) = data::sync_extra(&self.store, &self.http).await {
            tracing::warn!("extra coins: {e:#}");
        }
        for (name, part) in [
            ("Binance prices", "prices"),
            ("Binance funding rates", "funding"),
            ("Fear & Greed index", "Fear & Greed"),
        ] {
            let bad: Vec<&str> =
                sync.problems.iter().filter(|p| p.contains(part)).map(|p| p.as_str()).collect();
            self.note(name, (!bad.is_empty()).then(|| bad.join("; ")), "Up to date".into());
        }
        let app = self.clone();
        tokio::task::spawn_blocking(move || app.compute()).await??;
        self.say(Stage::Ready, "Forecasts are up to date");
        Ok(())
    }

    fn compute(&self) -> Result<()> {
        let report = self.backtest(false)?;
        self.say(Stage::Working, "Training on the newest prices");
        let engine = Engine::train(&self.store, &report)?;
        let day = engine.as_of_day();
        let coins = engine.all()?;
        // Plans that ended free their coin for a new one.
        trades::settle(&self.store, &engine.market)?;
        let open = trades::open_plans(&self.store)?;
        let set = ForecastSet {
            as_of_day: day,
            as_of: day_label(day),
            made_at: iso_ms(now_ms()),
            model: MODEL.into(),
            signals: trades::today(&engine, &coins, &report, &open),
            coins,
        };
        // A forecast counts for the track record only if its result is still unknown.
        if day == last_closed_day() {
            ledger::record(&self.store, day, &set.coins)?;
            trades::record(&self.store, day, &set.signals)?;
        }
        ledger::settle(&self.store, &engine.market)?;
        self.store.save_document("forecasts", &serde_json::to_string(&set)?)?;
        *self.forecasts.write().unwrap() = Some(Arc::new(set));
        *self.engine.write().unwrap() = Some(Arc::new(engine));
        anyhow::ensure!(
            day == last_closed_day(),
            "the newest price saved is from {}; trying again soon",
            day_label(day)
        );
        Ok(())
    }

    /// The saved accuracy test, or a new one if it is missing, old or for another model.
    pub fn backtest(&self, again: bool) -> Result<BacktestReport> {
        if !again
            && let Some(doc) = self.store.document("backtest")?
            && now_ms() - doc.saved_at < BACKTEST_DAYS * DAY_MS
            && let Ok(saved) = serde_json::from_str::<BacktestReport>(&doc.body)
            && saved.model == MODEL
        {
            return Ok(saved);
        }
        self.say(Stage::Working, "Measuring the model on past data (about 2 minutes)");
        let market = Market::load(&self.store, &CORE)?;
        let wide = Market::load_wide(&self.store)?;
        let fresh = report::backtest(&market, &Rows::build(&market), &wide, &Rows::build(&wide), MODEL);
        self.store.save_document("backtest", &serde_json::to_string(&fresh)?)?;
        Ok(fresh)
    }

    pub fn saved_backtest(&self) -> Result<Option<BacktestReport>> {
        let doc = self.store.document("backtest")?;
        Ok(doc.and_then(|d| serde_json::from_str(&d.body).ok()))
    }

    /// The trained model, made first if the app has just started.
    pub async fn engine(self: &Arc<Self>) -> Result<Arc<Engine>> {
        if let Some(e) = self.engine.read().unwrap().clone() {
            return Ok(e);
        }
        let result = self.update().await;
        let trained = self.engine.read().unwrap().clone();
        match trained {
            Some(e) => Ok(e),
            None => Err(result.err().context("the model is not ready")?),
        }
    }

    pub async fn refresh_news(&self) -> usize {
        // The app and the Claude connector share the feeds' patience: at most one visit in 5 minutes.
        // Each visit saves what every feed answered, so the program that waits can show it too.
        type Seen = Vec<(String, Option<String>, String)>;
        let recent = self.store.document("news-fetched").ok().flatten();
        if let Some(doc) = recent.filter(|d| now_ms() - d.saved_at < NEWS_PAUSE_MS) {
            for (name, problem, detail) in serde_json::from_str::<Seen>(&doc.body).unwrap_or_default() {
                self.note(&name, problem, detail);
            }
            return 0;
        }
        if let Err(e) = self.store.save_document("news-fetched", "[]") {
            tracing::warn!("could not note the news visit: {e:#}");
        }
        let mut added = 0;
        let mut seen: Seen = vec![];
        for (source, result) in rss::fetch_all(&self.http).await {
            let saved = result.and_then(|items| {
                added += news::save(&self.store, &items)?;
                Ok(items.len())
            });
            let name = format!("News: {source}");
            let (problem, detail) = match saved {
                Ok(n) => (None, format!("{n} headlines in the feed")),
                Err(e) => (Some(format!("{e:#}")), String::new()),
            };
            self.note(&name, problem.clone(), detail.clone());
            seen.push((name, problem, detail));
        }
        if let Err(e) = self.store.save_document("news-fetched", &serde_json::to_string(&seen).unwrap_or_default()) {
            tracing::warn!("could not note the news visit: {e:#}");
        }
        added
    }

    // ---- answers -----------------------------------------------------------

    pub fn status(&self) -> Result<SystemStatus> {
        let forecasts = self.forecasts();
        let mut sources: Vec<SourceStatus> =
            self.sources.lock().unwrap().values().cloned().collect();
        if let Some((ok, detail, at)) = self.gecko.health() {
            sources.push(SourceStatus {
                name: "CoinGecko market data".into(),
                ok,
                detail,
                checked_at: iso_ms(at),
            });
        }
        let pages: i64 = self.store.lock().query_row(
            "SELECT page_count*page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |r| r.get(0),
        )?;
        let backtest = self.store.document("backtest")?;
        let progress = self.progress.lock().unwrap();
        Ok(SystemStatus {
            stage: progress.stage,
            message: progress.message.clone(),
            model: MODEL.into(),
            as_of: forecasts.as_ref().map(|f| f.as_of.clone()),
            forecasts_made_at: forecasts.as_ref().map(|f| f.made_at.clone()),
            backtest_made_at: backtest.map(|d| iso_ms(d.saved_at)),
            sources,
            news: news::counts(&self.store)?,
            database_mb: pages as f64 / 1e6,
        })
    }

    /// The asked currency and its rate per US dollar, or US dollars if the rate is unknown.
    pub async fn money(&self, currency: &str) -> (String, f64) {
        let code = currency.to_lowercase();
        if !settings::is_currency(&code) {
            return ("usd".into(), 1.0);
        }
        match self.gecko.usd_rate(&code).await {
            Ok(rate) => (code, rate),
            Err(e) => {
                tracing::warn!("no rate for {code}: {e:#}; showing US dollars");
                ("usd".into(), 1.0)
            }
        }
    }

    /// The Binance pair of any CoinGecko coin, or None if Binance does not trade it.
    /// Tickers are not unique, so the prices on both sites must agree within 10%.
    async fn pair_of(&self, id: &str) -> Result<Option<String>> {
        if let Some(c) = CORE.iter().find(|c| c.id == id) {
            return Ok(Some(c.pair.into()));
        }
        let key = format!("pair:{id}");
        if let Some(doc) = self.store.document(&key)?
            && now_ms() - doc.saved_at < DAY_MS
        {
            return Ok((!doc.body.is_empty()).then_some(doc.body));
        }
        let info = self.gecko.coin(id).await?;
        let ticker = info["symbol"].as_str().unwrap_or("");
        let price = info["current_price"]["usd"].as_f64().unwrap_or(0.0);
        let mut pair = String::new();
        if price > 0.0 && !ticker.is_empty() && ticker.bytes().all(|b| b.is_ascii_alphanumeric()) {
            let name = format!("{ticker}USDT");
            match binance::live_candle(&self.http, &name).await {
                Ok(c) if c.day > last_closed_day() - 2 && (c.close / price - 1.0).abs() < 0.1 => {
                    pair = name
                }
                Ok(_) => {} // another coin with the same ticker, or a pair that no longer trades
                Err(e) if binance::is_unknown_pair(&e) => {}
                Err(e) => return Err(e),
            }
        }
        self.store.save_document(&key, &pair)?;
        Ok((!pair.is_empty()).then_some(pair))
    }

    /// Downloads the missing days of a coin that is not part of the daily update.
    async fn catch_up(&self, pair: &str) -> Result<()> {
        let last = self.store.last_candle_day(pair)?;
        if last == Some(last_closed_day()) {
            return Ok(());
        }
        let rows = binance::daily_candles(&self.http, pair, last).await?;
        self.store.save_candles(pair, &rows)?;
        let from = self.store.last_funding_time(pair)?.map(|t| t + 1);
        // Many coins have no futures market, so missing funding rates are normal.
        if let Ok(rates) = binance::funding_rates(&self.http, pair, from).await {
            self.store.save_funding(pair, &rates)?;
        }
        Ok(())
    }

    /// Today's moving candle, at most 15 seconds old.
    async fn live_candle(&self, pair: &str) -> Option<Candle> {
        if let Some((at, c)) = self.live.lock().unwrap().get(pair)
            && at.elapsed() < Duration::from_secs(15)
        {
            return Some(*c);
        }
        let c = binance::live_candle(&self.http, pair).await.ok()?;
        self.live.lock().unwrap().insert(pair.into(), (Instant::now(), c));
        Some(c)
    }

    pub async fn history(&self, id: &str, currency: &str, days: usize) -> Result<History> {
        let (currency, rate) = self.money(currency).await;
        let (source, mut candles, live) = match self.pair_of(id).await? {
            Some(pair) => {
                self.catch_up(&pair).await?;
                let from = last_closed_day() + 2 - days as i64;
                let mut rows = self.store.candles(&pair, from)?;
                let now = self.live_candle(&pair).await;
                let live = match now {
                    Some(c) if rows.last().is_none_or(|last| last.day < c.day) => {
                        rows.push(c);
                        true
                    }
                    _ => false,
                };
                ("Binance", rows, live)
            }
            None => ("CoinGecko", self.gecko_days(id).await?, true),
        };
        for c in &mut candles {
            for v in [&mut c.open, &mut c.high, &mut c.low, &mut c.close] {
                *v *= rate;
            }
        }
        Ok(History {
            coin_id: id.into(),
            currency,
            source: source.into(),
            live: live && !candles.is_empty(),
            candles: candles
                .iter()
                .map(|c| PriceDay {
                    time: day_label(c.day),
                    open: c.open,
                    high: c.high,
                    low: c.low,
                    close: c.close,
                    volume: c.volume,
                })
                .collect(),
        })
    }

    /// CoinGecko's four-hour candles, joined into days.
    async fn gecko_days(&self, id: &str) -> Result<Vec<Candle>> {
        let mut days: Vec<Candle> = vec![];
        for [time, open, high, low, close] in self.gecko.recent_candles(id).await? {
            // The time is the end of the candle, so one millisecond back gives its day.
            let day = day_of_ms(time as i64 - 1);
            match days.last_mut() {
                Some(d) if d.day == day => {
                    d.high = d.high.max(high);
                    d.low = d.low.min(low);
                    d.close = close;
                }
                _ => days.push(Candle {
                    day,
                    open,
                    high,
                    low,
                    close,
                    volume: 0.0,
                    quote_volume: 0.0,
                    taker_base: 0.0,
                }),
            }
        }
        Ok(days)
    }

    /// The forecast of one coin. Coins outside the accuracy test are marked `tested: false`.
    pub async fn forecast(self: &Arc<Self>, id: &str) -> Result<CoinForecast, Problem> {
        if let Some(def) = CORE.iter().find(|c| c.id == id) {
            if self.forecasts().is_none() {
                self.engine().await?;
            }
            let set = self.forecasts();
            let found = set.iter().flat_map(|s| &s.coins).find(|f| f.coin_id == id).cloned();
            return found.ok_or_else(|| {
                Problem::new(503, format!("{} has no forecast today: its newest price is missing.", def.name))
            });
        }
        // Prices are counted in USDT, so its own price never moves here.
        if id == "tether" {
            return Err(Problem::new(404, TIED));
        }
        let Some(pair) = self.pair_of(id).await? else {
            return Err(Problem::new(
                404,
                "Binance does not trade this coin against USDT, so there is not enough price history for a forecast.",
            ));
        };
        self.catch_up(&pair).await?;
        let engine = self.engine().await?;
        let name = match coins::by_id(id) {
            Some(def) => CoinName::from(def),
            None => {
                let info = self.gecko.coin(id).await?;
                CoinName {
                    id: id.into(),
                    name: info["name"].as_str().unwrap_or(id).into(),
                    ticker: info["symbol"].as_str().unwrap_or("").into(),
                }
            }
        };
        let store = self.store.clone();
        let made = tokio::task::spawn_blocking(move || {
            let coin = Coin::load(&store, &pair, engine.market.days)?;
            engine.one(&coin, name, false)
        })
        .await
        .context("the forecast stopped")?
        .map_err(|e| Problem::new(404, format!("No forecast: {e}.")))?;
        if made.volatility.usual_pct < 0.5 {
            return Err(Problem::new(404, TIED));
        }
        Ok(made)
    }

    pub async fn past_forecasts(
        &self,
        id: &str,
        horizon: i64,
        currency: &str,
    ) -> Result<Vec<ledger::PastForecast>> {
        let Some(def) = CORE.iter().find(|c| c.id == id) else { return Ok(vec![]) };
        let (_, rate) = self.money(currency).await;
        let mut list = ledger::past(&self.store, def.pair, horizon, 365)?;
        for p in &mut list {
            for v in [&mut p.price, &mut p.low80, &mut p.middle, &mut p.high80] {
                *v *= rate;
            }
            p.close = p.close.map(|c| c * rate);
        }
        Ok(list)
    }
}

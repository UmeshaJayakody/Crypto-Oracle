//! The web address of the app: JSON routes plus the built pages. Only this computer can use it.

use std::future::IntoFuture;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::coins::CORE;
use crate::eval::gate::{self, Experiment};
use crate::eval::report::BacktestReport;
use crate::forecast::{CoinForecast, MODEL};
use crate::ledger::{self, LiveRecord, PastForecast};
use crate::news::{self, NewsItem};
use crate::problem::Problem;
use crate::service::{App, History, SystemStatus};
use crate::settings::{self, Settings};
use crate::trades::{self, Period, SignalBoard, SignalReport};
use crate::util::{last_closed_day, parse_day};

type Shared = State<Arc<App>>;
type Answer<T> = Result<Json<T>, Problem>;

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        if self.status >= 500 {
            tracing::warn!("{self}");
        }
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::BAD_GATEWAY);
        (status, Json(json!({ "error": self.message }))).into_response()
    }
}

/// One row of the market table.
#[derive(Clone, Debug, Serialize, TS)]
pub struct MarketCoin {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub image: String,
    pub price: f64,
    pub market_cap: f64,
    #[ts(type = "number | null")]
    pub rank: Option<i64>,
    pub volume: f64,
    pub change_1h: Option<f64>,
    pub change_24h: Option<f64>,
    pub change_7d: Option<f64>,
    /// Hourly prices of the last week.
    pub week: Vec<f64>,
    /// Whether the app has a tested forecast for this coin.
    pub tested: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct MarketList {
    pub currency: String,
    pub coins: Vec<MarketCoin>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct GlobalStats {
    pub currency: String,
    pub market_cap: f64,
    pub volume: f64,
    pub change_24h: f64,
    pub btc_share: f64,
    pub eth_share: f64,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct CoinHit {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub thumb: String,
    pub rank: Option<f64>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct CoinInfo {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub image: String,
    pub rank: Option<f64>,
    pub currency: String,
    pub price: Option<f64>,
    pub market_cap: Option<f64>,
    pub volume: Option<f64>,
    pub change_24h: Option<f64>,
    pub change_7d: Option<f64>,
    pub tested: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct FearGreed {
    /// 0 is extreme fear, 100 is extreme greed.
    pub value: f64,
    pub label: String,
    pub previous: f64,
    pub change: f64,
    pub date: String,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct ForecastList {
    pub currency: String,
    pub as_of: String,
    pub made_at: String,
    pub model: String,
    pub coins: Vec<CoinForecast>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct ForecastView {
    pub currency: String,
    pub forecast: CoinForecast,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct TrackRecord {
    pub backtest: Option<BacktestReport>,
    pub live: LiveRecord,
    pub experiments: Vec<Experiment>,
}

#[derive(Deserialize)]
struct Money {
    #[serde(default = "usd")]
    vs_currency: String,
}

fn usd() -> String {
    "usd".into()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}

fn tested(id: &str) -> bool {
    CORE.iter().any(|c| c.id == id)
}

fn coin_id(id: String) -> Result<String, Problem> {
    if settings::is_coin_id(&id) {
        Ok(id.to_lowercase())
    } else {
        Err(Problem::new(400, "That is not a coin id."))
    }
}

// ---- coins ---------------------------------------------------------------

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default = "usd")]
    vs_currency: String,
    #[serde(default = "fifty")]
    per_page: usize,
}

fn fifty() -> usize {
    50
}

pub async fn market_list(app: &App, currency: &str, count: usize) -> Result<MarketList> {
    let rows = app.gecko.markets("usd").await?;
    let (currency, rate) = app.money(currency).await;
    let coins = rows
        .iter()
        .take(count)
        .filter_map(|r| {
            let id = r["id"].as_str()?;
            let week = r["sparkline_in_7d"]["price"].as_array();
            Some(MarketCoin {
                id: id.into(),
                name: text(&r["name"]),
                symbol: text(&r["symbol"]).to_uppercase(),
                image: text(&r["image"]),
                price: r["current_price"].as_f64()? * rate,
                market_cap: r["market_cap"].as_f64().unwrap_or(0.0) * rate,
                rank: r["market_cap_rank"].as_i64(),
                volume: r["total_volume"].as_f64().unwrap_or(0.0) * rate,
                change_1h: r["price_change_percentage_1h_in_currency"].as_f64(),
                change_24h: r["price_change_percentage_24h_in_currency"].as_f64(),
                change_7d: r["price_change_percentage_7d_in_currency"].as_f64(),
                week: week.into_iter().flatten().filter_map(|v| Some(v.as_f64()? * rate)).collect(),
                tested: tested(id),
            })
        })
        .collect();
    Ok(MarketList { currency, coins })
}

async fn list(State(app): Shared, Query(q): Query<ListQuery>) -> Answer<MarketList> {
    Ok(Json(market_list(&app, &q.vs_currency, q.per_page.clamp(1, 100)).await?))
}

pub async fn global_stats(app: &App, currency: &str) -> Result<GlobalStats> {
    let d = app.gecko.global().await?;
    let (currency, rate) = app.money(currency).await;
    let number = |v: &Value| v.as_f64().unwrap_or(0.0);
    Ok(GlobalStats {
        currency,
        market_cap: number(&d["total_market_cap"]["usd"]) * rate,
        volume: number(&d["total_volume"]["usd"]) * rate,
        change_24h: number(&d["market_cap_change_percentage_24h_usd"]),
        btc_share: number(&d["market_cap_percentage"]["btc"]),
        eth_share: number(&d["market_cap_percentage"]["eth"]),
    })
}

async fn global(State(app): Shared, Query(q): Query<Money>) -> Answer<GlobalStats> {
    Ok(Json(global_stats(&app, &q.vs_currency).await?))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

async fn search(State(app): Shared, Query(q): Query<SearchQuery>) -> Answer<Vec<CoinHit>> {
    let words = q.q.trim();
    if words.is_empty() || words.len() > 60 {
        return Ok(Json(vec![]));
    }
    let hits = app.gecko.search(words).await?;
    let hits = hits.as_array().into_iter().flatten();
    Ok(Json(
        hits.map(|c| CoinHit {
            id: text(&c["id"]),
            name: text(&c["name"]),
            symbol: text(&c["symbol"]).to_uppercase(),
            thumb: text(&c["thumb"]),
            rank: c["market_cap_rank"].as_f64(),
        })
        .collect(),
    ))
}

async fn coin(
    State(app): Shared,
    Path(id): Path<String>,
    Query(q): Query<Money>,
) -> Answer<CoinInfo> {
    let id = coin_id(id)?;
    let d = app.gecko.coin(&id).await?;
    let (currency, rate) = app.money(&q.vs_currency).await;
    let money = |v: &Value| v["usd"].as_f64().map(|v| v * rate);
    Ok(Json(CoinInfo {
        name: text(&d["name"]),
        symbol: text(&d["symbol"]),
        image: text(&d["image"]),
        rank: d["market_cap_rank"].as_f64(),
        currency,
        price: money(&d["current_price"]),
        market_cap: money(&d["market_cap"]),
        volume: money(&d["total_volume"]),
        change_24h: d["price_change_24h"].as_f64(),
        change_7d: d["price_change_7d"].as_f64(),
        tested: tested(&id),
        id,
    }))
}

#[derive(Deserialize)]
struct HistoryQuery {
    #[serde(default = "usd")]
    vs_currency: String,
    #[serde(default = "year")]
    days: usize,
}

fn year() -> usize {
    365
}

async fn history(
    State(app): Shared,
    Path(id): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> Answer<History> {
    Ok(Json(app.history(&coin_id(id)?, &q.vs_currency, q.days.clamp(2, 4000)).await?))
}

// ---- forecasts -----------------------------------------------------------

async fn forecasts(State(app): Shared, Query(q): Query<Money>) -> Answer<ForecastList> {
    let Some(set) = app.forecasts() else {
        return Err(Problem::new(503, "The first forecasts are still being made. This takes about 3 minutes."));
    };
    let (currency, rate) = app.money(&q.vs_currency).await;
    Ok(Json(ForecastList {
        currency,
        as_of: set.as_of.clone(),
        made_at: set.made_at.clone(),
        model: set.model.clone(),
        coins: set.coins.iter().map(|f| f.clone().in_currency(rate)).collect(),
    }))
}

async fn forecast(
    State(app): Shared,
    Path(id): Path<String>,
    Query(q): Query<Money>,
) -> Answer<ForecastView> {
    let forecast = app.forecast(&coin_id(id)?).await?;
    let (currency, rate) = app.money(&q.vs_currency).await;
    Ok(Json(ForecastView { currency, forecast: forecast.in_currency(rate) }))
}

#[derive(Deserialize)]
struct PastQuery {
    #[serde(default = "usd")]
    vs_currency: String,
    #[serde(default = "week")]
    horizon: i64,
}

fn week() -> i64 {
    7
}

async fn past(
    State(app): Shared,
    Path(id): Path<String>,
    Query(q): Query<PastQuery>,
) -> Answer<Vec<PastForecast>> {
    Ok(Json(app.past_forecasts(&coin_id(id)?, q.horizon, &q.vs_currency).await?))
}

async fn track_record(State(app): Shared) -> Answer<TrackRecord> {
    Ok(Json(TrackRecord {
        backtest: app.saved_backtest()?,
        live: ledger::live(&app.store)?,
        experiments: gate::list(&app.store)?,
    }))
}

// ---- signals and reports ---------------------------------------------------

async fn signals(State(app): Shared, Query(q): Query<Money>) -> Answer<SignalBoard> {
    let (currency, rate) = app.money(&q.vs_currency).await;
    let set = app.forecasts();
    Ok(Json(trades::board(&app.store, set.as_deref(), &currency, rate)?))
}

#[derive(Deserialize)]
struct ReportQuery {
    #[serde(default = "usd")]
    vs_currency: String,
    #[serde(default = "week_word")]
    period: String,
    /// Any day in the period; the default is the last closed day.
    date: Option<String>,
}

fn week_word() -> String {
    "week".into()
}

pub fn period_of(word: &str) -> Result<Period, Problem> {
    match word {
        "week" => Ok(Period::Week),
        "month" => Ok(Period::Month),
        _ => Err(Problem::new(400, "The period must be week or month.")),
    }
}

pub fn day_of(date: Option<&str>) -> Result<i64, Problem> {
    match date {
        None => Ok(last_closed_day()),
        Some(d) => parse_day(d).ok_or_else(|| Problem::new(400, "The date must look like 2026-12-21.")),
    }
}

async fn signal_report(State(app): Shared, Query(q): Query<ReportQuery>) -> Answer<SignalReport> {
    let period = period_of(&q.period)?;
    let day = day_of(q.date.as_deref())?;
    let (currency, rate) = app.money(&q.vs_currency).await;
    Ok(Json(trades::report(&app.store, period, day, &currency, rate)?))
}

// ---- news and mood -------------------------------------------------------

#[derive(Deserialize)]
struct NewsQuery {
    #[serde(default = "day")]
    hours_back: i64,
    #[serde(default = "sixty")]
    limit: usize,
}

fn day() -> i64 {
    24
}

fn sixty() -> usize {
    60
}

async fn all_news(State(app): Shared, Query(q): Query<NewsQuery>) -> Answer<Vec<NewsItem>> {
    let hours = q.hours_back.clamp(1, 720);
    Ok(Json(news::recent(&app.store, None, hours, q.limit.clamp(1, 300))?))
}

async fn coin_news(
    State(app): Shared,
    Path(id): Path<String>,
    Query(q): Query<NewsQuery>,
) -> Answer<Vec<NewsItem>> {
    let hours = q.hours_back.clamp(1, 720);
    Ok(Json(news::recent(&app.store, Some(&coin_id(id)?), hours, q.limit.clamp(1, 300))?))
}

pub fn fear_greed_now(app: &App) -> Result<FearGreed> {
    let all = app.store.fear_greed()?;
    let (day, value, label) = all.last().context("no Fear & Greed data yet")?;
    let previous = all.iter().rev().nth(1).map_or(*value, |p| p.1);
    Ok(FearGreed {
        value: *value,
        label: label.clone(),
        previous,
        change: value - previous,
        date: crate::util::day_label(*day),
    })
}

async fn fear_greed(State(app): Shared) -> Answer<FearGreed> {
    Ok(Json(fear_greed_now(&app)?))
}

// ---- settings ------------------------------------------------------------

async fn get_settings(State(app): Shared) -> Answer<Settings> {
    Ok(Json(Settings::load(&app.store)?))
}

async fn put_settings(State(app): Shared, Json(new): Json<Settings>) -> Answer<Settings> {
    new.save(&app.store).map_err(|e| Problem::new(400, e.to_string()))?;
    Ok(Json(new))
}

async fn get_watchlist(State(app): Shared) -> Answer<Vec<String>> {
    Ok(Json(settings::watchlist(&app.store)?))
}

async fn put_watchlist(State(app): Shared, Json(ids): Json<Vec<String>>) -> Answer<Vec<String>> {
    settings::save_watchlist(&app.store, &ids).map_err(|e| Problem::new(400, e.to_string()))?;
    Ok(Json(settings::watchlist(&app.store)?))
}

async fn system(State(app): Shared) -> Answer<SystemStatus> {
    Ok(Json(app.status()?))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "app": "crypto-oracle", "model": MODEL }))
}

// ---- pages ---------------------------------------------------------------

#[derive(rust_embed::RustEmbed)]
#[folder = "../frontend/out"]
#[allow_missing = true]
struct Pages;

async fn page(uri: Uri) -> Response {
    let path = uri.path().trim_matches('/');
    if path.starts_with("api/") {
        return Problem::new(404, "There is nothing at this address.").into_response();
    }
    let names = [path.to_string(), format!("{path}.html"), format!("{path}/index.html")];
    let found = match path {
        "" => Pages::get("index.html").map(|f| ("index.html".to_string(), f)),
        _ => names.into_iter().find_map(|n| Pages::get(&n).map(|f| (n, f))).or_else(|| {
            // The page builder asks for "coin/__next.coin.__PAGE__.txt", but on Windows it writes
            // that file as "coin/__next.coin/__PAGE__.txt".
            let wanted = path.contains("__next.").then(|| path.replace('/', "."))?;
            let name = Pages::iter().find(|f| f.replace('/', ".") == wanted)?;
            Pages::get(&name).map(|f| (name.to_string(), f))
        }),
    };
    let (status, name, file) = match found {
        Some((name, file)) => (StatusCode::OK, name, file),
        None => match Pages::get("404.html") {
            Some(file) => (StatusCode::NOT_FOUND, "404.html".into(), file),
            None => {
                let hint = "The pages are not built yet. Run build.cmd in the project folder.";
                return (StatusCode::NOT_FOUND, hint).into_response();
            }
        },
    };
    let mut kind = file.metadata.mimetype().to_string();
    if kind.starts_with("text/") {
        kind.push_str("; charset=utf-8");
    }
    // Files in _next/static carry a fingerprint in their name and never change.
    let keep = if name.starts_with("_next/static/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (status, [(header::CONTENT_TYPE, kind.as_str()), (header::CACHE_CONTROL, keep)], file.data)
        .into_response()
}

// ---- safety --------------------------------------------------------------

fn is_this_computer(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

/// Other websites open in the same browser must not be able to read or change anything here.
fn is_allowed(method: &Method, headers: &HeaderMap) -> bool {
    let value = |name| headers.get(name).and_then(|v: &HeaderValue| v.to_str().ok());
    let from_here = |origin: &str| origin.strip_prefix("http://").is_some_and(is_this_computer);
    value(header::HOST).is_some_and(is_this_computer)
        && (matches!(*method, Method::GET | Method::HEAD)
            || value(header::ORIGIN).is_none_or(from_here))
}

async fn local_only(request: Request, next: Next) -> Response {
    if !is_allowed(request.method(), request.headers()) {
        return Problem::new(403, "This app only answers to this computer.").into_response();
    }
    let mut reply = next.run(request).await;
    let h = reply.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: https://coin-images.coingecko.com \
             https://assets.coingecko.com; script-src 'self' 'unsafe-inline'; \
             style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; \
             form-action 'self'",
        ),
    );
    reply
}

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/api/coins/list", get(list))
        .route("/api/coins/global", get(global))
        .route("/api/coins/search", get(search))
        .route("/api/coins/{id}", get(coin))
        .route("/api/history/{id}", get(history))
        .route("/api/forecast", get(forecasts))
        .route("/api/forecast/{id}", get(forecast))
        .route("/api/forecast/{id}/past", get(past))
        .route("/api/track-record", get(track_record))
        .route("/api/signals", get(signals))
        .route("/api/signals/report", get(signal_report))
        .route("/api/news", get(all_news))
        .route("/api/news/{id}", get(coin_news))
        .route("/api/sentiment/fear-greed/current", get(fear_greed))
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/settings/system", get(system))
        .route("/api/watchlist", get(get_watchlist).put(put_watchlist))
        .route("/health", get(health))
        .fallback(page)
        .layer(middleware::from_fn(local_only))
        .with_state(app)
}

pub async fn serve(app: Arc<App>, port: u16, open: bool) -> Result<()> {
    let address = format!("http://localhost:{port}");
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(e) if already_running(port).await => {
            tracing::debug!("{e}");
            println!("Crypto Oracle is already running: {address}");
            if open {
                open_browser(&address);
            }
            return Ok(());
        }
        Err(e) => return Err(e).with_context(|| format!("port {port} is not free")),
    };
    println!("Crypto Oracle is running: {address}   (press Ctrl+C to stop)");
    if open {
        open_browser(&address);
    }
    let work = tokio::spawn(app.clone().run_forever());
    let pages = router(app);
    // Browsers try "localhost" over IPv6 first, so answering there too saves a short wait.
    if let Ok(second) = tokio::net::TcpListener::bind(("::1", port)).await {
        tokio::spawn(axum::serve(second, pages.clone()).into_future());
    }
    tokio::select! {
        ended = axum::serve(listener, pages).into_future() => ended?,
        _ = tokio::signal::ctrl_c() => {}
    }
    work.abort();
    Ok(())
}

async fn already_running(port: u16) -> bool {
    let Ok(http) = crate::data::Http::new() else { return false };
    let reply = http.json_once(&format!("http://127.0.0.1:{port}/health"), &[]).await;
    reply.is_ok_and(|v| v["app"] == "crypto-oracle")
}

fn open_browser(address: &str) {
    // `address` is built above from a number, so nothing unexpected can reach the shell.
    let started = std::process::Command::new("cmd").args(["/C", "start", "", address]).spawn();
    if let Err(e) = started {
        tracing::warn!("could not open the browser: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_accepted() {
        for good in ["localhost:8000", "127.0.0.1:8000", "localhost", "[::1]:8000"] {
            assert!(is_this_computer(good), "{good}");
        }
        for bad in ["evil.com", "evil.com:8000", "localhost.evil.com:8000", "127.0.0.1.evil.com", ""] {
            assert!(!is_this_computer(bad), "{bad}");
        }
    }

    #[test]
    fn other_websites_cannot_change_anything() {
        let ask = |method: Method, host: &'static str, origin: Option<&'static str>| {
            let mut h = HeaderMap::new();
            h.insert(header::HOST, HeaderValue::from_static(host));
            if let Some(o) = origin {
                h.insert(header::ORIGIN, HeaderValue::from_static(o));
            }
            is_allowed(&method, &h)
        };
        assert!(ask(Method::PUT, "localhost:8000", Some("http://localhost:8000")));
        assert!(ask(Method::PUT, "localhost:8000", Some("http://localhost:3000")));
        assert!(!ask(Method::PUT, "localhost:8000", Some("https://evil.com")));
        assert!(!ask(Method::PUT, "localhost:8000", Some("null")));
        assert!(!ask(Method::GET, "evil.com", None));
        assert!(!is_allowed(&Method::GET, &HeaderMap::new()));
    }
}

// Made by the Rust engine from its own types. Do not edit: run `oracle types` instead.

export type Score = { 
/**
 * Share of right answers, 0 to 1.
 */
accuracy: number, 
/**
 * 95% interval.
 */
low: number, high: number, count: number, };

export type Confidence = "none" | "lean" | "clear";

export type Call = { horizon: number, 
/**
 * Chance of "yes", 0 to 1.
 */
chance: number, confidence: Confidence, 
/**
 * How often forecasts this confident were right in the backtest.
 */
measured: Score | null, };

export type DayRange = { 
/**
 * Date of the daily close being forecast.
 */
date: string, day: number, low80: number, low50: number, middle: number, high50: number, high80: number, reliable: boolean, };

export type Driver = { name: string, 
/**
 * Change in the chance, in percentage points.
 */
points: number, };

export type Volatility = { 
/**
 * Expected size of the next day's move, in percent.
 */
next_day_pct: number, 
/**
 * The same number on a typical day of the last year.
 */
usual_pct: number, 
/**
 * "calm", "normal" or "rough".
 */
mood: string, };

export type CoinForecast = { coin_id: string, name: string, ticker: string, pair: string, 
/**
 * The last closed day (UTC). Nothing after it was used.
 */
as_of: string, made_at: string, model: string, 
/**
 * Closing price of `as_of` in US dollars.
 */
price: number, 
/**
 * Whether this coin was part of the accuracy test.
 */
tested: boolean, 
/**
 * Will the next daily close be higher?
 */
direction: Call, 
/**
 * Will it do better than the median tested coin?
 */
strength: Array<Call>, range: Array<DayRange>, 
/**
 * Three possible futures: one that ends low, one in the middle, one high.
 */
examples: Array<Array<number>>, drivers: Array<Driver>, strength_drivers: Array<Driver>, volatility: Volatility, };

export type ForecastList = { currency: string, as_of: string, made_at: string, model: string, coins: Array<CoinForecast>, };

export type ForecastView = { currency: string, forecast: CoinForecast, };

export type PastForecast = { made_for: string, target: string, horizon: number, price: number, low80: number, middle: number, high80: number, call: string | null, close: number | null, held: boolean | null, };

export type NamedScore = { name: string, score: Score, };

export type Bucket = { said: number, happened: number, count: number, };

export type YearScore = { year: number, accuracy: number, count: number, };

export type DirectionReport = { horizon: number, 
/**
 * "up" or "beat".
 */
target: string, all: Score, 
/**
 * The most confident fifth of forecasts.
 */
confident: Score, 
/**
 * The rest of the more confident half.
 */
lean: Score, 
/**
 * The less confident half.
 */
unsure: Score, 
/**
 * Each model alone.
 */
line: Score, trees: Score, 
/**
 * What the old app's signals score on the same days.
 */
old_app: Array<NamedScore>, auc: number, 
/**
 * Log-loss gain over always forecasting the base rate, before and after calibration.
 */
raw_skill: Score, skill: Score, buckets: Array<Bucket>, years: Array<YearScore>, 
/**
 * Settings the live forecast uses, learned from these same past forecasts.
 */
scale: number, lean_cut: number, confident_cut: number, };

export type YearHeld = { year: number, held80: number, count: number, };

export type RangeReport = { horizon: number, 
/**
 * How often the 80% range held. The goal is 0.80.
 */
held80: number, 
/**
 * How often the 50% range held. The goal is 0.50.
 */
held50: number, worst_year: number, best_year: number, years: Array<YearHeld>, 
/**
 * Share of the ups and downs in volatility that the forecast explains.
 */
volatility_r2: number, 
/**
 * Range error compared with using each coin's whole history (negative is better).
 */
error_vs_history: number, 
/**
 * Range error compared with using only the last 90 days (negative is better).
 */
error_vs_last90: number, count: number, };

export type BacktestReport = { made_at: string, 
/**
 * Changes whenever the model changes, so saved reports are never mixed up.
 */
model: string, first_day: string, last_day: string, coins: Array<string>, rows: number, direction: Array<DirectionReport>, strength: Array<DirectionReport>, range: Array<RangeReport>, };

export type LiveLine = { horizon: number, 
/**
 * Settled forecasts and how many were right.
 */
settled: number, right: number, 
/**
 * Forecasts still waiting for their day.
 */
waiting: number, 
/**
 * 95% interval, once there is enough data for one.
 */
margin: Score | null, };

export type LiveRecord = { first_day: string | null, days_recorded: number, 
/**
 * Days without a forecast because the app was not running. Never filled in later.
 */
days_missed: number, 
/**
 * Next-day up/down calls the app actually made ("no clear call" is not counted).
 */
calls: LiveLine, 
/**
 * "Beats the median coin", every forecast.
 */
strength: Array<LiveLine>, 
/**
 * How often the 80% range held.
 */
range: Array<LiveLine>, };

export type Experiment = { run_at: string, name: string, 
/**
 * "up", "beat" or "range".
 */
target: string, horizon: number, rows: number, base_loss: number, new_loss: number, 
/**
 * Loss saved by the new idea, with its 95% interval.
 */
gain: number, gain_low: number, gain_high: number, base_accuracy: number, new_accuracy: number, 
/**
 * Kept only when the whole interval is above zero.
 */
passed: boolean, note: string, };

export type TrackRecord = { backtest: BacktestReport | null, live: LiveRecord, experiments: Array<Experiment>, };

export type MarketCoin = { id: string, name: string, symbol: string, image: string, price: number, market_cap: number, rank: number | null, volume: number, change_1h: number | null, change_24h: number | null, change_7d: number | null, 
/**
 * Hourly prices of the last week.
 */
week: Array<number>, 
/**
 * Whether the app has a tested forecast for this coin.
 */
tested: boolean, };

export type MarketList = { currency: string, coins: Array<MarketCoin>, };

export type GlobalStats = { currency: string, market_cap: number, volume: number, change_24h: number, btc_share: number, eth_share: number, };

export type CoinHit = { id: string, name: string, symbol: string, thumb: string, rank: number | null, };

export type CoinInfo = { id: string, name: string, symbol: string, image: string, rank: number | null, currency: string, price: number | null, market_cap: number | null, volume: number | null, change_24h: number | null, change_7d: number | null, tested: boolean, };

export type PriceDay = { 
/**
 * UTC date.
 */
time: string, open: number, high: number, low: number, close: number, volume: number, };

export type History = { coin_id: string, 
/**
 * The currency the prices are really in.
 */
currency: string, source: string, candles: Array<PriceDay>, 
/**
 * True when the last candle is today's and still moving.
 */
live: boolean, };

export type NewsScore = { 
/**
 * -1 (very bad for the price) to +1 (very good).
 */
score: number, 
/**
 * "short" (days), "medium" (weeks) or "long" (months).
 */
horizon: string, reason: string, 
/**
 * Which Claude model gave the score.
 */
model: string, scored_at: string, };

export type NewsItem = { id: number, source: string, title: string, summary: string, url: string, published: string, 
/**
 * CoinGecko ids, plus "market" for market-wide news.
 */
coins: Array<string>, score: NewsScore | null, };

export type NewsCounts = { headlines: number, scored: number, last_scored: string | null, };

export type FearGreed = { 
/**
 * 0 is extreme fear, 100 is extreme greed.
 */
value: number, label: string, previous: number, change: number, date: string, };

export type Settings = { 
/**
 * Lower-case code, for example "usd" or "lkr".
 */
currency: string, 
/**
 * For example "Asia/Colombo".
 */
timezone: string, 
/**
 * "24h" or "12h".
 */
time_format: string, 
/**
 * Past days shown on the price chart.
 */
history_days: number, 
/**
 * Future days drawn on the price chart, up to 30.
 */
forecast_days: number, 
/**
 * How far back the news list goes.
 */
news_hours: number, 
/**
 * Draw three example paths on the chart.
 */
show_examples: boolean, 
/**
 * Draw earlier forecasts on the chart.
 */
show_past: boolean, };

export type SourceStatus = { name: string, ok: boolean, 
/**
 * What went wrong, or a short "what came in".
 */
detail: string, checked_at: string, };

export type Stage = "ready" | "working" | "problem";

export type SystemStatus = { stage: Stage, message: string, model: string, 
/**
 * Last closed day used by the forecasts on screen.
 */
as_of: string | null, forecasts_made_at: string | null, backtest_made_at: string | null, sources: Array<SourceStatus>, news: NewsCounts, database_mb: number, };

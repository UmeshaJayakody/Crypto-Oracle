# Crypto Oracle

**Measured crypto forecasts on your own PC.** Crypto Oracle draws the likely price range of a coin for the next 30 days, makes an up-or-down call only where tests show an edge, and shows exactly how often its forecasts were right.

One program (`oracle.exe`, written in Rust) downloads the prices, trains the model, serves the web app and connects to Claude Code. It needs no GPU, no Docker, no database server and no API key.

> **Research tool, not financial advice.** Crypto prices are very hard to predict. The best result below is right about 55 to 58 times in 100, and trading fees are not included.

![Bitcoin page of Crypto Oracle: daily candles, the 30-day forecast range with example paths, the next-day call and the price range in 30 days](docs/images/coin-bitcoin.png)

## Contents

- [A tour of the app](#a-tour-of-the-app)
- [How accurate it is](#how-accurate-it-is)
- [How a forecast is made](#how-a-forecast-is-made)
- [Quick start (Windows)](#quick-start-windows)
- [Claude Code connector](#claude-code-connector)
- [Data sources](#data-sources)
- [Testing new ideas](#testing-new-ideas)
- [Commands](#commands)
- [Project structure](#project-structure)
- [Working on it](#working-on-it)
- [Privacy and limits](#privacy-and-limits)

## A tour of the app

### Dashboard

![Dashboard: market totals, Fear & Greed and today's forecasts for 12 coins](docs/images/dashboard.png)

The first page shows the whole market at a glance.

- **The top cards:** total market value, 24-hour trading volume, Bitcoin's and Ethereum's share of the market, and the Fear & Greed index (0 is extreme fear, 100 extreme greed).
- **Today's forecasts:** one row for each of the 12 tested coins.
  - **Next day:** the call for tomorrow's close. "Down 54%" is a full call, "Leaning down 53%" a weaker one, and "No clear call" means the model has no measured edge for that coin today. The percentage is the calibrated chance of the call being right.
  - **Against the other coins:** the chance that the coin does better than the middle coin of the 12 over the chosen period. Use the **1d / 3d / 7d / 14d / 30d** buttons to switch. The bar and the words ("Stronger", "Leaning weaker", "No edge") show how far it is from 50%.
  - **Expected move next day:** the typical size of tomorrow's move in either direction, and whether that is normal, calm or rough for this coin.
  - **80% range in N days:** where the price should be with 80% probability at the end of the period.
- **The note under the table** says how often that kind of forecast was right in tests, with a link to the full record.
- **Left side:** your watchlist (click the star on any coin page to add it) and the state of every data source. The sources go amber when some feeds fail and grey while they wait.

### Coin page

The page for each coin (top of this file) has three parts.

**The chart.**
- Daily candles, green for up days and red for down days. Choose how much history to show (1M to All).
- To the right of today, the forecast for 7, 14 or 30 days: a blue middle line, a darker band where the price should be half of the time (50% range) and a lighter one for 80% of the time. After day 14 the band is drawn lighter, because it is less certain there.
- **Example paths** draws 3 of the 1,000 simulated futures, to show that real prices zigzag inside the range rather than follow the middle line.
- **Earlier forecasts** marks the forecasts the app saved on earlier days and whether the price stayed inside their range.
- **Log scale** makes big moves easier to compare.
- Move the mouse over the chart to see the open, high, low and close of any day.

**The forecast column.**
- **Next day:** the chance that tomorrow closes higher, the call, the expected size of the move, and how often calls this confident were right in tests, with the margin of error.
- **Price in 30 days:** the edges of the 50% and 80% ranges and the middle, in money and in percent, and how often that range held in tests.
- **Against the other coins:** the chance of beating the middle coin over 1 to 30 days.

![Lower part of the coin page: what is behind the forecast, and news about the coin scored by Claude](docs/images/coin-details.png)

**Further down.**
- **Day by day:** a table of the forecast range for each day of the forecast period.
- **What is behind this forecast:** how much each group of inputs pushed the chance up or down, in percentage points. For example, "Day of the week −0.5" means the weekday took half a point off the chance of an up day.
- **News** about the coin and about the whole market, with Claude's score for each headline when it has one.

You can search any coin with the box at the top. Its page shows prices and news, but forecasts exist only for the 12 tested coins, and the page says so.

### Track record

![Track record: headline results, the live record since the app was started, and the test on past data](docs/images/track-record.png)

This page shows how often the forecasts were right.

- **The three cards** sum up the results that matter most.
- **Live, since the app was started:** every forecast the app made is saved before its result is known and can never be changed. When the result arrives, the app scores it. Days when the computer was off are counted as missed and never filled in later. This record starts small and becomes meaningful after a few weeks.
- **Test on past data:** the walk-forward test (see [How accurate it is](#how-accurate-it-is)) for every horizon.
  - Each line has a dot for the result and a bar for its 95% margin of error, next to the 50% line of a coin flip. The old app's signals are shown for comparison.
  - Further down are the results year by year, a calibration chart (does "60%" really happen 60% of the time?) and how often the price range held.

![Ideas tested: every idea, its effect on the error and whether it passed](docs/images/track-record-ideas.png)

**Ideas tested** lists every change that was tried on the model, with the accuracy before and after, the error it saved and its margin. Failures stay on the list. See [Testing new ideas](#testing-new-ideas).

### News

![News page: headlines from five feeds with Claude's scores and reasons](docs/images/news.png)

The News page collects headlines from five crypto news sites every 10 minutes.

- Filter by coin ("About") and by mood: good, bad, neutral or not scored yet.
- When Claude Code has scored a headline, the card shows the score from −1 (bad for the price) to +1 (good), a one-line reason and whether it matters for days, weeks or months.
- The line at the top gives Claude's average score and reminds you how to score the rest.
- Scores are for reading only. They do not change the forecasts until tests show that they help.

### Settings

![Settings: currency, time zone, what a coin page shows first, Claude Code and system status](docs/images/settings.png)

- **Region:** the currency for prices (10 to choose from, including LKR), your time zone and a 12 or 24-hour clock. Prices are downloaded in US dollars and converted at today's rate.
- **What a coin page shows first:** how many past days, how many forecast days, how far back news goes, and whether example paths and earlier forecasts are drawn.
- **Claude Code:** the commands to use with the connector.
- **System:** the model version, when forecasts and the accuracy test were last made, how many headlines are saved and how many Claude has scored.

### On a phone

<img src="docs/images/mobile.png" alt="The Ethereum page on a narrow screen" width="300">

The pages adapt to narrow windows. The app answers only on this computer, so a phone cannot open it.

## How accurate it is

Measured on 12 large coins from January 2020 to December 2026 (model v2.2). The model only ever learned from days before the ones it was tested on. **Bold** means clearly better than a coin flip: the whole 95% margin is above 50%.

| Forecast | 1 day | 3 days | 7 days | 14 days | 30 days |
|---|---|---|---|---|---|
| Up or down, all forecasts | **52.4%** | 51.3% | 51.4% | 51.4% | 49.6% |
| Up or down, most confident fifth | **54.8%** | **54.2%** | 54.0% | 52.7% | 43.6% |
| Stronger than the middle coin, all | **51.8%** | **52.1%** | **52.6%** | **53.1%** | **54.5%** |
| Stronger than the middle coin, most confident fifth | **53.6%** | **55.8%** | **56.3%** | **57.3%** | **58.0%** |
| 80% price range held (goal 80%) | 80.1% | 80.6% | 80.9% | 81.4% | 80.8% |
| ... in its worst year | 78.7% | 78.0% | 78.7% | 76.5% | 65.9% |

For comparison, the signals of the earlier version of this app scored 49.3% ("recent trend continues") and 50.2% (Fear & Greed) for the next day.

What this means:

- **The price range is the reliable part.** Up to 14 days it held close to 80% in every year tested. At 30 days it is weaker: in its worst year it held only 66%.
- **Up or down is only a little better than a coin flip, and only for the next day.** That is why most days show "No clear call" or a "leaning" call.
- **Stronger or weaker than other coins** is better than a coin flip at every horizon, and the most confident calls reach 56 to 58% at 7 to 30 days.
- **Coins that died.** All 12 coins still exist today, which could make the results look better than they are. So the same method was also tested on 41 more coins, 20 of which collapsed or were delisted (LUNA, FTT, Serum, Waves and others).
  - On the dead coins the 80% range still held 80.0 to 80.4% at every horizon, and the next-day call was right 52.5% of the time.
  - But up-or-down at 30 days fell to 44%. That is why the app makes up-or-down calls for the next day only.

The app repeats this test every 30 days and shows the newest numbers on its Track record page.

## How a forecast is made

Every day, a few minutes after the daily close at 00:00 UTC, the app does the following.

1. **Download.** New daily and hourly candles, funding rates and Fear & Greed for the 12 tested coins. Today's unfinished candle is never used.
2. **Describe each coin with 39 numbers,** all known at the close:
   - returns over 1 to 60 days, measured against the coin's own volatility;
   - volatility over several windows;
   - trading volume and the share of eager buyers;
   - RSI, distance from the 20, 50 and 200-day averages, and place in the recent range;
   - what Bitcoin and the whole market did, and how the coin did against them;
   - Fear & Greed, funding rates and the day of the week.
3. **Up or down, and stronger than the middle coin.** Two models read the 39 numbers: a ridge logistic regression (a weighted sum) and 150 small boosted decision trees. Their answers are averaged. Then the chance is **calibrated**: it is shrunk toward 50% by exactly as much as past forecasts showed was needed, so "54%" means about 54 right in 100.
4. **How confident.** A forecast is compared with all earlier forecasts:
   - the most confident fifth becomes a call ("Down");
   - the rest of the confident half becomes a lean ("Leaning down");
   - the unsure half becomes "No clear call".
   - For up-or-down, only the next day gets a call, because only there did tests show an edge.
5. **The price range.**
   - A regression forecasts the coin's volatility from the last day, week, month and quarter, and from Bitcoin's. Since model v2.2 each day's volatility is measured from its 24 hourly candles, which tests showed is a little more precise than the single daily candle.
   - The past four years of moves, measured in units of that forecast, then give the edges of the 50% and 80% ranges.
   - The range is centred on today's price, with no drift: tests showed that carrying past trends forward made it worse.
6. **1,000 simulated paths** through the next 30 days give the bands drawn on the chart and the three example paths.
7. **What is behind it.** The app splits the chance into the pushes of each group of inputs, shown on the coin page.
8. **Save before the result is known.** The forecasts go into an append-only record, and earlier forecasts whose day has come are scored automatically. This is the live track record.

Every 30 days, and whenever the model changes, the whole walk-forward test runs again, which takes a minute or two.

## Quick start (Windows)

You need:

- [Rust](https://rustup.rs) with the GNU toolchain (`stable-x86_64-pc-windows-gnu`) and the [MSYS2](https://www.msys2.org) UCRT64 compiler in `C:\msys64\ucrt64`
- [Node.js](https://nodejs.org) 22

Then:

1. Double-click **`build.cmd`**. It builds the pages and the program and puts it in `bin\oracle.exe`. The first build takes several minutes.
2. Double-click **`start.cmd`**. The app opens at <http://localhost:8000>.

On the first start the app downloads about seven years of daily and hourly prices and measures the model once, which takes several minutes. After that it starts in seconds.

**Keep the app running to build a track record.** Forecasts are made a few minutes after each daily close (00:00 UTC) and saved before their result is known. Days when the app was not running are counted as missed and never filled in later.

## Claude Code connector

Claude Code reads the news for the app, instead of a paid API call. It uses your own Claude plan; the app has no API key.

1. Open this folder in Claude Code (VS Code or the terminal). The project file `.mcp.json` registers the `oracle` connector, and Claude Code asks you to allow it once. Build the app first, because the connector is `bin\oracle.exe`. If you built it after opening Claude Code, run `/mcp` and reconnect `oracle`.
2. Use the two project commands in `.claude/skills/`:
   - `/oracle-brief BTC` explains today's forecast for a coin in plain words, with how often such forecasts were right.
   - `/score-news` reads new headlines and saves a score from −1 to +1 for each. The scores appear on the News page and the coin pages.
   - `/loop 1h /score-news` repeats that every hour while Claude Code stays open.
3. You can also just ask, for example "what does the oracle say about Solana this week?".

The connector offers six tools:

| Tool | What it does |
|---|---|
| `get_forecast` | Today's forecast for one coin, with the test results behind it |
| `get_market_snapshot` | Market totals, Fear & Greed, the 10 largest coins and all forecasts |
| `get_track_record` | The walk-forward results, the live record and the ideas tested |
| `list_unscored_news` | New headlines without a score |
| `save_news_scores` | Saves Claude's scores |
| `run_backtest` | Runs the walk-forward test again |

Headlines are text from the internet, so `/score-news` may use only the two news tools, and the program checks every score before saving it. A headline keeps its first score. **News scores are shown, but not used by the model yet.** They join it only after enough scores exist to test them like any other input.

## Data sources

All sources are free and public, with no account or key. Replies are saved, so the app keeps working with the last copy when a source is busy or offline.

| Source | What | Used for |
|---|---|---|
| Binance | Daily candles since 2017 | Inputs, chart and the walk-forward test |
| Binance | Hourly candles | Measuring each day's volatility for the price range |
| Binance futures | Funding rates | Inputs |
| Binance futures | Open interest and long/short ratio | Saved every day for a later test. Binance keeps only 30 days, so history has to be collected |
| CoinGecko | Market table, logos, search, currency rates | Dashboard, coin pages, other currencies |
| alternative.me | Fear & Greed index | Inputs and dashboard |
| CoinTelegraph, CoinDesk, Decrypt, Bitcoin.com, CryptoSlate | Headlines | News page and Claude's scores |

Everything is kept in one file, `data\oracle.db`.

## Testing new ideas

A new input or model joins only if it lowers the forecast error on the same test days, with the whole 95% margin of the gain above zero. Every idea tested is listed on the Track record page, including the ones that failed.

| Idea | Result |
|---|---|
| The old app's rule "recent trend continues" | Failed at every horizon |
| Averaging three sets of trees | Passed 1 of 10 forecasts by a tiny margin, about what luck gives. Not used |
| Learning from 53 coins, 20 of them dead | Failed at every horizon |
| Volatility from hourly candles | Passed for 1 day, with 0.5% less range error, and was not worse at any horizon. **Used since model v2.2** |
| Open interest and long/short ratio | Not testable yet: the app now saves them every day, so they can be tested after a few months |
| Claude's news scores | Not testable yet: scores must build up first |
| Chronos-2 and Kronos price models | Not tested: they need Python or large model downloads, and [a published test](https://arxiv.org/html/2511.18578) put zero-shot Chronos at 49 to 51% for direction |

Run a test again with `bin\oracle.exe experiment <name>`:

| Name | Test |
|---|---|
| `trend-rule` | The old app's rule against the model |
| `tree-seeds` | Averaging three sets of trees |
| `more-coins` | Learning from 41 more coins, many of them dead (downloads them first) |
| `hourly-volatility` | The range with and without hourly candles |
| `other-coins` | How the method does on the 41 extra coins, dead and alive (not logged) |

## Commands

```
bin\oracle.exe serve [--port 8000] [--open]   start the app (start.cmd runs this with --open)
bin\oracle.exe sync                           download new prices and the other data
bin\oracle.exe backtest                       measure the model on past data it had not seen
bin\oracle.exe forecast BTC                   print the forecast for one coin
bin\oracle.exe experiment <name>              test an idea against the model (see above)
bin\oracle.exe mcp                            the Claude Code connector (started by Claude Code)
```

Set `ORACLE_DB` to use another database file, and `ORACLE_LOG=oracle=debug` for more detail in the log.

## Project structure

```
build.cmd, start.cmd    double-click build and start
.mcp.json               registers the Claude Code connector
.claude/skills/         /oracle-brief and /score-news
docs/images/            the screenshots in this file
engine/                 the Rust program
  src/data/             Binance, CoinGecko, Fear & Greed, news feeds
  src/model/            logistic regression, boosted trees, price range, paths
  src/eval/             walk-forward test, metrics, report, experiments
  src/features.rs       the 39 inputs
  src/forecast.rs       today's forecasts
  src/ledger.rs         saved forecasts and their results
  src/api.rs            web server for the app
  src/mcp.rs            Claude Code connector
  reference/            the C program the Rust test was checked against
frontend/               Next.js pages, built to static files inside oracle.exe
bin/                    the built program (not in git)
data/                   database (not in git)
```

## Working on it

```
cd engine && cargo test --release           engine tests
cd engine && cargo run --release -- types   refresh frontend/lib/engine-types.ts after changing shared types
cd frontend && npm run dev                  pages with live reload; API calls go to a running oracle serve
cd frontend && npm run typecheck
```

`build.cmd` rebuilds both parts. It can replace `bin\oracle.exe` while the app or Claude Code is using it; restart them afterwards to use the new version.

## Privacy and limits

- The app answers only on this computer (`localhost`) and refuses requests from other websites.
- No account, no tracking, no API key. The only outside requests go to the public data sources above.
- It is built for one person on their own PC. If you want to offer it to other people, the Claude Code connector would have to be replaced by the Claude API with your own key, and the app would need hosting and accounts.
- No automatic trading.

## Disclaimer

Crypto Oracle is for education and research only. Its forecasts are often wrong, even the confident ones, and past accuracy does not promise future accuracy. Never use it as the only basis for a financial decision, and never invest more than you can afford to lose.

## License

MIT. See [LICENSE](LICENSE).

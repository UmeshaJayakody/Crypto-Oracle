# Crypto Oracle

**Measured crypto forecasts on your own PC.** Crypto Oracle draws the likely price range of a coin for the next 30 days, gives the chance of a big move, makes an up-or-down call only where tests show an edge, and turns the day's strongest signals into trade plans with an entry, a stop-loss and a target. It judges every signal when it ends, writes weekly and monthly reports, and shows exactly how often its forecasts were right.

One program (`oracle.exe`, written in Rust) downloads the prices, trains the model, serves the web app and connects to Claude Code. It needs no GPU, no Docker, no database server and no API key.

> **Research tool, not financial advice.** Crypto prices are very hard to predict. The best forecast below is right about 55 to 58 times in 100, and in tests the trade plans together were about break-even after fees.

![Bitcoin page of Crypto Oracle: daily candles, the 30-day forecast range with example paths, the next-day call and the price range in 30 days](docs/images/coin-bitcoin.png)

## Contents

- [A tour of the app](#a-tour-of-the-app)
- [How accurate it is](#how-accurate-it-is)
- [Trade plans in tests](#trade-plans-in-tests)
- [How a forecast is made](#how-a-forecast-is-made)
- [How a trade plan is made](#how-a-trade-plan-is-made)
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
- **How to read this table:** a short explanation above the table, open until you close it once. Every column also has a **?** that explains it when you point at it.
- **Today's forecasts:** one row for each of the 12 tested coins.
  - **Next day:** the call for tomorrow's close. "Down 54%" is a full call, "Leaning down 53%" a weaker one, and "No clear call" means the model has no measured edge for that coin today. The percentage is the calibrated chance of the call being right.
  - **Against the other coins:** the chance that the coin does better than the middle coin of the 12 over the chosen period. Use the **1d / 3d / 7d / 14d / 30d** buttons to switch. The bar and the words ("Stronger", "Leaning weaker", "No edge") show how far it is from 50%.
  - **Expected move:** the typical size of tomorrow's move in either direction, and whether that is usual, smaller or bigger than usual for this coin.
  - **Big move tomorrow:** the chance of a move of more than 5% either way by tomorrow's close, next to how often this coin usually makes one (amber when it is clearly more likely than usual).
  - **80% range in N days:** where the price should be with 80% probability at the end of the period.
- **The note under the table** says how often that kind of forecast was right in tests, with a link to the full record.
- **Left side:** your watchlist (click the star on any coin page to add it) and the state of every data source. The sources go amber when some feeds fail and grey while they wait.

### Signals

![Signals: today's trade plans with entry, stop-loss, target and position size, the open trades, and the signals without a plan](docs/images/signals.png)

The Signals page turns today's signals into trade plans for futures traders, long or short. A signal becomes a **trade plan** only if its kind of trade made money after fees and funding in the 2024 to 2026 test. All other signals are still listed, each with the reason it has no plan.

- **The four cards:** trade plans today, open trades, plans won this week, and this week's result for an account risking 1% on each closed plan.
- **What the tests found:** one box that says plainly which kinds made money in tests, which lost, and how the plans did together.
- **Trade plan cards**, one per plan:
  - **Long or Short**, strong or moderate, and the signal in words, such as "Stronger than most coins over 14 days";
  - **Entry:** the daily close the forecast used (00:00 UTC);
  - **Stop-loss** and **target**, with their distance in percent. Some kinds did best with no target: those are held to their last day unless the stop is hit;
  - **Ends:** the last day, and when that day closes in your time zone;
  - **Position size:** how much of the coin to hold so that hitting the stop loses your chosen risk (set in Settings), for example "about 682.8 TRX ($193.43), so the stop loses about $10.00";
  - **Reward to risk** and the **price now**, with the change since entry. A warning appears if the price has already passed the stop or the target;
  - **The tested result** of trades like it: how often they made money, the average after costs with its margin, and how often they ended at the target, at the stop or at the last close.
- **Open trades:** the plans still running, with their result so far, the stop, the target and the last day.
- **Closed in the last 14 days:** each finished plan, how it ended (target hit, stopped out, or ended at its last close) and its result after costs.
- **Other signals today:** next-day calls, "stronger or weaker" signals and big-move warnings without a plan, each with its reason: "lost 0.31% per trade in tests after costs", "another signal for this coin did better in tests", or "the plan from 22 Dec is still open".
- **Mood, for context only:** the Fear & Greed index and the average news score per coin. Neither has passed a test, so neither counts as a signal.

Each coin has at most one open plan at a time, as in the test. On many days there are no new plans: a plan appears only where tests found money after costs.

### Reports

![Reports: one month of signals with the plans given and closed, the result after costs, days missed and the same plans in tests](docs/images/reports.png)

The Reports page shows how one week (Monday to Sunday, UTC) or one month of signals turned out. Use **Weekly** or **Monthly**, and the arrows to go back in time.

- **The cards:** trade plans given out of all signals saved, plans closed (won and lost), the average result per trade after costs, what an account risking 1% per trade gained or lost, and the days the app was off.
- **Closed trade plans:** a line of the running result through the period and a table of every closed plan with its entry, exit, how it ended and its result.
- **How the plans ended:** target hit, stopped out or ended at the last close.
- **Other checks:** how the signals without a plan would have done under the same rules, how many next-day calls were right, and whether big moves came as often as their chances said.
- **By kind and by coin:** the results split up, once enough plans have closed.
- **For comparison:** the same plans in the 2024 to 2026 test: the average month, the best, the worst, and how many months lost. A single week or month says little, because results swing widely.
- **Download CSV** saves every closed plan of the period, and **Print** gives a clean page without the menus.

Every signal is saved before its result is known and can never be changed afterwards, so the reports cannot be improved after the fact.

### Coin page

The page for each coin (top of this file) has three parts. A **How to read this page** box at the top explains them in a few lines.

**The chart.**
- Daily candles, green for up days and red for down days. Choose how much history to show (1M to All).
- To the right of today, the forecast for 7, 14 or 30 days: a blue middle line, a darker band where the price should be half of the time (50% range) and a lighter one for 80% of the time. After day 14 the band is drawn lighter, because it is less certain there.
- **Example paths** draws 3 of the 1,000 simulated futures, to show that real prices zigzag inside the range rather than follow the middle line.
- **Earlier forecasts** marks the forecasts the app saved on earlier days and whether the price stayed inside their range.
- **Log scale** makes big moves easier to compare.
- Move the mouse over the chart to see the open, high, low and close of any day.

**The forecast column.**
- **Tomorrow:** the call in plain words ("Leaning down: slightly more likely to close lower tomorrow than higher"), the chance of up against down on one bar, how often calls like it were right in tests ("53 times in 100, against 50 for a coin flip") with the range allowed for luck, and the typical size of tomorrow's move.
- **Price in 30 days:** the top and bottom of the 50% and 80% ranges and the middle, in money and in percent, and how often that range held in tests.
- **Big moves:** the chance of a move over 5% by tomorrow and over 10% in 7 days, either way, next to the coin's usual rate, and how often big moves came in tests after high and low chances.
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

- **How to read this page** explains coin flips, margins and the most confident fifth in four lines.
- **The four cards** sum up the results that matter most, including how often a big move came after the riskiest fifth of forecasts.
- **Live, since the app was started:** every forecast the app made is saved before its result is known and can never be changed. When the result arrives, the app scores it. Days when the computer was off are counted as missed and never filled in later. This record starts small and becomes meaningful after a few weeks.
- **Test on past data:** the walk-forward test (see [How accurate it is](#how-accurate-it-is)) for every horizon.
  - Each line has a dot for the result and a bar for its 95% margin of error, next to the 50% line of a coin flip. The old app's signals are shown for comparison.
  - Two charts check the big-move chances: when the app said 39%, did a big move come about 39% of the time?
  - Further down are the results year by year, a calibration chart (does "60%" really happen 60% of the time?) and how often the price range held.
- The live record also counts big moves: how often one came, next to the average chance the app gave.

![Trade plans in tests: each kind of trade with its stop and target, its 2024 to 2026 result after costs and its verdict](docs/images/track-record-trades.png)

**Trade plans in tests** lists the 12 kinds of trade with their stop and target, their results from 2024 after fees, slippage and funding, and the verdict: made money in tests, small edge (could be luck), or not worth trading. See [Trade plans in tests](#trade-plans-in-tests).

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

![Settings: currency, time zone, account size and risk per trade, what a coin page shows first, Claude Code and system status](docs/images/settings.png)

- **Region:** the currency for prices (10 to choose from, including LKR), your time zone and a 12 or 24-hour clock. Prices are downloaded in US dollars and converted at today's rate.
- **Trading:** your account size and the risk per trade (0.25% to 3%, 1% by default). They set the position size on each trade plan. They stay on this computer.
- **What a coin page shows first:** how many past days, how many forecast days, how far back news goes, and whether example paths and earlier forecasts are drawn.
- **Claude Code:** the commands to use with the connector.
- **System:** the model version, when forecasts and the accuracy test were last made, how many headlines are saved and how many Claude has scored.

### On a phone

<img src="docs/images/mobile.png" alt="The Ethereum page on a narrow screen" width="300">

The pages adapt to narrow windows. The app answers only on this computer, so a phone cannot open it.

## How accurate it is

Measured on 12 large coins from January 2020 to December 2026 (model v2.4). The model only ever learned from days before the ones it was tested on. **Bold** means clearly better than a coin flip: the whole 95% margin is above 50%.

| Forecast | 1 day | 3 days | 7 days | 14 days | 30 days |
|---|---|---|---|---|---|
| Up or down, all forecasts | **52.4%** | 51.3% | 51.4% | 51.4% | 49.6% |
| Up or down, most confident fifth | **54.8%** | **54.2%** | 54.0% | 52.7% | 43.6% |
| Stronger than the middle coin, all | **52.1%** | **52.6%** | **52.4%** | **53.1%** | **54.5%** |
| Stronger than the middle coin, most confident fifth | **55.5%** | **57.1%** | **57.2%** | **57.3%** | **58.0%** |
| 80% price range held (goal 80%) | 80.1% | 80.6% | 80.9% | 81.4% | 80.8% |
| ... in its worst year | 78.7% | 78.0% | 78.7% | 76.5% | 65.9% |

**Big moves** are judged by whether they come as often as the chance says. The tests sorted all forecasts by their chance into five equal groups:

| Big move | Happened overall | Lowest fifth of chances: said, happened | Highest fifth: said, happened |
|---|---|---|---|
| Over 5% either way by the next close | 18.1% | 3%, 5% | 39%, 37% |
| Over 10% either way after 7 days | 29.3% | 11%, 13% | 51%, 45% |

Both did clearly better than each coin's usual rate of big moves (the whole 95% margin of the gain was above zero).

For comparison, the signals of the earlier version of this app scored 49.3% ("recent trend continues") and 50.2% (Fear & Greed) for the next day.

What this means:

- **The price range is the reliable part.** Up to 14 days it held close to 80% in every year tested. At 30 days it is weaker: in its worst year it held only 66%.
- **Up or down is only a little better than a coin flip, and only for the next day.** That is why most days show "No clear call" or a "leaning" call.
- **Stronger or weaker than other coins** is better than a coin flip at every horizon, and the most confident calls reach 55 to 58%. Since model v2.3 the 1 to 7-day forecasts learn from 53 coins, dead ones included, which raised the most confident 1-day calls from 53.6% to 55.5%.
- **Big moves can be foreseen much better than direction.** Calm and rough spells last, so the chance of a big move is honest and clearly better than the coin's usual rate. It says how bumpy, never which way.
- **Coins that died.** All 12 coins still exist today, which could make the results look better than they are. So the same method was also tested on 41 more coins, 20 of which collapsed or were delisted (LUNA, FTT, Serum, Waves and others).
  - On the dead coins the 80% range still held 80.0 to 80.4% at every horizon, and the next-day call was right 52.5% of the time.
  - But up-or-down at 30 days fell to 44%. That is why the app makes up-or-down calls for the next day only.

The app repeats this test every 30 days and shows the newest numbers on its Track record page.

## Trade plans in tests

Every signal of the walk-forward test above was also traded, as a futures trade with the stop-loss and target rules in [How a trade plan is made](#how-a-trade-plan-is-made), after fees, slippage and funding (model v2.4). The stop and target rule of each kind was chosen on 2020 to 2023; the results below are from 2024 to 2026, which that choice never saw.

"Move" means the expected size of the coin's move over the holding period. **R** is the result in units of the loss planned at the stop: +1R made as much as the stop would have lost.

| Kind of trade | Stop, target | Trades from 2024 | Made money | Per trade after costs | R per trade (95% margin) | Verdict |
|---|---|---|---|---|---|---|
| Next-day call, moderate | 1× move, 1.5× move | 3,871 | 44% | −0.31% | −0.110R (−0.17 to −0.05) | Not worth trading |
| Next-day call, strong | 2× move, none | 1,512 | 51% | −0.12% | −0.039R (−0.10 to +0.02) | Not worth trading |
| 1 day vs other coins, moderate | 2× move, none | 3,576 | 48% | −0.09% | −0.016R (−0.04 to +0.01) | Not worth trading |
| 1 day vs other coins, strong | 2× move, none | 1,578 | 50% | +0.10% | +0.021R (−0.02 to +0.06) | Small edge, could be luck |
| 3 days vs other coins, moderate | 1× move, 1.5× move | 3,719 | 47% | −0.08% | −0.019R (−0.09 to +0.05) | Not worth trading |
| 3 days vs other coins, strong | 2× move, none | 1,862 | 51% | +0.28% | +0.060R (−0.01 to +0.13) | Small edge, could be luck |
| 7 days vs other coins, moderate | 2× move, none | 3,520 | 48% | +0.20% | +0.011R (−0.08 to +0.10) | Small edge, could be luck |
| 7 days vs other coins, strong | 2× move, none | 2,256 | 51% | +0.15% | +0.046R (−0.06 to +0.15) | Small edge, could be luck |
| 14 days vs other coins, moderate | 2× move, none | 3,583 | 47% | −0.91% | −0.039R (−0.10 to +0.01) | Not worth trading |
| 14 days vs other coins, strong | 1× move, 1.5× move | 2,065 | 53% | +1.07% | +0.126R (−0.02 to +0.27) | Small edge, could be luck |
| 30 days vs other coins, moderate | 2× move, none | 3,765 | 52% | +1.02% | +0.010R (−0.10 to +0.11) | Small edge, could be luck |
| 30 days vs other coins, strong | 2× move, none | 1,921 | 52% | +1.05% | +0.059R (−0.14 to +0.27) | Small edge, could be luck |

**All plans together**, as the Signals page gives them (one open plan per coin, the best passing kind for each coin): 967 trades from 2024, +0.018R per trade (margin −0.05R to +0.09R), +0.07% of the position after costs. Risking 1% per trade, the average month made +0.5%, the best +20.7% and the worst −12.4%, and 17 of 36 months lost money.

What this means:

- **Next-day up-or-down calls lose money after fees,** although they are right a little more often than a coin flip. They never get a trade plan.
- **7 of 12 kinds made money after costs, but none clearly:** for each, the 95% margin reaches below zero, so the gain could be luck. They are shown as "small edge, could be luck".
- **Together the plans were about break-even,** and that is a little flattering: the kinds were picked by their 2024 to 2026 results, the same years this measures.
- **Expect long losing runs.** About half the months lost money in the test.
- **Real trades can do worse:** fills at other prices, gaps past the stop, and leverage, which can lose more than the stop suggests.

## How a forecast is made

Every day, a few minutes after the daily close at 00:00 UTC, the app does the following.

1. **Download.** New daily and hourly candles, funding rates and Fear & Greed for the 12 tested coins, and daily candles for the extra coins the strength model learns from. Today's unfinished candle is never used.
2. **Describe each coin with 39 numbers,** all known at the close:
   - returns over 1 to 60 days, measured against the coin's own volatility;
   - volatility over several windows;
   - trading volume and the share of eager buyers;
   - RSI, distance from the 20, 50 and 200-day averages, and place in the recent range;
   - what Bitcoin and the whole market did, and how the coin did against them;
   - Fear & Greed, funding rates and the day of the week.
3. **Up or down, and stronger than the middle coin.** For 1 to 7 days, "stronger than the middle coin" learns from 53 coins (the 12 plus 41 more, 19 of them collapsed or delisted), because that tested better; it is still scored against the middle one of the 12. Two models read the 39 numbers: a ridge logistic regression (a weighted sum) and 150 small boosted decision trees. Their answers are averaged. Then the chance is **calibrated**: it is shrunk toward 50% by exactly as much as past forecasts showed was needed, so "54%" means about 54 right in 100.
4. **How confident.** A forecast is compared with all earlier forecasts:
   - the most confident fifth becomes a call ("Down");
   - the rest of the confident half becomes a lean ("Leaning down");
   - the unsure half becomes "No clear call".
   - For up-or-down, only the next day gets a call, because only there did tests show an edge.
5. **The price range.**
   - A regression forecasts the coin's volatility from the last day, week, month and quarter, and from Bitcoin's. Since model v2.2 each day's volatility is measured from its 24 hourly candles, which tests showed is a little more precise than the single daily candle.
   - The past four years of moves, measured in units of that forecast, then give the edges of the 50% and 80% ranges.
   - The range is centred on today's price, with no drift: tests showed that carrying past trends forward made it worse.
6. **Big moves.** The same past moves, scaled by today's volatility forecast, give the share that went further than 5% in a day or 10% in 7 days. That share is the chance of a big move, shown next to how often the coin made one in its whole history.
7. **1,000 simulated paths** through the next 30 days give the bands drawn on the chart and the three example paths.
8. **What is behind it.** The app splits the chance into the pushes of each group of inputs, shown on the coin page.
9. **Trade plans.** The signals become trade plans as described below.
10. **Save before the result is known.** The forecasts, big-move chances and trade signals go into an append-only record, and earlier ones whose day has come are scored automatically. This is the live track record and the source of the reports.

Every 30 days, and whenever the model changes, the whole walk-forward test runs again, which takes a minute or two.

## How a trade plan is made

1. **Which signals.** The next-day call at the "leaning" or full level, and "stronger or weaker than most coins" over 1, 3, 7, 14 or 30 days. Up or stronger means a long trade; down or weaker means a short trade. Big-move chances have no direction, so they stay warnings; when one is high, the plan says a smaller position keeps the money at risk the same.
2. **Entry:** the daily close the forecast used (00:00 UTC).
3. **Stop-loss and target,** measured from the coin's expected move over the holding period (the volatility forecast of the price range). Three rules were tried, and each kind uses the one that did best on 2020 to 2023:

   | Rule | Stop | Target |
   |---|---|---|
   | A | 1× move | 1.5× move |
   | B | 1.5× move | 2× move |
   | C | 2× move | none: held to the last day |

4. **Exit:** at the stop, at the target, or at the close of the last day.
5. **Costs, on the safe side:** 0.05% fee and 0.02% slippage on entry and on exit, plus the real funding rate for the days held.
   - Daily candles do not show what came first within a day, so a day that touched both the stop and the target counts as stopped out.
   - A day that opens past the stop fills at its open, which can be worse than the stop.
6. **The gate.** Only kinds that made money after costs from 2024 on get a trade plan; the others are shown without levels, with their tested loss.
7. **One plan per coin.** If several kinds pass for a coin, the one with the best tested result becomes the plan. If they point opposite ways, there is no plan. A coin whose plan is still open gets no new one.
8. **Position size:** your risk per trade (Settings) divided by the distance to the stop.
9. **Judged automatically.** Each day the app walks the new daily candles of every open signal with the same rules as the test, and saves how it ended and its result. Signals without a plan are judged too, so the reports can show how they would have done.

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
2. Use the project commands in `.claude/skills/`:
   - `/oracle-brief BTC` explains today's forecast for a coin in plain words, with how often such forecasts were right, and its trade plan if it has one.
   - `/score-news` reads new headlines and saves a score from −1 to +1 for each. The scores appear on the News page and the coin pages.
   - `/signal-report week` or `/signal-report month` writes a plain-English report of the signals and trade plans of a week or a month: how they ended, the result after costs, and how that compares with the tests.
   - `/loop 1h /score-news` repeats that every hour while Claude Code stays open. New headlines arrive every 10 minutes, and the app itself has no AI, so headlines stay "not scored" until Claude Code reads them.
3. You can also just ask, for example "what does the oracle say about Solana this week?".

The connector offers eight tools:

| Tool | What it does |
|---|---|
| `get_forecast` | Today's forecast for one coin, with the test results behind it |
| `get_market_snapshot` | Market totals, Fear & Greed, the 10 largest coins and all forecasts |
| `get_track_record` | The walk-forward results, the live record and the ideas tested |
| `get_signals` | Today's signals and trade plans, the open plans, the plans closed in the last 14 days and the trade test |
| `get_signal_report` | The report of one week or one month of signals |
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
| Binance | Daily candles of 41 more coins, 19 of them dead | Training the 1 to 7-day strength model |
| CoinGecko | Market table, logos, search, currency rates | Dashboard, coin pages, other currencies |
| alternative.me | Fear & Greed index | Inputs and dashboard |
| CoinTelegraph, CoinDesk, Decrypt, Bitcoin.com, CryptoSlate | Headlines | News page and Claude's scores |

Experiments also used outside signals that the daily download leaves out, because none of them helped: Bitcoin options volatility (Deribit DVOL), the stablecoin supply (DefiLlama), US spot Bitcoin ETF flows (Farside), and the S&P 500, the Nasdaq and the dollar index (FRED). FRED's servers do not answer the app, so its series were saved once from its CSV download pages.

Everything is kept in one file, `data\oracle.db`.

## Testing new ideas

A new input or model joins only if it lowers the forecast error on the same test days, with the whole 95% margin of the gain above zero. Every idea tested is listed on the Track record page, including the ones that failed.

| Idea | Result |
|---|---|
| The old app's rule "recent trend continues" | Failed at every horizon |
| Averaging three sets of trees | Passed 1 of 10 forecasts by a tiny margin, about what luck gives. Not used |
| Learning from 53 coins, 20 of them dead, for up or down | Failed at every horizon |
| Volatility from hourly candles | Passed for 1 day, with 0.5% less range error, and was not worse at any horizon. **Used since model v2.2** |
| Learning from 53 coins for "stronger than the middle coin" | Passed for 1, 3 and 7 days, not for 14 and 30. **Used for 1 to 7 days since model v2.3** |
| Chance of a big move (over 5% in 1 day, over 10% in 7 days) | Clearly better than each coin's usual rate. **Shown since model v2.3** |
| Implied volatility from Bitcoin options (DVOL) for the range | Failed at every horizon |
| Stablecoin supply | Passed only "stronger coin, 7 days", by a tiny margin: the same test a different random seed alone passed. Luck; not used |
| US stocks and the dollar (S&P 500, Nasdaq, dollar index) | The same single tiny pass as stablecoins. Not used |
| Bitcoin ETF flows (from January 2024) | The same single tiny pass. Not used |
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
| `more-coins-strength` | "Stronger than the middle coin" learned from 53 coins |
| `big-moves` | The chance of a big move against each coin's usual rate |
| `implied-volatility` | The range with and without Bitcoin options volatility (downloads it first) |
| `stablecoins` | Up or down and stronger coin, with the stablecoin supply (downloads it first) |
| `stocks-dollar` | The same with US stocks and the dollar (uses the saved FRED series) |
| `etf-flows` | The same with Bitcoin ETF flows (downloads them first) |

## Commands

```
bin\oracle.exe serve [--port 8000] [--open]   start the app (start.cmd runs this with --open)
bin\oracle.exe sync                           download new prices and the other data
bin\oracle.exe backtest                       measure the model and the trade plans on past data it had not seen
bin\oracle.exe forecast BTC                   print the forecast for one coin
bin\oracle.exe experiment <name>              test an idea against the model (see above)
bin\oracle.exe mcp                            the Claude Code connector (started by Claude Code)
```

Set `ORACLE_DB` to use another database file, and `ORACLE_LOG=oracle=debug` for more detail in the log.

## Project structure

```
build.cmd, start.cmd    double-click build and start
.mcp.json               registers the Claude Code connector
.claude/skills/         /oracle-brief, /score-news and /signal-report
docs/images/            the screenshots in this file
engine/                 the Rust program
  src/data/             Binance, CoinGecko, Fear & Greed, news feeds
  src/model/            logistic regression, boosted trees, price range, paths
  src/eval/             walk-forward test, metrics, report, experiments, trade test
  src/features.rs       the 39 inputs
  src/forecast.rs       today's forecasts
  src/ledger.rs         saved forecasts and their results
  src/trades.rs         trade plans: stop and target, saving, judging, reports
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
- No automatic trading: the trade plans are for reading, and the app never connects to an exchange account.

## Disclaimer

Crypto Oracle is for education and research only. Its forecasts are often wrong, even the confident ones, and past accuracy does not promise future accuracy. The trade plans were about break-even in tests, and trading with leverage can lose more than the stop-loss suggests. Never use it as the only basis for a financial decision, and never invest more than you can afford to lose.

## License

MIT. See [LICENSE](LICENSE).

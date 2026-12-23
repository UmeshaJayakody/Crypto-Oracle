---
name: oracle-brief
description: Explains Crypto Oracle's newest forecast for one coin in plain words, with how often such forecasts were right in tests. Use when the user asks what the oracle predicts for a coin, or about a coin's outlook in this project.
argument-hint: "[coin, for example BTC or solana]"
allowed-tools: mcp__oracle__get_forecast mcp__oracle__get_market_snapshot mcp__oracle__get_track_record mcp__oracle__get_signals
---

# Oracle brief

Explain the newest Crypto Oracle forecast for: $ARGUMENTS

If no coin was given, use Bitcoin.

## Steps

1. Call `get_forecast` with the coin. If it fails, give the reason it returns and suggest a CoinGecko id
   (for example `the-open-network`).
2. Call `get_market_snapshot` for context: Fear & Greed, Bitcoin's share, and where this coin ranks
   among the tested coins over 7 days. Call `get_signals` and look for this coin's signals.
3. Write a brief of about 150 to 250 words, in this order:
   - **Price ranges.** Where the price should be in 7 and 30 days: the 50% and 80% ranges with their
     percent changes. Say that in tests the 80% range held about 8 times in 10 up to 14 days, and
     that the 30-day range is less certain (`tested_reliable` is false there).
   - **Next day.** The call (`up`, `leaning up`, `no clear call`, ...) with its chance, and how often
     forecasts that confident were right in tests (`measured.right` and `margin95`). If the margin
     reaches down to 50%, say plainly that this is close to a coin flip.
   - **Against the other coins.** The 7- and 30-day chances of beating the middle coin, with the same
     rule.
   - **What drives it.** The two or three biggest entries of `what_moves_the_next_day_chance`, in
     plain words.
   - **Big moves.** The chance of a move over 5% by tomorrow and over 10% in 7 days (`big_move`),
     next to `usual_for_this_coin`. Say it tells how bumpy, not which way. In tests these chances
     held about as often as they said (from `get_track_record`, `big_move.said_vs_happened`).
   - **Mood.** Fear & Greed and the expected size of the next day's move.
   - **Trade plan.** If the coin has a signal with `plan: true`, give its side, entry, stop-loss, target
     and end day, and its kind's tested result (`trade_test`: net per trade from 2024, and the verdict;
     "small-edge" means it could be luck). If its signals have no plan, give the reason in one line.
4. If a tool returns a `warning` (for example prices that could not be refreshed), say so first.

## Rules

- Use only numbers the tools return. Name the date of the closing prices they are based on.
- Never present a forecast as certain and never give buy or sell advice.
- If the coin is not part of the accuracy test (`part_of_the_accuracy_test` is false), say that its
  forecast is less certain.
- End with: "Research tool, not financial advice."

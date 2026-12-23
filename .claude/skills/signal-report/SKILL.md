---
name: signal-report
description: Writes a plain-English weekly or monthly report of Crypto Oracle's signals and trade plans, with how each ended and the profit or loss after costs. Use when the user asks for a signal report, a weekly or monthly report, or how the trade plans did.
---

# Signal report

Use the `get_signal_report` tool of the `oracle` connector, and `get_signals` for today's plans.

## Steps

1. Read the period from the arguments: "week" (default) or "month", and optionally a date such as
   2026-12-21 for an earlier period. Call `get_signal_report` with them. If the user named a
   currency, pass it.
2. Write the report for the user, in plain words and short sentences:
   - The period (dates) and how many trade plans were given and closed.
   - How they ended: target hit, stopped out, ended at the last close. Won and lost.
   - The result after costs: average per trade, and what an account risking 1% per trade gained
     or lost (the sum of R, in percent).
   - The best and the worst trade, with coin, side and result.
   - Results by kind of trade and by coin, only where there were at least two trades.
   - How the signals without a plan did, the next-day calls (right out of settled), and the big-move
     forecasts (came out of settled, against the average chance given).
   - Days the app was off, if any.
   - Compare with `same_plans_in_tests`: the average and the worst test month. Say plainly that one
     week or month says little, because results swing widely.
3. If nothing closed in the period, say so, say how many plans are still open, and when the first
   signals were saved.
4. End with one line: this is a research tool, not financial advice.

Never invent numbers: use only what the tools return. Prices come in the currency asked for.

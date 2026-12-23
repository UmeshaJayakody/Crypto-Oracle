"use client";

import Link from "next/link";
import { useMemo } from "react";
import { clsx } from "clsx";
import { PlanCard } from "@/components/signals/PlanCard";
import { ClosedTrades, OpenTrades } from "@/components/signals/TradeTables";
import { Card, Notice } from "@/components/ui/Card";
import { CoinIcon } from "@/components/ui/CoinIcon";
import { Explain } from "@/components/ui/Explain";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type {
  BacktestReport,
  FearGreed,
  ForecastList,
  MarketList,
  NewsItem,
  SignalBoard,
  TrackRecord,
} from "@/lib/engine-types";
import { formatDay, formatPct } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { averageScore, moodOf } from "@/lib/mood";
import { findSignals, type Signal, type Tone } from "@/lib/signals";
import { formatNet, formatR, freshMonths, otherSignals, type OtherSignal } from "@/lib/trades";

export default function SignalsPage() {
  const { settings } = useSettings();
  const currency = settings?.currency;
  const { data: board, error } = useApi<SignalBoard>(currency ? `/api/signals?vs_currency=${currency}` : null, 60);
  const { data: forecasts } = useApi<ForecastList>(currency ? `/api/forecast?vs_currency=${currency}` : null, 300);
  const { data: record } = useApi<TrackRecord>("/api/track-record", 3600);
  const { data: market } = useApi<MarketList>(
    currency ? `/api/coins/list?vs_currency=${currency}&per_page=100` : null,
    120,
  );
  const report = record?.backtest;
  const plans = board?.today.filter((s) => s.plan) ?? [];
  const others = useMemo(() => otherSignals(board?.today ?? [], report), [board, report]);
  const bigs = useMemo(
    () => findSignals(forecasts?.coins ?? [], report).filter((s) => s.kind === "big"),
    [forecasts, report],
  );
  const coin = (id: string) => market?.coins.find((c) => c.id === id);
  const week = board?.week;

  return (
    <div className="mx-auto max-w-[1300px] space-y-4 p-4 sm:p-6">
      <div>
        <h1 className="font-display text-2xl">Signals</h1>
        <p className="mt-1 max-w-3xl text-sm leading-relaxed text-oracle-soft">
          Today&apos;s signals for the 12 tested coins. A signal becomes a <b className="text-oracle-text">trade plan</b>,
          with an entry, a stop-loss, a target and a position size, only if its kind of trade made money after fees in
          tests. Every signal is saved before its result is known, and judged when it ends.
        </p>
        <p className="mt-2 text-xs text-oracle-muted">
          A research tool, not financial advice. With leverage, a sudden gap can cost more than the stop suggests.
        </p>
      </div>

      {error && !board && <Notice bad={error.status !== 503}>{error.message}</Notice>}
      {!board && !error && <LoadingSkeleton className="h-96" />}

      {board && settings && (
        <>
          <div className="grid grid-cols-2 gap-3 xl:grid-cols-4">
            <Tile value={plans.length} label="Trade plans today" text="from the close the forecasts used" />
            <Tile value={board.open.length} label="Open trades" text="plans still running" />
            <Tile
              value={week ? `${week.wins} / ${week.trades}` : "—"}
              label="Won this week"
              text="trade plans closed since Monday that made money after costs"
            />
            <Tile
              value={week && week.trades > 0 ? formatPct(week.r_sum * settings.risk_pct, 1) : "—"}
              label="This week's result"
              text={`an account risking ${settings.risk_pct}% on each closed plan`}
            />
          </div>

          <Card
            title="Today's trade plans"
            aside={
              board.as_of && (
                <span className="text-xs text-oracle-muted">from prices up to the close of {formatDay(board.as_of)} (UTC)</span>
              )
            }
          >
            {report && <TestSummary report={report} risk={settings.risk_pct} />}
            {plans.length === 0 ? (
              <Notice>
                No trade plans today. Either no signal of a kind that made money in tests came up, or the coins that had
                one still have an open plan. Waiting is part of the plan.
              </Notice>
            ) : (
              <div className="grid gap-3 xl:grid-cols-2">
                {plans.map((p) => (
                  <PlanCard
                    key={`${p.coin_id}-${p.kind}-${p.horizon}`}
                    plan={p}
                    report={report}
                    settings={settings}
                    currency={board.currency}
                    image={coin(p.coin_id)?.image}
                    now={coin(p.coin_id)?.price}
                  />
                ))}
              </div>
            )}
          </Card>

          {board.open.length > 0 && (
            <Card title="Open trades">
              <OpenTrades rows={board.open} currency={board.currency} priceOf={(id) => coin(id)?.price} />
            </Card>
          )}

          <Card
            title="Closed in the last 14 days"
            aside={
              <Link href="/reports" className="text-xs text-oracle-cyan hover:underline">
                Weekly and monthly reports →
              </Link>
            }
          >
            {board.closed.length === 0 ? (
              <Notice>
                No trade plan has ended yet{board.first_day ? ` since the first one on ${formatDay(board.first_day)}` : ""}.
                Each plan is judged on the daily closes after it: target hit, stopped out, or ended at its last day.
              </Notice>
            ) : (
              <ClosedTrades rows={board.closed} currency={board.currency} />
            )}
          </Card>

          <Card title="Other signals today">
            <p className="mb-3 text-sm text-oracle-soft">
              These signals have no trade plan, for the reason under each one. They are still saved and judged, and the
              reports show how they did.
            </p>
            {others.length === 0 && bigs.length === 0 ? (
              <Notice>No other signals today.</Notice>
            ) : (
              <ul className="divide-y divide-white/[0.06]">
                {others.map((s) => (
                  <OtherRow key={s.key} signal={s} image={coin(s.coinId)?.image} />
                ))}
                {bigs.map((s) => (
                  <SignalRow key={s.key} signal={s} image={coin(s.coinId)?.image} />
                ))}
              </ul>
            )}
          </Card>

          <div className="grid gap-4 xl:grid-cols-2">
            <HowChosen />
            <MoodCard names={Object.fromEntries((forecasts?.coins ?? []).map((c) => [c.coin_id, c.name]))} />
          </div>
        </>
      )}
    </div>
  );
}

/** What the trade test found, in plain words, above today's plans. */
function TestSummary({ report, risk }: { report: BacktestReport; risk: number }) {
  if (report.trades.length === 0) {
    return <div className="mb-4"><Notice>The trade test has not run yet, so there are no trade plans.</Notice></div>;
  }
  const passing = report.trades.filter((t) => t.verdict !== "not-worth");
  const proven = passing.filter((t) => t.verdict === "proven");
  const nextDayLost = report.trades.filter((t) => t.kind === "next-day").every((t) => t.verdict === "not-worth");
  const all = report.plans;
  const months = freshMonths(all.months);
  return (
    <div className="mb-4 rounded-xl border border-oracle-amber/30 bg-oracle-amber/[0.06] px-4 py-3 text-sm leading-relaxed text-oracle-soft">
      <p>
        <b className="text-oracle-text">What the tests found:</b> {passing.length} of {report.trades.length} kinds of
        trade made money after fees from 2024 on, {proven.length === 0 ? "but none clearly: each could be luck" : `${proven.length} of them clearly`}.
        {nextDayLost && " Next-day up-or-down calls lost money after fees, so they never get a trade plan."}
      </p>
      {all.fresh_r && all.fresh_net && (
        <p className="mt-1">
          Taken together, one plan per coin at a time, the plans made {formatR(all.fresh_r.accuracy)} per trade from 2024
          on (margin {formatR(all.fresh_r.low)} to {formatR(all.fresh_r.high)}), {formatNet(all.fresh_net.accuracy)} of
          the position after costs: about break-even. At {risk}% risk per trade, the average month was{" "}
          {formatPct(months.average * risk, 1)}, the worst {formatPct(months.worst * risk, 1)}, and{" "}
          {months.losing} of {months.list.length} months lost money.
          <Explain>
            R is the result of a trade in units of the money planned to lose at its stop. Risking 1% of an account per
            trade, +1R adds 1% and a stop costs about 1%.
          </Explain>
        </p>
      )}
    </div>
  );
}

function Tile({ value, label, text }: { value: React.ReactNode; label: string; text: string }) {
  return (
    <div className="glass-static px-5 py-4">
      <div className="text-xs text-oracle-muted">{label}</div>
      <div className="mt-1 text-3xl font-semibold tabular-nums">{value}</div>
      <div className="mt-1 text-xs text-oracle-muted">{text}</div>
    </div>
  );
}

function OtherRow({ signal: s, image }: { signal: OtherSignal; image?: string }) {
  const up = s.side === "long";
  return (
    <li className="relative grid gap-x-4 gap-y-1 py-3 hover:bg-white/[0.02] md:grid-cols-[200px_minmax(0,1fr)_auto]">
      <Link
        href={`/coin?id=${s.coinId}`}
        className="flex items-center gap-2.5 self-start after:absolute after:inset-0"
        aria-label={`${s.name}: ${s.title}`}
      >
        <CoinIcon src={image} ticker={s.ticker} size={22} />
        <span className="font-medium">{s.name}</span>
        <span className="font-mono text-xs text-oracle-muted">{s.ticker}</span>
      </Link>
      <div className="min-w-0">
        <p className={clsx("font-medium", up ? "text-oracle-up-text" : "text-oracle-down-text")}>
          <span aria-hidden>{up ? "▲" : "▼"} </span>
          {s.title}
        </p>
        <p className="mt-0.5 text-xs leading-relaxed text-oracle-muted">{s.reason}</p>
      </div>
      <div className="flex items-start gap-2 md:justify-end">
        <Badge strong={s.strong} />
      </div>
    </li>
  );
}

function Badge({ strong }: { strong: boolean }) {
  return (
    <span
      className={clsx(
        "rounded-full border px-2 py-0.5 text-[11px] whitespace-nowrap",
        strong ? "border-oracle-cyan/50 text-oracle-cyan" : "border-white/10 text-oracle-muted",
      )}
    >
      {strong ? "Strong" : "Moderate"}
    </span>
  );
}

const TONE_TEXT: Record<Tone, string> = {
  up: "text-oracle-up-text",
  down: "text-oracle-down-text",
  warn: "text-oracle-amber",
  calm: "text-oracle-soft",
};
const TONE_MARK: Record<Tone, string> = { up: "▲", down: "▼", warn: "!", calm: "–" };

/** A big-move warning: no direction, so never a trade, but worth knowing before one. */
function SignalRow({ signal: s, image }: { signal: Signal; image?: string }) {
  return (
    <li className="relative grid gap-x-4 gap-y-1 py-3 hover:bg-white/[0.02] md:grid-cols-[200px_minmax(0,1fr)_auto]">
      <Link
        href={`/coin?id=${s.coinId}`}
        className="flex items-center gap-2.5 self-start after:absolute after:inset-0"
        aria-label={`${s.name}: ${s.title}`}
      >
        <CoinIcon src={image} ticker={s.ticker} size={22} />
        <span className="font-medium">{s.name}</span>
        <span className="font-mono text-xs text-oracle-muted">{s.ticker}</span>
      </Link>
      <div className="min-w-0">
        <p className="flex flex-wrap items-baseline gap-x-2">
          <span className={clsx("font-medium", TONE_TEXT[s.tone])}>
            <span aria-hidden>{TONE_MARK[s.tone]} </span>
            {s.title}
          </span>
          <span className="font-mono text-xs text-oracle-soft tabular-nums">{s.value}</span>
        </p>
        <p className="mt-0.5 text-xs leading-relaxed text-oracle-muted">
          A warning, not a trade: it says how big moves may be, not which way.{s.tested ? ` ${s.tested}` : ""}
        </p>
      </div>
      <div className="flex items-start gap-2 md:justify-end">
        <Badge strong={s.strong} />
      </div>
    </li>
  );
}

function HowChosen() {
  return (
    <Card title="How trade plans are made">
      <ul className="list-disc space-y-2 pl-5 text-sm leading-relaxed text-oracle-soft">
        <li>
          <span className="text-oracle-text">Signals:</span> a next-day call, or a coin likely to do better (long) or
          worse (short) than most of the 12 coins over 1 to 30 days, at the moderate or strong confidence level.
        </li>
        <li>
          <span className="text-oracle-text">Stop and target:</span> set from the expected size of moves over the
          holding period, by the rule that did best in 2020–2023 tests. The years from 2024 then decide whether that
          kind of trade gets a plan.
        </li>
        <li>
          <span className="text-oracle-text">Costs:</span> 0.05% futures fee and 0.02% slippage on entry and on exit,
          plus the real funding rate. When a day touched both the stop and the target, the test counts a loss.
        </li>
        <li>
          <span className="text-oracle-text">One at a time:</span> at most one plan per coin, and no new one until the
          last has ended.
        </li>
        <li>
          Most trades still lose or end flat. Over many trades the tested edge is small, so never risk money you need.
        </li>
      </ul>
    </Card>
  );
}

/** Fear & Greed and the news mood: shown for context, because neither has passed a test yet. */
function MoodCard({ names }: { names: Record<string, string> }) {
  const { data: fear } = useApi<FearGreed>("/api/sentiment/fear-greed/current", 3600);
  const { data: news } = useApi<NewsItem[]>("/api/news?hours_back=48&limit=300", 600);
  const byCoin = useMemo(() => {
    const groups = new Map<string, NewsItem[]>();
    for (const n of news ?? []) for (const c of n.coins) groups.set(c, [...(groups.get(c) ?? []), n]);
    return [...groups.entries()]
      .map(([coin, items]) => ({ coin, avg: averageScore(items) }))
      .filter((g): g is { coin: string; avg: { value: number; count: number } } => !!g.avg && g.avg.count >= 2)
      .sort((a, b) => b.avg.count - a.avg.count)
      .slice(0, 6);
  }, [news]);

  return (
    <Card
      title="Mood, for context only"
      aside={
        <Explain left>
          Neither of these has passed an accuracy test, so they are not signals. The Fear &amp; Greed index was tested
          and did no better than a coin flip; news scores need a few months of history first.
        </Explain>
      }
    >
      {fear && (
        <p className="text-sm text-oracle-soft">
          Fear &amp; Greed index: <span className="font-semibold text-oracle-text">{Math.round(fear.value)}</span> of 100,{" "}
          {fear.label.toLowerCase()} ({fear.change >= 0 ? "+" : ""}
          {Math.round(fear.change)} since the day before).
        </p>
      )}
      <h3 className="mt-4 mb-2 text-xs text-oracle-muted">News mood, last 48 hours (scored by Claude)</h3>
      {byCoin.length === 0 ? (
        <p className="text-sm text-oracle-muted">
          No scored headlines yet. Run <span className="font-mono">/score-news</span> in Claude Code to score them.
        </p>
      ) : (
        <ul className="space-y-1.5 text-sm">
          {byCoin.map(({ coin, avg }) => {
            const mood = moodOf(avg.value);
            return (
              <li key={coin} className="flex items-baseline gap-2">
                <span className="text-oracle-soft">{coin === "market" ? "Whole market" : (names[coin] ?? coin)}</span>
                <span className="ml-auto font-mono text-xs tabular-nums">
                  {avg.value >= 0 ? "+" : ""}
                  {avg.value.toFixed(2)}
                </span>
                <span
                  className={clsx(
                    "w-16 text-right text-xs",
                    mood === "good" ? "text-oracle-up-text" : mood === "bad" ? "text-oracle-down-text" : "text-oracle-muted",
                  )}
                >
                  {mood === "good" ? "positive" : mood === "bad" ? "negative" : "neutral"}
                </span>
                <span className="w-24 text-right text-xs text-oracle-muted">{avg.count} headlines</span>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}

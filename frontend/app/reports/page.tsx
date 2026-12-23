"use client";

import Link from "next/link";
import { useState } from "react";
import { clsx } from "clsx";
import { RunningResult } from "@/components/signals/RunningResult";
import { ClosedTrades } from "@/components/signals/TradeTables";
import { Card, Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { Explain } from "@/components/ui/Explain";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { Group, PlanTest, SignalReport, Totals, TrackRecord } from "@/lib/engine-types";
import { formatDay, formatPct, formatShare } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { download, formatNet, freshMonths, tradesCsv } from "@/lib/trades";

type Period = "week" | "month";

const monthName = (day: string) =>
  new Date(`${day}T00:00:00Z`).toLocaleDateString("en-GB", { timeZone: "UTC", month: "long", year: "numeric" });

export default function ReportsPage() {
  const { settings } = useSettings();
  const currency = settings?.currency;
  const [period, setPeriod] = useState<Period>("week");
  const [date, setDate] = useState<string | null>(null);
  const url = currency
    ? `/api/signals/report?period=${period}&vs_currency=${currency}${date ? `&date=${date}` : ""}`
    : null;
  const { data: r, error } = useApi<SignalReport>(url, 300);
  const { data: record } = useApi<TrackRecord>("/api/track-record", 3600);
  const risk = settings?.risk_pct ?? 1;
  const title = r ? (r.period === "week" ? `${formatDay(r.from, false)} – ${formatDay(r.to)}` : monthName(r.from)) : "";
  const canGoBack = !!r?.first_day && r.from > r.first_day;

  return (
    <div className="mx-auto max-w-[1300px] space-y-4 p-4 sm:p-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="font-display text-2xl">Signal reports</h1>
          <p className="mt-1 max-w-3xl text-sm leading-relaxed text-oracle-soft">
            How the signals and trade plans of a week or a month turned out, after fees, slippage and funding. Every
            signal was saved before its result was known and cannot be changed. A week runs Monday to Sunday (UTC).
          </p>
        </div>
        <div className="no-print flex flex-wrap items-center gap-3">
          <Choices<Period>
            label="Report"
            options={[
              { value: "week", label: "Weekly" },
              { value: "month", label: "Monthly" },
            ]}
            value={period}
            onChange={(p) => setPeriod(p)}
          />
        </div>
      </div>

      {error && !r && <Notice bad>{error.message}</Notice>}
      {!r && !error && <LoadingSkeleton className="h-96" />}

      {r && (
        <>
          <div className="flex flex-wrap items-center gap-3">
            <button type="button" className="chip no-print" disabled={!canGoBack} onClick={() => setDate(r.previous)} aria-label="Earlier period">
              ←
            </button>
            <h2 className="font-display text-xl">{title}</h2>
            <button type="button" className="chip no-print" disabled={!r.next} onClick={() => r.next && setDate(r.next)} aria-label="Later period">
              →
            </button>
            {date && (
              <button type="button" className="chip no-print" onClick={() => setDate(null)}>
                This {period}
              </button>
            )}
            <div className="no-print ml-auto flex gap-2">
              <button
                type="button"
                className="chip"
                disabled={r.closed.length === 0}
                onClick={() => download(`signals-${r.period}-${r.from}.csv`, tradesCsv(r.closed, r.currency))}
              >
                Download CSV
              </button>
              <button type="button" className="chip" onClick={() => window.print()}>
                Print
              </button>
            </div>
          </div>

          {!r.first_day && (
            <Notice>
              No signals are saved yet. The app saves them after each daily close (00:00 UTC) while it is running, so
              the first report fills in from the next close. Until then, the test results below show what a month
              looked like on past data.
            </Notice>
          )}

          <div className="grid grid-cols-2 gap-3 xl:grid-cols-5">
            <Tile value={String(r.plans_given)} label="Trade plans given" text={`of ${r.signals_given} signals saved`} />
            <Tile
              value={String(r.plans.trades)}
              label="Plans closed"
              text={`${r.plans.wins} made money, ${r.plans.trades - r.plans.wins} did not`}
            />
            <Tile
              value={r.plans.trades ? formatNet(r.plans.net_average) : "—"}
              label="Per trade, after costs"
              text="average result of the closed plans"
              tone={r.plans.trades ? r.plans.net_average : undefined}
            />
            <Tile
              value={r.plans.trades ? formatPct(r.plans.r_sum * risk, 1) : "—"}
              label={`Account at ${risk}% risk`}
              text="if every closed plan was taken"
              tone={r.plans.trades ? r.plans.r_sum : undefined}
            />
            <Tile
              value={String(r.days_missed)}
              label="Days missed"
              text={`the app was off; ${r.days_recorded} ${r.days_recorded === 1 ? "day" : "days"} recorded`}
            />
          </div>

          <div className="grid gap-4 xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
            <Card title="Closed trade plans">
              {r.closed.length === 0 ? (
                <Notice>
                  No trade plan closed in this {r.period}.
                  {r.still_open > 0 && ` ${r.still_open} plan${r.still_open === 1 ? " given in it is" : "s given in it are"} still open.`}
                </Notice>
              ) : (
                <>
                  <RunningResult rows={r.closed} risk={risk} />
                  <div className="mt-4">
                    <ClosedTrades rows={r.closed} currency={r.currency} />
                  </div>
                </>
              )}
            </Card>
            <div className="space-y-4">
              <Card title="How the plans ended">
                <Ends totals={r.plans} />
              </Card>
              <Card title="Other checks in this period">
                <ul className="space-y-2 text-sm text-oracle-soft">
                  <li>
                    <span className="text-oracle-text">Signals without a plan</span>, judged by the same rules:{" "}
                    {r.others.trades === 0
                      ? "none ended."
                      : `${r.others.trades} ended, ${r.others.wins} made money, ${formatNet(r.others.net_average)} per trade after costs.`}
                  </li>
                  <li>
                    <span className="text-oracle-text">Next-day up or down calls:</span>{" "}
                    {r.calls.settled === 0
                      ? "none settled."
                      : `right ${r.calls.right} of ${r.calls.settled} times (${formatShare(r.calls.right / r.calls.settled, 0)}). A coin flip is right half the time.`}
                  </li>
                  {r.big_moves.map((b) => (
                    <li key={b.horizon}>
                      <span className="text-oracle-text">
                        Big moves ({b.threshold_pct}% in {b.horizon === 1 ? "a day" : `${b.horizon} days`}):
                      </span>{" "}
                      {b.settled === 0
                        ? "none settled."
                        : `came ${b.happened} of ${b.settled} times (${formatShare(b.happened / b.settled, 0)}); the forecasts said ${formatShare(b.said, 0)} on average.`}
                    </li>
                  ))}
                </ul>
              </Card>
            </div>
          </div>

          {(r.by_kind.length > 0 || r.by_coin.length > 0) && (
            <div className="grid gap-4 xl:grid-cols-2">
              <Card title="By kind of trade">
                <Groups groups={r.by_kind} risk={risk} label="Kind" />
              </Card>
              <Card title="By coin">
                <Groups groups={r.by_coin} risk={risk} label="Coin" />
              </Card>
            </div>
          )}

          {record?.backtest && <TestMonths plans={record.backtest.plans} risk={risk} period={r.period as Period} />}

          <p className="text-xs leading-relaxed text-oracle-muted">
            A research tool, not financial advice. Results assume futures trades at the planned prices with 0.05% fee and
            0.02% slippage each way plus funding; real fills can be worse. See the{" "}
            <Link href="/signals" className="text-oracle-cyan hover:underline">Signals page</Link> for today&apos;s plans.
          </p>
        </>
      )}
    </div>
  );
}

function Tile({ value, label, text, tone }: { value: string; label: string; text: string; tone?: number }) {
  return (
    <div className="glass-static px-5 py-4">
      <div className="text-xs text-oracle-muted">{label}</div>
      <div
        className={clsx(
          "mt-1 text-2xl font-semibold tabular-nums",
          tone === undefined ? "" : tone >= 0 ? "text-oracle-up-text" : "text-oracle-down-text",
        )}
      >
        {value}
      </div>
      <div className="mt-1 text-xs text-oracle-muted">{text}</div>
    </div>
  );
}

function Ends({ totals: t }: { totals: Totals }) {
  if (t.trades === 0) return <p className="text-sm text-oracle-muted">Nothing closed yet.</p>;
  const rows: [string, number, string][] = [
    ["Target hit", t.target, "bg-oracle-up"],
    ["Stopped out", t.stop, "bg-oracle-down"],
    ["Ended at the last close", t.ended, "bg-white/40"],
  ];
  return (
    <ul className="space-y-2 text-sm">
      {rows.map(([label, n, color]) => (
        <li key={label} className="grid grid-cols-[150px_minmax(0,1fr)_40px] items-center gap-3">
          <span className="text-oracle-soft">{label}</span>
          <span className="h-2 rounded-full bg-white/[0.06]">
            <span className={clsx("block h-2 rounded-full", color)} style={{ width: `${(100 * n) / t.trades}%` }} />
          </span>
          <span className="text-right font-mono tabular-nums">{n}</span>
        </li>
      ))}
    </ul>
  );
}

function Groups({ groups, risk, label }: { groups: Group[]; risk: number; label: string }) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-sm">
        <thead className="text-left text-xs text-oracle-muted">
          <tr>
            <th scope="col" className="py-2 pr-2 font-normal">{label}</th>
            <th scope="col" className="px-2 py-2 text-right font-normal">Closed</th>
            <th scope="col" className="px-2 py-2 text-right font-normal">Made money</th>
            <th scope="col" className="px-2 py-2 text-right font-normal">Per trade</th>
            <th scope="col" className="py-2 pl-2 text-right font-normal">At {risk}% risk</th>
          </tr>
        </thead>
        <tbody>
          {groups.map((g) => (
            <tr key={g.name} className="border-t border-white/[0.05]">
              <td className="py-1.5 pr-2">{g.name}</td>
              <td className="px-2 py-1.5 text-right font-mono tabular-nums">{g.totals.trades}</td>
              <td className="px-2 py-1.5 text-right font-mono tabular-nums">{g.totals.wins}</td>
              <td className={clsx("px-2 py-1.5 text-right font-mono tabular-nums", g.totals.net_average >= 0 ? "text-oracle-up-text" : "text-oracle-down-text")}>
                {formatNet(g.totals.net_average)}
              </td>
              <td className="py-1.5 pl-2 text-right font-mono tabular-nums">{formatPct(g.totals.r_sum * risk, 1)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** What the trade plans did in each month of the test, as a yardstick for the live reports. */
function TestMonths({ plans, risk, period }: { plans: PlanTest; risk: number; period: Period }) {
  const m = freshMonths(plans.months);
  if (m.list.length === 0) return null;
  return (
    <Card
      title="For comparison: the same plans in tests"
      aside={
        <Explain left>
          The trade plans as the site gives them, run on 2024–2026 prices the model had not learned from. The kinds of
          trade were picked by these same years, so the results flatter a little.
        </Explain>
      }
    >
      <p className="text-sm leading-relaxed text-oracle-soft">
        At {risk}% risk per trade, an average test month made {formatPct(m.average * risk, 1)}
        {period === "week" && ` (about ${formatPct((m.average * risk) / 4.35, 1)} a week)`}. The best month made{" "}
        {formatPct(m.best * risk, 1)} and the worst {formatPct(m.worst * risk, 1)}; {m.losing} of {m.list.length} months
        lost money. A single week or month says little on its own: results swing widely.
      </p>
      <details className="mt-3">
        <summary className="cursor-pointer text-sm text-oracle-cyan">Every test month</summary>
        <div className="mt-2 max-h-96 overflow-y-auto">
          <table className="w-full text-sm">
            <thead className="sticky top-0 bg-[#0d1220] text-left text-xs text-oracle-muted">
              <tr>
                <th scope="col" className="py-2 pr-2 font-normal">Month</th>
                <th scope="col" className="px-2 py-2 text-right font-normal">Plans closed</th>
                <th scope="col" className="px-2 py-2 text-right font-normal">Made money</th>
                <th scope="col" className="px-2 py-2 text-right font-normal">Per trade</th>
                <th scope="col" className="py-2 pl-2 text-right font-normal">At {risk}% risk</th>
              </tr>
            </thead>
            <tbody>
              {[...m.list].reverse().map((x) => (
                <tr key={x.month} className="border-t border-white/[0.05]">
                  <td className="py-1.5 pr-2">{monthName(`${x.month}-01`)}</td>
                  <td className="px-2 py-1.5 text-right font-mono tabular-nums">{x.trades}</td>
                  <td className="px-2 py-1.5 text-right font-mono tabular-nums">{x.wins}</td>
                  <td className={clsx("px-2 py-1.5 text-right font-mono tabular-nums", x.net >= 0 ? "text-oracle-up-text" : "text-oracle-down-text")}>
                    {formatNet(x.net)}
                  </td>
                  <td className={clsx("py-1.5 pl-2 text-right font-mono tabular-nums", x.r_sum >= 0 ? "text-oracle-up-text" : "text-oracle-down-text")}>
                    {formatPct(x.r_sum * risk, 1)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </Card>
  );
}

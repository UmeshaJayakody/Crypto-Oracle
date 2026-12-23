import { clsx } from "clsx";
import { Card } from "@/components/ui/Card";
import { Explain } from "@/components/ui/Explain";
import type { BacktestReport, Score } from "@/lib/engine-types";
import { formatPct, formatShare } from "@/lib/formatters";
import { VERDICT_WORDS, formatNet, formatR, freshMonths, kindLabel } from "@/lib/trades";

function margin(s: Score | null, show: (v: number) => string) {
  return s ? `${show(s.low)} to ${show(s.high)}` : "—";
}

/** Each kind of trade plan in the test: its rule, how it did from 2024 on, and the verdict. */
export function TradeTests({ report }: { report: BacktestReport }) {
  if (report.trades.length === 0) return null;
  const all = report.plans;
  const months = freshMonths(all.months);
  return (
    <Card
      title="Trade plans in tests"
      aside={
        <Explain left>
          Every signal of the test traded as a futures position, with 0.05% fee and 0.02% slippage each way plus the
          real funding rate. Each kind keeps the stop and target rule that did best in 2020–2023; the trades from 2024 on
          then decide. R is the result in units of the money planned to lose at the stop.
        </Explain>
      }
    >
      <div className="overflow-x-auto">
        <table className="w-full min-w-[900px] text-sm">
          <caption className="sr-only">Each kind of trade plan in the test</caption>
          <thead className="text-left text-xs text-oracle-muted">
            <tr>
              <th scope="col" className="py-2 pr-2 font-normal">Kind of trade</th>
              <th scope="col" className="px-2 py-2 font-normal">Stop, target</th>
              <th scope="col" className="px-2 py-2 text-right font-normal">Trades from 2024</th>
              <th scope="col" className="px-2 py-2 text-right font-normal">Made money</th>
              <th scope="col" className="px-2 py-2 text-right font-normal">Per trade after costs</th>
              <th scope="col" className="px-2 py-2 text-right font-normal">R per trade (margin)</th>
              <th scope="col" className="py-2 pl-2 font-normal">Verdict</th>
            </tr>
          </thead>
          <tbody>
            {report.trades.map((t) => (
              <tr key={`${t.kind}-${t.horizon}-${t.level}`} className="border-t border-white/[0.05]">
                <td className="py-1.5 pr-2 whitespace-nowrap">{kindLabel(t.kind, t.horizon, t.level)}</td>
                <td className="px-2 py-1.5 whitespace-nowrap text-oracle-soft">
                  {t.stop_sigma}× move, {t.target_sigma === null ? "no target" : `${t.target_sigma}× move`}
                </td>
                <td className="px-2 py-1.5 text-right font-mono tabular-nums">{t.fresh_trades.toLocaleString("en-US")}</td>
                <td className="px-2 py-1.5 text-right font-mono tabular-nums">
                  {t.fresh_win ? formatShare(t.fresh_win.accuracy, 0) : "—"}
                </td>
                <td
                  className={clsx(
                    "px-2 py-1.5 text-right font-mono tabular-nums",
                    (t.fresh_net?.accuracy ?? 0) >= 0 ? "text-oracle-up-text" : "text-oracle-down-text",
                  )}
                >
                  {t.fresh_net ? formatNet(t.fresh_net.accuracy) : "—"}
                </td>
                <td className="px-2 py-1.5 text-right font-mono whitespace-nowrap tabular-nums">
                  {t.fresh_r ? formatR(t.fresh_r.accuracy, 3) : "—"}{" "}
                  <span className="text-xs text-oracle-muted">({margin(t.fresh_r, (v) => formatR(v, 2))})</span>
                </td>
                <td
                  className={clsx(
                    "py-1.5 pl-2 whitespace-nowrap",
                    t.verdict === "proven"
                      ? "text-oracle-up-text"
                      : t.verdict === "small-edge"
                        ? "text-oracle-amber"
                        : "text-oracle-muted",
                  )}
                >
                  {VERDICT_WORDS[t.verdict]}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {all.fresh_r && (
        <p className="mt-3 text-sm leading-relaxed text-oracle-soft">
          <span className="text-oracle-text">All plans together</span>, as the site gives them (one open plan per coin):{" "}
          {all.fresh_trades.toLocaleString("en-US")} trades from 2024, {formatR(all.fresh_r.accuracy, 3)} per trade (margin{" "}
          {margin(all.fresh_r, (v) => formatR(v, 2))}). Risking 1% per trade, the average month was{" "}
          {formatPct(months.average, 1)} and the worst {formatPct(months.worst, 1)}. That is about break-even after costs.
        </p>
      )}
      <p className="mt-2 text-xs leading-relaxed text-oracle-muted">
        &quot;Small edge, could be luck&quot; means the average was above zero but its 95% margin reaches below zero. Only
        those kinds and proven ones get trade plans on the Signals page.
      </p>
    </Card>
  );
}

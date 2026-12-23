import Link from "next/link";
import { clsx } from "clsx";
import type { Exit, TradeRow } from "@/lib/engine-types";
import { formatDay, formatPct, formatPrice } from "@/lib/formatters";
import { EXIT_WORDS, SIDE_WORDS, formatNet, formatR, inFavour, kindLabel } from "@/lib/trades";

const EXIT_TONE: Record<Exit, string> = {
  target: "border-oracle-up/50 text-oracle-up-text",
  stop: "border-oracle-down/50 text-oracle-down-text",
  end: "border-white/15 text-oracle-soft",
};

function Coin({ row }: { row: TradeRow }) {
  return (
    <Link href={`/coin?id=${row.coin_id}`} className="hover:underline">
      <span className="font-medium">{row.name}</span>{" "}
      <span className="font-mono text-xs text-oracle-muted">{row.ticker}</span>
    </Link>
  );
}

function Side({ row }: { row: TradeRow }) {
  const long = row.side === "long";
  return (
    <span className={long ? "text-oracle-up-text" : "text-oracle-down-text"}>
      {long ? "▲" : "▼"} {SIDE_WORDS[row.side]}
    </span>
  );
}

const th = "px-2 py-2 font-normal whitespace-nowrap";
const td = "px-2 py-2 whitespace-nowrap";

/** Trade plans still running, with how they stand at today's price. */
export function OpenTrades({ rows, currency, priceOf }: { rows: TradeRow[]; currency: string; priceOf: (id: string) => number | undefined }) {
  const money = (v: number) => formatPrice(v, currency);
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[820px] text-sm">
        <caption className="sr-only">Trade plans still running</caption>
        <thead className="text-left text-xs text-oracle-muted">
          <tr>
            <th scope="col" className={th}>Coin</th>
            <th scope="col" className={th}>Trade</th>
            <th scope="col" className={th}>Given for</th>
            <th scope="col" className={`${th} text-right`}>Entry</th>
            <th scope="col" className={`${th} text-right`}>Now</th>
            <th scope="col" className={`${th} text-right`}>So far</th>
            <th scope="col" className={`${th} text-right`}>Stop</th>
            <th scope="col" className={`${th} text-right`}>Target</th>
            <th scope="col" className={`${th} text-right`}>Ends</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const now = priceOf(r.coin_id);
            const moved = now === undefined ? null : inFavour(r.side, r.entry, now);
            return (
              <tr key={r.id} className="border-t border-white/[0.05]">
                <td className={td}><Coin row={r} /></td>
                <td className={td}>
                  <Side row={r} /> <span className="text-xs text-oracle-muted">{kindLabel(r.kind, r.horizon, r.level)}</span>
                </td>
                <td className={td}>{formatDay(r.made_for, false)}</td>
                <td className={`${td} text-right font-mono tabular-nums`}>{money(r.entry)}</td>
                <td className={`${td} text-right font-mono tabular-nums`}>{now === undefined ? "—" : money(now)}</td>
                <td
                  className={clsx(
                    `${td} text-right font-mono tabular-nums`,
                    moved === null ? "" : moved >= 0 ? "text-oracle-up-text" : "text-oracle-down-text",
                  )}
                >
                  {moved === null ? "—" : formatPct(100 * moved, 1)}
                </td>
                <td className={`${td} text-right font-mono tabular-nums`}>{money(r.stop)}</td>
                <td className={`${td} text-right font-mono tabular-nums`}>{r.target === null ? "none" : money(r.target)}</td>
                <td className={`${td} text-right`}>{formatDay(r.ends, false)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** Trade plans that ended, with how and the result after costs. */
export function ClosedTrades({ rows, currency }: { rows: TradeRow[]; currency: string }) {
  const money = (v: number) => formatPrice(v, currency);
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[860px] text-sm">
        <caption className="sr-only">Trade plans that ended</caption>
        <thead className="text-left text-xs text-oracle-muted">
          <tr>
            <th scope="col" className={th}>Coin</th>
            <th scope="col" className={th}>Trade</th>
            <th scope="col" className={th}>Given for</th>
            <th scope="col" className={th}>Closed</th>
            <th scope="col" className={`${th} text-right`}>Entry</th>
            <th scope="col" className={`${th} text-right`}>Exit</th>
            <th scope="col" className={th}>Result</th>
            <th scope="col" className={`${th} text-right`}>After costs</th>
            <th scope="col" className={`${th} text-right`}>R</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const x = r.result;
            if (!x) return null;
            return (
              <tr key={r.id} className="border-t border-white/[0.05]">
                <td className={td}><Coin row={r} /></td>
                <td className={td}>
                  <Side row={r} /> <span className="text-xs text-oracle-muted">{kindLabel(r.kind, r.horizon, r.level)}</span>
                </td>
                <td className={td}>{formatDay(r.made_for, false)}</td>
                <td className={td}>{formatDay(x.closed, false)}</td>
                <td className={`${td} text-right font-mono tabular-nums`}>{money(r.entry)}</td>
                <td className={`${td} text-right font-mono tabular-nums`}>{money(x.price)}</td>
                <td className={td}>
                  <span className={clsx("rounded-full border px-2 py-0.5 text-[11px]", EXIT_TONE[x.how])}>{EXIT_WORDS[x.how]}</span>
                </td>
                <td
                  className={clsx(
                    `${td} text-right font-mono tabular-nums`,
                    x.net >= 0 ? "text-oracle-up-text" : "text-oracle-down-text",
                  )}
                >
                  {formatNet(x.net)}
                </td>
                <td className={`${td} text-right font-mono tabular-nums`}>{formatR(x.r)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

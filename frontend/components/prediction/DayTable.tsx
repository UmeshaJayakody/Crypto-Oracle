import type { CoinForecast } from "@/lib/engine-types";
import { formatDay, formatPrice } from "@/lib/formatters";

/** The same forecast as the chart, in numbers. */
export function DayTable({ forecast, currency, days }: { forecast: CoinForecast; currency: string; days: number }) {
  const money = (v: number) => formatPrice(v, currency);
  return (
    <details className="glass-static p-5">
      <summary className="eyebrow">Day by day</summary>
      <div className="mt-4 max-h-96 overflow-auto">
        <table className="w-full min-w-[560px] text-sm">
          <thead className="sticky top-0 bg-oracle-card text-xs text-oracle-muted">
            <tr>
              <th scope="col" className="py-2 text-left font-normal">Close of (UTC)</th>
              <th scope="col" className="px-3 py-2 text-right font-normal">80% bottom</th>
              <th scope="col" className="px-3 py-2 text-right font-normal">50% bottom</th>
              <th scope="col" className="px-3 py-2 text-right font-normal">Middle</th>
              <th scope="col" className="px-3 py-2 text-right font-normal">50% top</th>
              <th scope="col" className="py-2 pl-3 text-right font-normal">80% top</th>
            </tr>
          </thead>
          <tbody className="font-mono text-[13px] tabular-nums">
            {forecast.range.slice(0, days).map((r) => (
              <tr key={r.day} className="border-t border-white/[0.05]">
                <td className="py-1.5 font-sans">
                  {formatDay(r.date)} <span className="text-xs text-oracle-muted">day {r.day}{!r.reliable && ", less certain"}</span>
                </td>
                <td className="px-3 py-1.5 text-right">{money(r.low80)}</td>
                <td className="px-3 py-1.5 text-right">{money(r.low50)}</td>
                <td className="px-3 py-1.5 text-right">{money(r.middle)}</td>
                <td className="px-3 py-1.5 text-right">{money(r.high50)}</td>
                <td className="py-1.5 pl-3 text-right">{money(r.high80)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </details>
  );
}

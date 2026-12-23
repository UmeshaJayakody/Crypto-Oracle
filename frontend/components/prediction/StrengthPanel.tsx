import { Card } from "@/components/ui/Card";
import { Diverging } from "@/components/ui/Diverging";
import type { CoinForecast, TrackRecord } from "@/lib/engine-types";
import { formatShare } from "@/lib/formatters";
import { dayCount, strengthWords } from "@/lib/wording";

/** The chance of doing better than the middle one of the tested coins. */
export function StrengthPanel({ forecast, record }: { forecast: CoinForecast; record?: TrackRecord }) {
  const learned = record?.backtest?.strength_coins ?? 0;
  return (
    <Card title="Against the other coins">
      <table className="w-full text-sm">
        <thead className="sr-only">
          <tr>
            <th scope="col">Over</th><th scope="col">Chance of doing better</th><th scope="col">Meaning</th>
          </tr>
        </thead>
        <tbody>
          {forecast.strength.map((s) => (
            <tr key={s.horizon}>
              <td className="py-1.5 whitespace-nowrap text-oracle-soft">{dayCount(s.horizon)}</td>
              <td className="py-1.5 pl-3">
                <span className="flex items-center gap-2.5">
                  <span className="w-11 text-right font-mono text-xs tabular-nums">{formatShare(s.chance)}</span>
                  <Diverging value={(s.chance - 0.5) / 0.1} faint={s.confidence === "none"} className="w-16" />
                </span>
              </td>
              <td className="py-1.5 pl-3 text-right text-xs text-oracle-muted">{strengthWords(s)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-3 border-t border-white/[0.07] pt-3 text-xs leading-relaxed text-oracle-muted">
        The chance of doing better than the middle one of the 12 tested coins. A stronger coin can still fall when the
        whole market falls.
        {learned > 12 &&
          ` For 1 to 7 days the model learns from ${learned} coins, including ones that later collapsed, because that tested better.`}
      </p>
    </Card>
  );
}

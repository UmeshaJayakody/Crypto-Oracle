import { clsx } from "clsx";
import { Card } from "@/components/ui/Card";
import { Explain } from "@/components/ui/Explain";
import type { CoinForecast, TrackRecord } from "@/lib/engine-types";
import { formatChance, formatShare } from "@/lib/formatters";
import { bigMoveLabel, bigMoveWords } from "@/lib/wording";

/** The chance of a big move up or down, next to what is usual for the coin. */
export function BigMovePanel({ forecast, record }: { forecast: CoinForecast; record?: TrackRecord }) {
  if (forecast.big_moves.length === 0) return null;
  const tested = record?.backtest?.big_moves.find((b) => b.horizon === 1);
  const top = tested?.buckets.at(-1);
  const bottom = tested?.buckets[0];

  return (
    <Card
      title="Big moves"
      aside={
        <Explain left>
          The chance that the price ends more than this far above or below today&apos;s close, in either direction.
          It says nothing about which way.
        </Explain>
      }
    >
      <table className="w-full text-sm">
        <thead className="text-xs text-oracle-muted">
          <tr>
            <th scope="col" className="pb-2 text-left font-normal">Move</th>
            <th scope="col" className="pb-2 text-right font-normal">Chance</th>
            <th scope="col" className="pb-2 pl-3 text-right font-normal">Usual</th>
            <th scope="col" className="sr-only">Compared with usual</th>
          </tr>
        </thead>
        <tbody>
          {forecast.big_moves.map((b) => {
            const words = bigMoveWords(b);
            return (
              <tr key={b.horizon} className="border-t border-white/[0.05]">
                <td className="py-2 text-oracle-soft">{bigMoveLabel(b)}</td>
                <td className="py-2 text-right font-mono tabular-nums">{formatChance(b.chance)}</td>
                <td className="py-2 pl-3 text-right font-mono text-xs text-oracle-muted tabular-nums">
                  {formatChance(b.usual)}
                </td>
                <td
                  className={clsx(
                    "py-2 pl-3 text-right text-xs whitespace-nowrap",
                    words === "more likely" ? "text-oracle-amber" : "text-oracle-muted",
                  )}
                >
                  {words}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="mt-3 border-t border-white/[0.07] pt-3 text-xs leading-relaxed text-oracle-muted">
        &quot;Usual&quot; is how often this coin moved that much in its whole history.
        {top && bottom && (
          <>
            {" "}
            In tests, when the chance of a 5% move was among the highest fifth, one came{" "}
            <span className="text-oracle-text">{formatShare(top.happened, 0)}</span> of the time; among the lowest
            fifth, {formatShare(bottom.happened, 0)}.
          </>
        )}
      </p>
    </Card>
  );
}

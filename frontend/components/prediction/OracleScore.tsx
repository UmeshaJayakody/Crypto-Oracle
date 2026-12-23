import { clsx } from "clsx";
import { Card } from "@/components/ui/Card";
import { Explain } from "@/components/ui/Explain";
import type { CoinForecast } from "@/lib/engine-types";
import { formatDay } from "@/lib/formatters";
import { directionWords } from "@/lib/wording";

const MOVE_WORDS: Record<string, string> = {
  calm: "smaller than usual for this coin",
  normal: "normal for this coin",
  rough: "bigger than usual for this coin",
};

/** Tomorrow's call in plain words: which way, how likely each side is, and how often such calls were right. */
export function OracleScore({ forecast }: { forecast: CoinForecast }) {
  const call = forecast.direction;
  const up = call.chance > 0.5;
  const none = call.confidence === "none";
  const pUp = Math.round(call.chance * 100);
  const pDown = 100 - pUp;
  const measured = call.measured;
  const right = measured ? Math.round(measured.accuracy * 100) : null;

  const meaning = none
    ? "Up and down are about equally likely tomorrow, so the app makes no call."
    : call.confidence === "lean"
      ? `Slightly more likely to close ${up ? "higher" : "lower"} tomorrow than ${up ? "lower" : "higher"}.`
      : `More likely to close ${up ? "higher" : "lower"} tomorrow than ${up ? "lower" : "higher"}.`;

  return (
    <Card
      title="Tomorrow"
      aside={
        <span className="inline-flex items-center text-xs text-oracle-muted">
          close of {formatDay(forecast.range[0].date)} (UTC)
          <Explain left>
            Compares tomorrow&apos;s daily close (00:00 UTC) with today&apos;s. Crypto direction is very hard to
            predict, so even the best calls are only a little better than a coin flip.
          </Explain>
        </span>
      }
    >
      <p
        className={clsx(
          "text-xl font-semibold",
          none ? "text-oracle-text" : up ? "text-oracle-up-text" : "text-oracle-down-text",
        )}
      >
        {!none && <span aria-hidden>{up ? "▲ " : "▼ "}</span>}
        {directionWords(call)}
      </p>
      <p className="mt-1 text-sm leading-relaxed text-oracle-soft">{meaning}</p>

      {/* Both sides with their chance. The side the app calls is drawn in full colour. */}
      <div className="mt-4" role="img" aria-label={`Chance of a higher close ${pUp}%, of a lower close ${pDown}%`}>
        <div className="flex justify-between text-xs" aria-hidden>
          <span className={clsx(!none && up ? "text-oracle-up-text" : "text-oracle-muted")}>
            Up <span className="font-mono tabular-nums">{pUp}%</span>
          </span>
          <span className={clsx(!none && !up ? "text-oracle-down-text" : "text-oracle-muted")}>
            <span className="font-mono tabular-nums">{pDown}%</span> Down
          </span>
        </div>
        <div className="relative mt-1.5 flex h-2.5 gap-0.5 overflow-hidden rounded-full" aria-hidden>
          <div
            className={clsx("rounded-l-full", none ? "bg-white/25" : up ? "bg-oracle-up" : "bg-oracle-up/30")}
            style={{ width: `${pUp}%` }}
          />
          <div
            className={clsx("flex-1 rounded-r-full", none ? "bg-white/15" : !up ? "bg-oracle-down" : "bg-oracle-down/30")}
          />
          <div className="absolute -inset-y-0.5 left-1/2 w-px bg-white/60" />
        </div>
        <p className="mt-1 text-center text-[11px] text-oracle-muted" aria-hidden>
          50% line: a coin flip
        </p>
      </div>

      {measured && right !== null && (
        <p className="mt-4 border-t border-white/[0.07] pt-3 text-sm leading-relaxed text-oracle-soft">
          {none ? "Forecasts this unsure" : "Calls like this"} were right{" "}
          <span className="font-semibold text-oracle-text">{right} times in 100</span> in{" "}
          {measured.count.toLocaleString("en-US")} past tests. A coin flip is right 50 times in 100.{" "}
          {none
            ? "That is too close to a coin flip to act on."
            : `A small edge: still wrong about ${100 - right} times in 100.`}
          <span className="mt-1 block text-xs text-oracle-muted">
            Allowing for luck, the true rate is likely between {Math.round(measured.low * 100)} and{" "}
            {Math.round(measured.high * 100)} in 100.
          </span>
        </p>
      )}

      <p className="mt-3 text-xs leading-relaxed text-oracle-muted">
        Typical move tomorrow: about{" "}
        <span className="font-mono text-oracle-soft tabular-nums">±{forecast.volatility.next_day_pct.toFixed(1)}%</span>,{" "}
        {MOVE_WORDS[forecast.volatility.mood] ?? MOVE_WORDS.normal}.
      </p>
    </Card>
  );
}

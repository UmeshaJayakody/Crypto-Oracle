import { clsx } from "clsx";
import { Card } from "@/components/ui/Card";
import type { CoinForecast } from "@/lib/engine-types";
import { formatDay, formatShare } from "@/lib/formatters";
import { directionWords } from "@/lib/wording";

const AROUND = 2 * Math.PI * 42;

/** The chance of a higher close tomorrow. The ring starts at 50% and fills toward up or down. */
export function OracleScore({ forecast }: { forecast: CoinForecast }) {
  const call = forecast.direction;
  const up = call.chance > 0.5;
  const none = call.confidence === "none";
  const color = none ? "var(--color-oracle-muted)" : up ? "var(--color-oracle-up)" : "var(--color-oracle-down)";
  // Ten points away from 50% fills half the ring. Real forecasts almost never go further.
  const arc = Math.min(Math.abs(call.chance - 0.5) / 0.1, 1) * (AROUND / 2);
  const measured = call.measured;

  return (
    <Card title="Next day" aside={<span className="text-xs text-oracle-muted">close of {formatDay(forecast.range[0].date)}</span>}>
      <div className="flex items-center gap-5">
        <div className="relative shrink-0">
          <svg width="112" height="112" viewBox="0 0 100 100" aria-hidden>
            <circle cx="50" cy="50" r="42" fill="none" stroke="rgb(255 255 255 / 0.08)" strokeWidth="7" />
            <circle
              cx="50" cy="50" r="42" fill="none"
              stroke={color} strokeWidth="7"
              strokeDasharray={`${arc} ${AROUND}`}
              transform={up ? "rotate(-90 50 50)" : "translate(100 0) scale(-1 1) rotate(-90 50 50)"}
            />
            <line x1="50" y1="2.5" x2="50" y2="13.5" stroke="rgb(255 255 255 / 0.55)" strokeWidth="1.2" />
          </svg>
          <div className="absolute inset-0 flex flex-col items-center justify-center">
            <span className="text-2xl font-semibold">{formatShare(call.chance, 0)}</span>
            <span className="text-[11px] text-oracle-muted">chance of up</span>
          </div>
        </div>
        <div>
          <p className={clsx("text-lg font-semibold", none ? "text-oracle-text" : up ? "text-oracle-up-text" : "text-oracle-down-text")}>
            {!none && <span aria-hidden>{up ? "▲ " : "▼ "}</span>}
            {directionWords(call)}
          </p>
          <p className="mt-1 text-xs leading-relaxed text-oracle-soft">
            Expected move: about ±{forecast.volatility.next_day_pct.toFixed(1)}%.{" "}
            {{
              calm: "That is calmer than usual.",
              normal: "That is normal for this coin.",
              rough: "That is rougher than usual.",
            }[forecast.volatility.mood]}
          </p>
        </div>
      </div>
      {measured && (
        <p className="mt-4 border-t border-white/[0.07] pt-3 text-xs leading-relaxed text-oracle-muted">
          {none ? "Forecasts this unsure" : "Calls this confident"} were right{" "}
          <span className="text-oracle-text">{formatShare(measured.accuracy)}</span> of the time in{" "}
          {measured.count.toLocaleString("en-US")} past tests (margin {formatShare(measured.low)} to{" "}
          {formatShare(measured.high)}). {none && "That is too close to a coin flip to act on."}
        </p>
      )}
    </Card>
  );
}

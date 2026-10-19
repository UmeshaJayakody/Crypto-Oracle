import { Card } from "@/components/ui/Card";
import type { CoinForecast, TrackRecord } from "@/lib/engine-types";
import { formatDay, formatPct, formatPrice, formatShare } from "@/lib/formatters";
import { dayCount } from "@/lib/wording";

interface Props {
  forecast: CoinForecast;
  currency: string;
  days: number;
  record?: TrackRecord;
}

/** Where the price should be on the last day drawn, and how often such ranges held. */
export function PredictionStats({ forecast, currency, days, record }: Props) {
  const r = forecast.range[days - 1];
  // The nearest tested length at or above the days drawn.
  const tested = record?.backtest?.range.find((x) => x.horizon >= days);
  const rows = [
    { label: "80% range, high", value: r.high80 },
    { label: "50% range, high", value: r.high50 },
    { label: "Middle", value: r.middle, strong: true },
    { label: "50% range, low", value: r.low50 },
    { label: "80% range, low", value: r.low80 },
  ];

  return (
    <Card title={`Price in ${dayCount(days)}`} aside={<span className="text-xs text-oracle-muted">{formatDay(r.date)}</span>}>
      <dl className="space-y-2 text-sm">
        {rows.map(({ label, value, strong }) => (
          <div key={label} className="flex items-baseline gap-2 whitespace-nowrap">
            <dt className={strong ? "text-oracle-text" : "text-oracle-soft"}>{label}</dt>
            <dd className={`ml-auto font-mono tabular-nums ${strong ? "font-semibold" : ""}`}>{formatPrice(value, currency)}</dd>
            <dd className="w-14 text-right font-mono text-xs text-oracle-muted tabular-nums">
              {formatPct((value / forecast.price - 1) * 100, 1)}
            </dd>
          </div>
        ))}
      </dl>
      {tested && (
        <p className="mt-4 border-t border-white/[0.07] pt-3 text-xs leading-relaxed text-oracle-muted">
          In tests the {tested.horizon}-day 80% range held{" "}
          <span className="text-oracle-text">{formatShare(tested.held80)}</span> of the time, and{" "}
          {formatShare(tested.worst_year, 0)} in its worst year.
        </p>
      )}
    </Card>
  );
}

"use client";

import Link from "next/link";
import { useState } from "react";
import { clsx } from "clsx";
import { Card, Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { CoinIcon } from "@/components/ui/CoinIcon";
import { Diverging } from "@/components/ui/Diverging";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import { HORIZONS } from "@/lib/constants";
import type { CoinForecast, ForecastList, MarketList, TrackRecord } from "@/lib/engine-types";
import { formatPct, formatPrice, formatShare } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { dayCount, directionWords, strengthWords } from "@/lib/wording";

/** Today's forecasts for every tested coin, strongest first. */
export function ForecastBoard() {
  const [horizon, setHorizon] = useState<number>(7);
  const { settings } = useSettings();
  const currency = settings?.currency;
  const { data, error } = useApi<ForecastList>(currency ? `/api/forecast?vs_currency=${currency}` : null, 60);
  const { data: market } = useApi<MarketList>(
    currency ? `/api/coins/list?vs_currency=${currency}&per_page=100` : null,
    60,
  );
  const { data: record } = useApi<TrackRecord>("/api/track-record", 3600);

  const strengthOf = (f: CoinForecast) => f.strength.find((s) => s.horizon === horizon)!;
  const rows = [...(data?.coins ?? [])].sort((a, b) => strengthOf(b).chance - strengthOf(a).chance);
  const tested = record?.backtest?.strength.find((s) => s.horizon === horizon);

  return (
    <Card
      title="Today's forecasts"
      aside={
        <Choices
          label="Compare over"
          options={HORIZONS.map((h) => ({ value: h as number, label: `${h}d` }))}
          value={horizon}
          onChange={setHorizon}
        />
      }
    >
      {error && !data && <Notice bad={error.status !== 503}>{error.message}</Notice>}
      {!error && !data && (
        <div className="space-y-2">
          {Array.from({ length: 12 }, (_, i) => <LoadingSkeleton key={i} className="h-10" />)}
        </div>
      )}
      {data && (
        <>
          <div className="-mx-5 overflow-x-auto px-5">
            <table className="w-full min-w-[860px] text-sm">
              <thead>
                <tr className="border-b border-white/[0.08] text-left text-xs text-oracle-muted">
                  <th scope="col" className="py-2 pr-3 font-normal">Coin</th>
                  <th scope="col" className="px-3 py-2 text-right font-normal">Price</th>
                  <th scope="col" className="px-3 py-2 font-normal">Next day</th>
                  <th scope="col" className="px-3 py-2 font-normal">
                    Against the other coins, {dayCount(horizon)}
                  </th>
                  <th scope="col" className="px-3 py-2 font-normal">Expected move next day</th>
                  <th scope="col" className="py-2 pl-3 text-right font-normal">80% range in {dayCount(horizon)}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((f) => (
                  <Row
                    key={f.coin_id}
                    forecast={f}
                    horizon={horizon}
                    currency={data.currency}
                    live={market?.coins.find((c) => c.id === f.coin_id)}
                  />
                ))}
              </tbody>
            </table>
          </div>
          <p className="mt-4 max-w-4xl text-xs leading-relaxed text-oracle-muted">
            The percentage is the chance of doing better than the middle coin of these {data.coins.length}.{" "}
            {tested && (
              <>
                In tests on past data this {horizon}-day forecast was right {formatShare(tested.all.accuracy)} of
                the time, and {formatShare(tested.confident.accuracy)} for its most confident calls. A coin flip is
                right 50% of the time.{" "}
              </>
            )}
            <Link href="/track-record" className="text-oracle-cyan underline-offset-2 hover:underline">
              See the full track record
            </Link>
          </p>
        </>
      )}
    </Card>
  );
}

function Row({ forecast: f, horizon, currency, live }: {
  forecast: CoinForecast;
  horizon: number;
  currency: string;
  live?: { price: number; image: string };
}) {
  const strength = f.strength.find((s) => s.horizon === horizon)!;
  const range = f.range[horizon - 1];
  const change = (price: number) => formatPct((price / f.price - 1) * 100, 1);
  const none = f.direction.confidence === "none";
  const up = f.direction.chance > 0.5;

  return (
    <tr className="relative border-b border-white/[0.05] hover:bg-white/[0.03]">
      <td className="py-2.5 pr-3">
        {/* The link covers the whole row. */}
        <Link href={`/coin?id=${f.coin_id}`} className="flex items-center gap-2.5 after:absolute after:inset-0">
          <CoinIcon src={live?.image} ticker={f.ticker} size={22} />
          <span className="font-medium">{f.name}</span>
          <span className="font-mono text-xs text-oracle-muted">{f.ticker}</span>
        </Link>
      </td>
      <td className="px-3 py-2.5 text-right font-mono text-[13px] tabular-nums">
        {formatPrice(live?.price ?? f.price, currency)}
      </td>
      <td className="px-3 py-2.5 whitespace-nowrap">
        <span className={clsx(none ? "text-oracle-muted" : up ? "text-oracle-up-text" : "text-oracle-down-text")}>
          {!none && <span aria-hidden>{up ? "▲ " : "▼ "}</span>}
          {directionWords(f.direction)}
        </span>
        {!none && (
          <span className="ml-1.5 font-mono text-xs text-oracle-muted">
            {formatShare(up ? f.direction.chance : 1 - f.direction.chance, 0)}
          </span>
        )}
      </td>
      <td className="px-3 py-2.5">
        <span className="flex items-center gap-3">
          <span className="w-12 text-right font-mono text-[13px] tabular-nums">{formatShare(strength.chance)}</span>
          {/* The bar is full at 40% and 60%: forecasts beyond that are very rare. */}
          <Diverging value={(strength.chance - 0.5) / 0.1} faint={strength.confidence === "none"} className="w-24" />
          <span className="text-xs whitespace-nowrap text-oracle-muted">{strengthWords(strength)}</span>
        </span>
      </td>
      <td className="px-3 py-2.5 whitespace-nowrap">
        <span className="font-mono text-[13px] tabular-nums">±{f.volatility.next_day_pct.toFixed(1)}%</span>
        <span className="ml-2 text-xs text-oracle-muted">{f.volatility.mood}</span>
      </td>
      <td className="py-2.5 pl-3 text-right font-mono text-[13px] whitespace-nowrap tabular-nums">
        {change(range.low80)} to {change(range.high80)}
      </td>
    </tr>
  );
}

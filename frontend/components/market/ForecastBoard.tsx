"use client";

import Link from "next/link";
import { useState } from "react";
import { clsx } from "clsx";
import { Card, Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { CoinIcon } from "@/components/ui/CoinIcon";
import { Diverging } from "@/components/ui/Diverging";
import { Explain } from "@/components/ui/Explain";
import { HowToRead } from "@/components/ui/HowToRead";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import { HORIZONS } from "@/lib/constants";
import type { CoinForecast, ForecastList, MarketList, TrackRecord } from "@/lib/engine-types";
import { formatChance, formatPct, formatPrice, formatShare } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { bigMoveWords, dayCount, directionWords, moodWords, strengthWords } from "@/lib/wording";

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
          <HowToRead id="dashboard" title="How to read this table">
            <li>
              <b>Next day:</b> will the price close higher tomorrow? The table says &quot;Up&quot; or &quot;Down&quot;
              only when the model was confident enough to beat a coin flip in tests. Most days most coins get
              &quot;Leaning&quot; or &quot;No clear call&quot;, and even clear calls are right only about 55 times in 100.
            </li>
            <li>
              <b>Against the other coins:</b> the chance that the coin does better than the middle one of these{" "}
              {data.coins.length} over the days you pick above. The table is sorted by it: likely stronger coins at the
              top, likely weaker ones at the bottom. This is the steadiest forecast the app makes.
            </li>
            <li>
              <b>Expected move</b> and <b>big move:</b> how far the price usually moves in a day right now, and the
              chance of a move of more than 5% either way by tomorrow. These say how bumpy it will be, not which way.
            </li>
            <li>
              <b>80% range:</b> where the price should be after the days you picked, 8 times out of 10. It held 80 to
              81% of the time in tests.
            </li>
          </HowToRead>
          <div className="-mx-5 overflow-x-auto px-5">
            <table className="w-full min-w-[980px] text-sm">
              <thead>
                <tr className="border-b border-white/[0.08] text-left text-xs text-oracle-muted">
                  <th scope="col" className="py-2 pr-3 font-normal">Coin</th>
                  <th scope="col" className="px-3 py-2 text-right font-normal">Price</th>
                  <th scope="col" className="px-3 py-2 font-normal">
                    Next day
                    <Explain>Will tomorrow&apos;s close be higher? The number is the chance of the side named.</Explain>
                  </th>
                  <th scope="col" className="px-3 py-2 font-normal">
                    Against the other coins, {dayCount(horizon)}
                    <Explain>
                      The chance of doing better than the middle coin of these {data.coins.length}. Above 50% means
                      likely stronger than most.
                    </Explain>
                  </th>
                  <th scope="col" className="px-3 py-2 font-normal">
                    Expected move
                    <Explain>How far the price typically moves in one day right now, up or down.</Explain>
                  </th>
                  <th scope="col" className="px-3 py-2 font-normal">
                    Big move tomorrow
                    <Explain>The chance of a move of more than 5% either way by tomorrow&apos;s close, and how often this coin usually makes one.</Explain>
                  </th>
                  <th scope="col" className="py-2 pl-3 text-right font-normal">
                    80% range in {dayCount(horizon)}
                    <Explain left>8 times out of 10 the price should end between these two changes from today&apos;s close.</Explain>
                  </th>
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
  const big = f.big_moves.find((b) => b.horizon === 1);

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
        <span className="ml-2 text-xs text-oracle-muted">{moodWords(f.volatility.mood)}</span>
      </td>
      <td className="px-3 py-2.5 whitespace-nowrap">
        {big && (
          <>
            <span className="font-mono text-[13px] tabular-nums">{formatChance(big.chance)}</span>
            <span
              className={clsx(
                "ml-2 text-xs",
                bigMoveWords(big) === "more likely" ? "text-oracle-amber" : "text-oracle-muted",
              )}
            >
              usual {formatChance(big.usual)}
            </span>
          </>
        )}
      </td>
      <td className="py-2.5 pl-3 text-right font-mono text-[13px] whitespace-nowrap tabular-nums">
        {change(range.low80)} to {change(range.high80)}
      </td>
    </tr>
  );
}

"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  CandlestickSeries,
  ColorType,
  CrosshairMode,
  LineSeries,
  PriceScaleMode,
  createChart,
  type IChartApi,
  type ISeriesApi,
  type Time,
} from "lightweight-charts";
import { BandSeries, PastRangeSeries, type BandPoint, type PastPoint } from "./forecast-series";
import { CHART_COLORS as C } from "@/lib/constants";
import type { CoinForecast, History, PastForecast } from "@/lib/engine-types";
import { formatAxis, formatDay, formatPct, formatPrice } from "@/lib/formatters";

interface Props {
  history: History;
  forecast?: CoinForecast;
  /** Future days to draw. */
  days: number;
  examples: boolean;
  past?: PastForecast[];
  log: boolean;
}

interface Parts {
  chart: IChartApi;
  candles: ISeriesApi<"Candlestick">;
  wide: ISeriesApi<"Custom">;
  narrow: ISeriesApi<"Custom">;
  past: ISeriesApi<"Custom">;
  middle: ISeriesApi<"Line">;
  examples: ISeriesApi<"Line">[];
}

/** Chart times come back as "2026-12-15" or as separate numbers. */
function dayOf(time: Time): string {
  if (typeof time === "string") return time;
  if (typeof time === "number") return new Date(time * 1000).toISOString().slice(0, 10);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${time.year}-${two(time.month)}-${two(time.day)}`;
}

export function CandlestickChart({ history, forecast, days, examples, past, log }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const parts = useRef<Parts | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const currency = history.currency;

  // Build the chart once.
  useEffect(() => {
    const chart = createChart(box.current!, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: "transparent" },
        textColor: C.text,
        fontFamily: getComputedStyle(document.body).fontFamily,
      },
      grid: { vertLines: { visible: false }, horzLines: { color: C.grid } },
      crosshair: { mode: CrosshairMode.Magnet },
      rightPriceScale: { borderColor: C.border, scaleMargins: { top: 0.12, bottom: 0.06 } },
      timeScale: { borderColor: C.border, rightOffset: 1 },
    });
    // Drawn from back to front.
    const quiet = { priceLineVisible: false, lastValueVisible: false } as const;
    const wide = chart.addCustomSeries(new BandSeries(), {
      ...quiet, fill: "rgba(91,141,239,0.16)", faintFill: "rgba(91,141,239,0.09)",
    });
    const narrow = chart.addCustomSeries(new BandSeries(), {
      ...quiet, fill: "rgba(91,141,239,0.26)", faintFill: "rgba(91,141,239,0.14)",
    });
    const pastSeries = chart.addCustomSeries(new PastRangeSeries(), {
      ...quiet, heldColor: "rgba(91,141,239,0.75)", missedColor: C.missed,
    });
    const line = (color: string, lineWidth: 1 | 2) =>
      chart.addSeries(LineSeries, { ...quiet, color, lineWidth, crosshairMarkerVisible: false });
    const exampleLines = [line(C.example, 1), line(C.example, 1), line(C.example, 1)];
    const candles = chart.addSeries(CandlestickSeries, {
      // Up days are hollow and down days are filled, so colour is not the only difference.
      upColor: "#0a0a14",
      downColor: C.down,
      borderUpColor: C.up,
      borderDownColor: C.down,
      wickUpColor: C.up,
      wickDownColor: C.down,
      priceLineVisible: false,
    });
    const middle = line(C.forecast, 2);
    chart.subscribeCrosshairMove((e) => setHover(e.time === undefined ? null : dayOf(e.time)));
    parts.current = { chart, candles, wide, narrow, past: pastSeries, middle, examples: exampleLines };
    return () => {
      parts.current = null;
      chart.remove();
    };
  }, []);

  useEffect(() => {
    const p = parts.current;
    if (!p) return;
    const last = history.candles.at(-1)?.close ?? 1;
    const priceFormat = {
      type: "custom",
      minMove: 10 ** (Math.floor(Math.log10(last)) - 4),
      formatter: (v: number) => formatPrice(v, currency),
      tickmarksFormatter: (ticks: number[]) => formatAxis(ticks, currency),
    } as const;
    for (const series of [p.candles, p.wide, p.narrow, p.past, p.middle, ...p.examples]) {
      series.applyOptions({ priceFormat });
    }
    p.candles.setData(history.candles.map((c) => ({ time: c.time, open: c.open, high: c.high, low: c.low, close: c.close })));
    p.chart.timeScale().fitContent();
  }, [history, currency]);

  useEffect(() => {
    const p = parts.current;
    if (!p) return;
    const shown = forecast?.range.slice(0, days) ?? [];
    // The cone starts at the last closing price, where there is nothing left to guess.
    const start = forecast && { time: forecast.as_of, low: forecast.price, high: forecast.price, faint: false };
    const band = (low: "low80" | "low50", high: "high80" | "high50"): BandPoint[] =>
      start ? [start, ...shown.map((r) => ({ time: r.date, low: r[low], high: r[high], faint: !r.reliable }))] : [];
    p.wide.setData(band("low80", "high80"));
    p.narrow.setData(band("low50", "high50"));
    p.middle.setData(
      forecast ? [{ time: forecast.as_of, value: forecast.price }, ...shown.map((r) => ({ time: r.date, value: r.middle }))] : [],
    );
    p.examples.forEach((series, i) => {
      const path = examples ? forecast?.examples[i] : undefined;
      series.setData(
        forecast && path
          ? [{ time: forecast.as_of, value: forecast.price }, ...shown.map((r, d) => ({ time: r.date, value: path[d] }))]
          : [],
      );
    });
    p.chart.timeScale().fitContent();
  }, [forecast, days, examples]);

  useEffect(() => {
    const points: PastPoint[] = (past ?? [])
      .map((f) => ({ time: f.target, low: f.low80, high: f.high80, held: f.held }))
      .sort((a, b) => (a.time < b.time ? -1 : 1));
    parts.current?.past.setData(points);
  }, [past]);

  useEffect(() => {
    parts.current?.chart
      .priceScale("right")
      .applyOptions({ mode: log ? PriceScaleMode.Logarithmic : PriceScaleMode.Normal });
  }, [log]);

  const readout = useMemo(() => {
    const money = (v: number) => formatPrice(v, currency);
    const at = hover ?? history.candles.at(-1)?.time;
    const i = history.candles.findIndex((c) => c.time === at);
    const candle = history.candles[i];
    const ahead = hover ? forecast?.range.slice(0, days).find((r) => r.date === hover) : undefined;
    return {
      day: at,
      candle: candle && {
        text: `open ${money(candle.open)}, high ${money(candle.high)}, low ${money(candle.low)}, close ${money(candle.close)}`,
        change: i > 0 ? (candle.close / history.candles[i - 1].close - 1) * 100 : null,
        live: history.live && i === history.candles.length - 1,
      },
      ahead: ahead && {
        day: ahead.day,
        wide: `${money(ahead.low80)} to ${money(ahead.high80)}`,
        narrow: `${money(ahead.low50)} to ${money(ahead.high50)}`,
        middle: money(ahead.middle),
      },
    };
  }, [hover, history, forecast, days, currency]);

  return (
    <div className="relative">
      <div className="min-h-11 px-1 pb-1 font-mono text-xs leading-relaxed text-oracle-soft tabular-nums">
        {readout.day && (
          <span className="mr-3 text-oracle-text">
            {formatDay(readout.day)}
            {readout.ahead && ` (day ${readout.ahead.day} of the forecast)`}
            {!readout.ahead && readout.candle?.live && " (today, still moving)"}
          </span>
        )}
        {readout.candle && (
          <span className="mr-3">
            {readout.candle.text}
            {readout.candle.change !== null && `, ${formatPct(readout.candle.change)}`}
          </span>
        )}
        {readout.ahead && (
          <span>
            middle {readout.ahead.middle}, 50% range {readout.ahead.narrow}, 80% range {readout.ahead.wide}
          </span>
        )}
      </div>
      <div
        ref={box}
        role="img"
        aria-label="Daily price chart with the forecast range. The same forecast is in the day by day table below."
        className="h-[420px] w-full"
      />
    </div>
  );
}

/** Names every mark on the chart. */
export function ChartLegend({ examples, past, hasForecast }: { examples: boolean; past: boolean; hasForecast: boolean }) {
  return (
    <ul className="flex flex-wrap gap-x-5 gap-y-1.5 text-xs text-oracle-soft">
      <li className="flex items-center gap-1.5">
        <span className="h-3 w-1.5 border border-oracle-up" /> Up day
      </li>
      <li className="flex items-center gap-1.5">
        <span className="h-3 w-1.5 bg-oracle-down" /> Down day
      </li>
      {hasForecast && (
        <>
          <li className="flex items-center gap-1.5">
            <span className="h-0.5 w-4 bg-oracle-forecast" /> Middle of the forecast
          </li>
          <li className="flex items-center gap-1.5">
            <span className="h-3 w-4 bg-oracle-forecast/45" /> 50% range
          </li>
          <li className="flex items-center gap-1.5">
            <span className="h-3 w-4 bg-oracle-forecast/20" /> 80% range, lighter after day 14 (less certain)
          </li>
        </>
      )}
      {hasForecast && examples && (
        <li className="flex items-center gap-1.5">
          <span className="h-px w-4 bg-[rgb(180_188_205)]" /> Example paths: 3 of 1,000 simulated
        </li>
      )}
      {past && (
        <li className="flex items-center gap-1.5">
          <span className="h-3 border-l-2 border-oracle-forecast" /> Earlier forecast held
          <span className="ml-2 h-3 border-l-2 border-dashed border-oracle-amber" /> missed
        </li>
      )}
    </ul>
  );
}

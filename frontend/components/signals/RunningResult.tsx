"use client";

import { useState } from "react";
import type { TradeRow } from "@/lib/engine-types";
import { formatDay, formatPct } from "@/lib/formatters";

/**
 * The account's running result over the closed trades of a period, for someone risking `risk`
 * percent per trade. One line, a zero line, and the value under the pointer.
 */
export function RunningResult({ rows, risk }: { rows: TradeRow[]; risk: number }) {
  const [hover, setHover] = useState<number | null>(null);
  const closed = rows.filter((r) => r.result).sort((a, b) => (a.result!.closed < b.result!.closed ? -1 : 1));
  if (closed.length < 2) return null;
  const points = [0];
  for (const r of closed) points.push(points.at(-1)! + r.result!.r * risk);
  const W = 640;
  const H = 160;
  const pad = { l: 8, r: 64, t: 12, b: 12 };
  const lo = Math.min(0, ...points);
  const hi = Math.max(0, ...points);
  const span = hi - lo || 1;
  const x = (i: number) => pad.l + (i / (points.length - 1)) * (W - pad.l - pad.r);
  const y = (v: number) => pad.t + (1 - (v - lo) / span) * (H - pad.t - pad.b);
  const path = points.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const last = points.at(-1)!;
  const shown = hover ?? points.length - 1;
  const trade = shown > 0 ? closed[shown - 1] : null;

  return (
    <figure>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="h-40 w-full"
        role="img"
        aria-label={`Running result: ${formatPct(last, 1)} after ${closed.length} trades`}
        onMouseLeave={() => setHover(null)}
        onMouseMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          const at = ((e.clientX - box.left) / box.width) * W;
          const i = Math.round(((at - pad.l) / (W - pad.l - pad.r)) * (points.length - 1));
          setHover(Math.min(points.length - 1, Math.max(0, i)));
        }}
      >
        <line x1={pad.l} x2={W - pad.r} y1={y(0)} y2={y(0)} stroke="rgb(255 255 255 / 0.18)" strokeDasharray="3 4" />
        <path d={path} fill="none" stroke="rgb(34 211 238)" strokeWidth={2} strokeLinejoin="round" />
        {hover !== null && (
          <line x1={x(hover)} x2={x(hover)} y1={pad.t} y2={H - pad.b} stroke="rgb(255 255 255 / 0.25)" />
        )}
        <circle cx={x(shown)} cy={y(points[shown])} r={4} fill="rgb(34 211 238)" stroke="#0b0f17" strokeWidth={2} />
        <text x={W - pad.r + 8} y={y(last) + 4} className="text-[12px]" fill="rgb(255 255 255 / 0.85)">
          {formatPct(last, 1)}
        </text>
        <text x={W - pad.r + 8} y={y(0) + 4} className="text-[11px]" fill="rgb(255 255 255 / 0.45)">
          0%
        </text>
      </svg>
      <figcaption className="mt-1 text-xs text-oracle-muted">
        {trade && trade.result
          ? `After trade ${shown} of ${closed.length} (${trade.ticker}, closed ${formatDay(trade.result.closed, false)}): ${formatPct(points[shown], 1)}`
          : `Start: 0%. Point at the line to see each trade.`}
      </figcaption>
    </figure>
  );
}

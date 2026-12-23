"use client";

import { useState } from "react";
import type { Bucket } from "@/lib/engine-types";
import { formatShare } from "@/lib/formatters";

const SIZE = 300;
const PAD = { left: 44, right: 12, top: 12, bottom: 40 };

/** "When it said 54%, how often did it happen?" Dots on the dashed line are perfectly honest. */
export function Calibration({ buckets, group = "a tenth" }: { buckets: Bucket[]; group?: string }) {
  const [active, setActive] = useState<number | null>(null);
  const values = buckets.flatMap((b) => [b.said, b.happened]);
  const from = Math.floor(Math.min(...values) * 50 - 0.2) / 50;
  const to = Math.ceil(Math.max(...values) * 50 + 0.2) / 50;
  const x = (v: number) => PAD.left + ((v - from) / (to - from)) * (SIZE - PAD.left - PAD.right);
  const y = (v: number) => SIZE - PAD.bottom - ((v - from) / (to - from)) * (SIZE - PAD.top - PAD.bottom);
  const steps = Math.round((to - from) / 0.02);
  const every = Math.ceil(steps / 6);
  const ticks = Array.from({ length: Math.floor(steps / every) + 1 }, (_, i) => from + i * every * 0.02);
  const shown = active === null ? null : buckets[active];

  return (
    <figure>
      <svg viewBox={`0 0 ${SIZE} ${SIZE}`} className="w-full max-w-[380px]" role="img"
        aria-label="Chance given by the model compared with how often it happened. The table below has the same numbers.">
        {ticks.map((t) => (
          <g key={t}>
            <line x1={PAD.left} x2={SIZE - PAD.right} y1={y(t)} y2={y(t)} stroke="rgb(255 255 255 / 0.06)" />
            <text x={PAD.left - 6} y={y(t) + 3.5} textAnchor="end" className="fill-oracle-muted text-[10px]">{Math.round(t * 100)}%</text>
            <text x={x(t)} y={SIZE - PAD.bottom + 15} textAnchor="middle" className="fill-oracle-muted text-[10px]">{Math.round(t * 100)}%</text>
          </g>
        ))}
        <line x1={x(from)} y1={y(from)} x2={x(to)} y2={y(to)} stroke="var(--color-oracle-soft)" strokeOpacity="0.6" strokeWidth="1.5" strokeDasharray="6 4" />
        {buckets.map((b, i) => (
          <g key={b.said} onPointerEnter={() => setActive(i)} onPointerLeave={() => setActive(null)}>
            <circle cx={x(b.said)} cy={y(b.happened)} r="13" fill="transparent" />
            <circle
              cx={x(b.said)} cy={y(b.happened)} r={active === i ? 6 : 4.5}
              fill="var(--color-oracle-forecast)" stroke="var(--color-oracle-surface)" strokeWidth="2"
            />
          </g>
        ))}
        <text x={(PAD.left + SIZE - PAD.right) / 2} y={SIZE - 6} textAnchor="middle" className="fill-oracle-soft text-[11px]">The model said</text>
        <text transform={`translate(11 ${(PAD.top + SIZE - PAD.bottom) / 2}) rotate(-90)`} textAnchor="middle" className="fill-oracle-soft text-[11px]">It happened</text>
      </svg>
      <figcaption className="mt-1 min-h-5 text-xs text-oracle-soft">
        {shown
          ? `Said ${formatShare(shown.said)}, happened ${formatShare(shown.happened)} (${shown.count.toLocaleString("en-US")} forecasts)`
          : `Each dot is ${group} of all test forecasts, sorted by their chance. On the dashed line, the chance was exactly right.`}
      </figcaption>
      <details className="mt-2 text-xs text-oracle-soft">
        <summary className="text-oracle-muted">Show as a table</summary>
        <table className="mt-2 font-mono tabular-nums">
          <thead className="text-oracle-muted">
            <tr>
              <th scope="col" className="pr-6 text-left font-normal">Said</th>
              <th scope="col" className="pr-6 text-right font-normal">Happened</th>
              <th scope="col" className="text-right font-normal">Forecasts</th>
            </tr>
          </thead>
          <tbody>
            {buckets.map((b) => (
              <tr key={b.said}>
                <td className="pr-6">{formatShare(b.said)}</td>
                <td className="pr-6 text-right">{formatShare(b.happened)}</td>
                <td className="text-right">{b.count.toLocaleString("en-US")}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}

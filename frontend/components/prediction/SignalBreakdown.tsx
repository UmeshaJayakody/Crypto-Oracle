"use client";

import { useState } from "react";
import { Card } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { Diverging } from "@/components/ui/Diverging";
import type { CoinForecast } from "@/lib/engine-types";

type View = "direction" | "strength";

/** Which inputs push the forecast, and how far. */
export function SignalBreakdown({ forecast }: { forecast: CoinForecast }) {
  const [view, setView] = useState<View>("direction");
  const drivers = view === "direction" ? forecast.drivers : forecast.strength_drivers;
  const widest = Math.max(1, ...drivers.map((d) => Math.abs(d.points)));
  const sign = (v: number) => `${v < 0 ? "−" : "+"}${Math.abs(v).toFixed(1)}`;

  return (
    <Card title="What moves the forecast">
      <Choices<View>
        quiet
        label="Forecast to explain"
        options={[
          { value: "direction", label: "Next day up" },
          { value: "strength", label: "Stronger over 7 days" },
        ]}
        value={view}
        onChange={setView}
      />
      <ul className="mt-4 space-y-3">
        {drivers.map((d) => (
          <li key={d.name}>
            <div className="mb-1 flex justify-between gap-3 text-xs">
              <span className="text-oracle-soft">{d.name}</span>
              <span className="font-mono tabular-nums">{sign(d.points)}</span>
            </div>
            <Diverging value={d.points / widest} />
          </li>
        ))}
      </ul>
      <p className="mt-4 border-t border-white/[0.07] pt-3 text-xs leading-relaxed text-oracle-muted">
        Percentage points added to or taken from the chance.
      </p>
    </Card>
  );
}

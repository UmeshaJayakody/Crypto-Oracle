"use client";

import { Choices } from "@/components/ui/Choices";
import { FORECAST_RANGES, HISTORY_RANGES } from "@/lib/constants";

export interface ChartChoices {
  /** Past days on the chart. */
  history: number;
  /** Future days on the chart. */
  days: number;
  examples: boolean;
  past: boolean;
  log: boolean;
}

interface Props {
  value: ChartChoices;
  onChange: (value: ChartChoices) => void;
  hasForecast: boolean;
  /** Forecasts are saved every day only for the tested coins. */
  hasPast: boolean;
}

/** One row of controls above the chart. */
export function PredictionPanel({ value, onChange, hasForecast, hasPast }: Props) {
  const set = (changes: Partial<ChartChoices>) => onChange({ ...value, ...changes });
  // A custom number from Settings gets its own button.
  const forecastDays = [...new Set<number>([...FORECAST_RANGES, value.days])].sort((a, b) => a - b);

  return (
    <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
      <Choices
        label="Past"
        options={HISTORY_RANGES.map((r) => ({ value: r.days as number, label: r.label }))}
        value={value.history}
        onChange={(history) => set({ history })}
      />
      {hasForecast && (
        <Choices
          label="Forecast"
          options={forecastDays.map((d) => ({ value: d, label: `${d}d` }))}
          value={value.days}
          onChange={(days) => set({ days })}
        />
      )}
      <div className="flex flex-wrap gap-1.5">
        {hasForecast && (
          <button type="button" className="chip" aria-pressed={value.examples} onClick={() => set({ examples: !value.examples })}>
            Example paths
          </button>
        )}
        {hasPast && (
          <button type="button" className="chip" aria-pressed={value.past} onClick={() => set({ past: !value.past })}>
            Earlier forecasts
          </button>
        )}
        <button type="button" className="chip" aria-pressed={value.log} onClick={() => set({ log: !value.log })}>
          Log scale
        </button>
      </div>
    </div>
  );
}

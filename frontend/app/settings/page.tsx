"use client";

import { useState } from "react";
import { Card, Notice } from "@/components/ui/Card";
import { CURRENCIES, FORECAST_RANGES, HISTORY_RANGES, TIMEZONES } from "@/lib/constants";
import type { Settings, SystemStatus } from "@/lib/engine-types";
import { formatDay, formatTime } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";

export default function SettingsPage() {
  const { settings, error, save } = useSettings();
  const [note, setNote] = useState<{ text: string; bad: boolean } | null>(null);

  if (!settings) return <div className="p-6">{error && <Notice bad>{error.message}</Notice>}</div>;

  const change = async (changes: Partial<Settings>) => {
    try {
      await save(changes);
      setNote({ text: "Saved.", bad: false });
    } catch (e) {
      setNote({ text: (e as Error).message, bad: true });
    }
  };

  return (
    <div className="mx-auto max-w-3xl space-y-4 p-4 sm:p-6">
      <div className="flex items-baseline gap-4">
        <h1 className="font-display text-2xl">Settings</h1>
        <span role="status" className={note?.bad ? "text-sm text-oracle-down-text" : "text-sm text-oracle-up-text"}>
          {note?.text}
        </span>
      </div>

      <Card title="Region">
        <div className="grid gap-4 sm:grid-cols-3">
          <Pick
            label="Currency" value={settings.currency} onChange={(currency) => change({ currency })}
            options={CURRENCIES.map((c) => [c.code, `${c.name} (${c.code.toUpperCase()})`])}
          />
          <Pick
            label="Time zone" value={settings.timezone} onChange={(timezone) => change({ timezone })}
            options={TIMEZONES.map((t) => [t.tz, t.label])}
          />
          <Pick
            label="Clock" value={settings.time_format} onChange={(time_format) => change({ time_format })}
            options={[["24h", "24 hours"], ["12h", "12 hours (am/pm)"]]}
          />
        </div>
        <p className="mt-3 text-xs text-oracle-muted">
          Prices are downloaded in US dollars and converted at today&apos;s rate, also for past days.
        </p>
      </Card>

      <Card title="What a coin page shows first">
        <div className="grid gap-4 sm:grid-cols-3">
          <Pick
            label="Past days" value={String(settings.history_days)}
            onChange={(v) => change({ history_days: Number(v) })}
            options={HISTORY_RANGES.map((r) => [String(r.days), r.label === "All" ? "All" : `${r.label} (${r.days} days)`])}
          />
          <Pick
            label="Forecast days" value={String(settings.forecast_days)}
            onChange={(v) => change({ forecast_days: Number(v) })}
            options={FORECAST_RANGES.map((d) => [String(d), `${d} days`])}
          />
          <Pick
            label="News from the last" value={String(settings.news_hours)}
            onChange={(v) => change({ news_hours: Number(v) })}
            options={[["12", "12 hours"], ["24", "24 hours"], ["48", "2 days"], ["72", "3 days"], ["168", "7 days"]]}
          />
        </div>
        <div className="mt-4 space-y-2">
          <Tick label="Draw three example paths" checked={settings.show_examples} onChange={(show_examples) => change({ show_examples })} />
          <Tick label="Draw earlier forecasts" checked={settings.show_past} onChange={(show_past) => change({ show_past })} />
        </div>
      </Card>

      <Card title="Claude Code">
        <p className="text-sm leading-relaxed text-oracle-soft">
          Open this project in Claude Code and allow the <Code>oracle</Code> connector once. Then:
        </p>
        <ul className="mt-3 space-y-2 text-sm text-oracle-soft">
          <li><Code>/oracle-brief BTC</Code> explains today&apos;s forecast for a coin in plain words.</li>
          <li><Code>/score-news</Code> reads new headlines and saves a score for each one.</li>
          <li><Code>/loop 1h /score-news</Code> repeats that every hour while Claude Code stays open.</li>
        </ul>
        <p className="mt-3 text-xs text-oracle-muted">This uses your own Claude plan. The app has no API key and never pays for a call.</p>
      </Card>

      <Status settings={settings} />
    </div>
  );
}

function Status({ settings }: { settings: Settings }) {
  const { data, error } = useApi<SystemStatus>("/api/settings/system", 15);
  const when = (iso: string | null) => (iso ? formatTime(iso, settings.timezone, settings.time_format) : "not yet");
  if (error && !data) return <Notice bad>{error.message}</Notice>;
  if (!data) return null;

  return (
    <Card title="System" aside={<span className="text-xs text-oracle-muted">Model {data.model}, database {data.database_mb.toFixed(0)} MB</span>}>
      {data.stage === "problem" && <div className="mb-4"><Notice bad>{data.message}</Notice></div>}
      <dl className="mb-4 grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
        <Line label="Engine" value={data.message} />
        <Line label="Last closed day used" value={data.as_of ? formatDay(data.as_of) : "not yet"} />
        <Line label="Forecasts made" value={when(data.forecasts_made_at)} />
        <Line label="Accuracy last measured" value={when(data.backtest_made_at)} />
        <Line label="Headlines saved" value={data.news.headlines.toLocaleString("en-US")} />
        <Line label="Scored by Claude" value={`${data.news.scored.toLocaleString("en-US")} (last: ${when(data.news.last_scored)})`} />
      </dl>
      <table className="w-full border-t border-white/[0.07] text-sm">
        <thead className="text-left text-xs text-oracle-muted">
          <tr>
            <th scope="col" className="py-2 font-normal">Source</th>
            <th scope="col" className="px-3 py-2 font-normal">State</th>
            <th scope="col" className="py-2 text-right font-normal">Checked</th>
          </tr>
        </thead>
        <tbody>
          {data.sources.map((s) => (
            <tr key={s.name} className="border-t border-white/[0.05]">
              <td className="py-1.5 whitespace-nowrap">{s.name}</td>
              <td className={`px-3 py-1.5 break-words ${s.ok ? "text-oracle-soft" : "text-oracle-down-text"}`}>
                {s.ok ? s.detail : `Problem: ${s.detail}`}
              </td>
              <td className="py-1.5 text-right text-xs whitespace-nowrap text-oracle-muted">{when(s.checked_at)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  );
}

function Pick({ label, value, options, onChange }: {
  label: string;
  value: string;
  options: readonly (readonly [string, string])[];
  onChange: (value: string) => void;
}) {
  const known = options.some(([v]) => v === value);
  return (
    <label className="block text-xs text-oracle-muted">
      <span className="mb-1.5 block">{label}</span>
      <select className="w-full text-oracle-text" value={value} onChange={(e) => onChange(e.target.value)}>
        {!known && <option value={value}>{value}</option>}
        {options.map(([v, text]) => <option key={v} value={v}>{text}</option>)}
      </select>
    </label>
  );
}

function Tick({ label, checked, onChange }: { label: string; checked: boolean; onChange: (value: boolean) => void }) {
  return (
    <label className="flex w-fit cursor-pointer items-center gap-2.5 text-sm text-oracle-soft">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      {label}
    </label>
  );
}

function Line({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-3">
      <dt className="text-oracle-muted">{label}</dt>
      <dd className="text-right text-oracle-soft">{value}</dd>
    </div>
  );
}

function Code({ children }: { children: React.ReactNode }) {
  return <code className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[13px] text-oracle-cyan">{children}</code>;
}

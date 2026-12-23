"use client";

import { useEffect, useState } from "react";
import { CoinSearch } from "@/components/ui/CoinSearch";
import type { SystemStatus } from "@/lib/engine-types";
import { formatDay } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";

export function StatusBar() {
  const { data: status, error } = useApi<SystemStatus>("/api/settings/system", 30);

  return (
    <header className="no-print relative z-20 flex shrink-0 items-center gap-4 border-b border-white/[0.07] bg-white/[0.015] px-4 py-2.5 sm:px-6">
      <div className="w-full max-w-72">
        <CoinSearch />
      </div>
      <p className="ml-auto hidden truncate text-xs text-oracle-muted sm:block" aria-live="polite">
        {error && <span className="text-oracle-down-text">{error.message}</span>}
        {!error && status?.stage === "working" && `${status.message}…`}
        {!error && status?.stage === "problem" && (
          <span className="text-oracle-down-text">Update failed: {status.message}</span>
        )}
        {!error && status?.stage === "ready" && status.as_of && (
          <>Forecasts use prices up to the close of {formatDay(status.as_of)} (UTC)</>
        )}
      </p>
      <Clock />
    </header>
  );
}

function Clock() {
  const { settings } = useSettings();
  const [now, setNow] = useState<Date | null>(null);

  useEffect(() => {
    const tick = () => setNow(new Date());
    tick();
    const timer = setInterval(tick, 10_000);
    return () => clearInterval(timer);
  }, []);

  if (!now || !settings) return null;
  return (
    <time className="font-mono text-xs whitespace-nowrap text-oracle-soft tabular-nums" dateTime={now.toISOString()}>
      {now.toLocaleTimeString("en-GB", {
        timeZone: settings.timezone,
        hour: "2-digit",
        minute: "2-digit",
        hour12: settings.time_format === "12h",
      })}
    </time>
  );
}

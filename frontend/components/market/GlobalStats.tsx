"use client";

import { clsx } from "clsx";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { FearGreed, GlobalStats as Stats } from "@/lib/engine-types";
import { formatCompact, formatPct } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";

export function GlobalStats() {
  const { settings } = useSettings();
  const { data: g } = useApi<Stats>(settings ? `/api/coins/global?vs_currency=${settings.currency}` : null, 180);
  const { data: fg } = useApi<FearGreed>("/api/sentiment/fear-greed/current", 600);

  return (
    <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
      <Tile label="Total market cap" value={g && formatCompact(g.market_cap, g.currency)}>
        {g && (
          <span className={g.change_24h >= 0 ? "text-oracle-up-text" : "text-oracle-down-text"}>
            {formatPct(g.change_24h)} in 24h
          </span>
        )}
      </Tile>
      <Tile label="24h volume" value={g && formatCompact(g.volume, g.currency)} />
      <Tile label="Bitcoin's share" value={g && `${g.btc_share.toFixed(1)}%`}>of the total market cap</Tile>
      <Tile label="Ethereum's share" value={g && `${g.eth_share.toFixed(1)}%`}>of the total market cap</Tile>
      <Tile label="Fear & Greed" value={fg && String(fg.value)} className="col-span-2 md:col-span-1">
        {fg && `${fg.label} (0 to 100)`}
      </Tile>
    </div>
  );
}

function Tile({ label, value, children, className }: {
  label: string;
  value: string | undefined;
  children?: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={clsx("glass-static px-4 py-3.5", className)}>
      <div className="text-xs text-oracle-muted">{label}</div>
      {value ? (
        <div className="mt-1 text-xl font-semibold">{value}</div>
      ) : (
        <LoadingSkeleton className="mt-1 h-7 w-24" />
      )}
      <div className="mt-0.5 min-h-4.5 text-xs text-oracle-muted">{value && children}</div>
    </div>
  );
}

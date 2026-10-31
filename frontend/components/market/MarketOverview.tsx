"use client";

import { useState } from "react";
import { CoinRow } from "./CoinRow";
import { Card, Notice } from "@/components/ui/Card";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { MarketCoin, MarketList } from "@/lib/engine-types";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";

type Key = "rank" | "price" | "change_1h" | "change_24h" | "change_7d" | "market_cap" | "volume";

const COLUMNS: { key: Key; label: string }[] = [
  { key: "price",      label: "Price" },
  { key: "change_1h",  label: "1h" },
  { key: "change_24h", label: "24h" },
  { key: "change_7d",  label: "7d" },
  { key: "market_cap", label: "Market cap" },
  { key: "volume",     label: "24h volume" },
];

export function MarketOverview() {
  const [sort, setSort] = useState<{ key: Key; up: boolean }>({ key: "rank", up: true });
  const [all, setAll] = useState(false);
  const { settings } = useSettings();
  const { data, error } = useApi<MarketList>(
    settings ? `/api/coins/list?vs_currency=${settings.currency}&per_page=100` : null,
    60,
  );

  const value = (c: MarketCoin) => c[sort.key] ?? (sort.up ? Infinity : -Infinity);
  const sorted = [...(data?.coins ?? [])].sort((a, b) => (value(a) - value(b)) * (sort.up ? 1 : -1));
  const shown = all ? sorted : sorted.slice(0, 25);

  const header = (key: Key, label: string, left = false) => (
    <th
      key={key}
      scope="col"
      aria-sort={sort.key === key ? (sort.up ? "ascending" : "descending") : undefined}
      className={left ? "py-2 pr-2 text-left font-normal" : "px-3 py-2 text-right font-normal"}
    >
      <button
        type="button"
        className="hover:text-oracle-text"
        // Rank starts at the top; everything else starts with the biggest.
        onClick={() => setSort((s) => ({ key, up: s.key === key ? !s.up : key === "rank" }))}
      >
        {label}
        {sort.key === key && <span aria-hidden>{sort.up ? " ▲" : " ▼"}</span>}
      </button>
    </th>
  );

  return (
    <Card title="Market" aside={<span className="text-xs text-oracle-muted">Top 100 from CoinGecko, updated every minute</span>}>
      {error && !data && <Notice bad>{error.message}</Notice>}
      {!error && !data && (
        <div className="space-y-2">
          {Array.from({ length: 10 }, (_, i) => <LoadingSkeleton key={i} className="h-10" />)}
        </div>
      )}
      {data && (
        <>
          <div className="-mx-5 overflow-x-auto px-5">
            <table className="w-full min-w-[820px] text-sm">
              <thead>
                <tr className="border-b border-white/[0.08] text-xs text-oracle-muted">
                  {header("rank", "#", true)}
                  <th scope="col" className="px-3 py-2 text-left font-normal">Coin</th>
                  {COLUMNS.map((c) => header(c.key, c.label))}
                  <th scope="col" className="py-2 pl-5 text-left font-normal">Last 7 days</th>
                </tr>
              </thead>
              <tbody>
                {shown.map((coin) => <CoinRow key={coin.id} coin={coin} currency={data.currency} />)}
              </tbody>
            </table>
          </div>
          {sorted.length > 25 && (
            <button type="button" className="chip mt-4" onClick={() => setAll((v) => !v)}>
              {all ? "Show the first 25" : `Show all ${sorted.length}`}
            </button>
          )}
        </>
      )}
    </Card>
  );
}

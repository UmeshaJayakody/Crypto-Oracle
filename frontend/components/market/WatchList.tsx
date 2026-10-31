"use client";

import Link from "next/link";
import { CoinIcon } from "@/components/ui/CoinIcon";
import type { MarketList } from "@/lib/engine-types";
import { formatPct, formatPrice } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { useWatchlist } from "@/lib/hooks/useWatchlist";

export function WatchList() {
  const { ids } = useWatchlist();
  const { settings } = useSettings();
  const { data } = useApi<MarketList>(
    settings ? `/api/coins/list?vs_currency=${settings.currency}&per_page=100` : null,
    60,
  );

  return (
    <div className="p-3">
      <p className="eyebrow px-2 py-2">Watchlist</p>
      {ids.map((id) => {
        const coin = data?.coins.find((c) => c.id === id);
        return (
          <Link
            key={id}
            href={`/coin?id=${id}`}
            className="flex items-center gap-2.5 rounded-lg px-2 py-2 hover:bg-white/[0.05]"
          >
            <CoinIcon src={coin?.image} ticker={coin?.symbol ?? id.toUpperCase()} size={20} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-xs">{coin?.symbol ?? id}</span>
              {coin && data && (
                <span className="block font-mono text-xs text-oracle-muted tabular-nums">
                  {formatPrice(coin.price, data.currency)}
                </span>
              )}
            </span>
            {coin?.change_24h != null && (
              <span
                className={`font-mono text-xs tabular-nums ${coin.change_24h >= 0 ? "text-oracle-up-text" : "text-oracle-down-text"}`}
              >
                {formatPct(coin.change_24h)}
              </span>
            )}
          </Link>
        );
      })}
      {ids.length === 0 && (
        <p className="px-2 py-1 text-xs leading-relaxed text-oracle-muted">
          Open a coin and press the star to keep it here.
        </p>
      )}
    </div>
  );
}

import Link from "next/link";
import { CoinIcon } from "@/components/ui/CoinIcon";
import type { MarketCoin } from "@/lib/engine-types";
import { formatCompact, formatPct, formatPrice } from "@/lib/formatters";

export function CoinRow({ coin, currency }: { coin: MarketCoin; currency: string }) {
  return (
    <tr className="relative border-b border-white/[0.05] hover:bg-white/[0.03]">
      <td className="py-2.5 pr-2 font-mono text-xs text-oracle-muted tabular-nums">{coin.rank ?? "–"}</td>
      <td className="px-3 py-2.5">
        <Link href={`/coin?id=${coin.id}`} className="flex items-center gap-2.5 after:absolute after:inset-0">
          <CoinIcon src={coin.image} ticker={coin.symbol} size={22} />
          <span className="font-medium">{coin.name}</span>
          <span className="font-mono text-xs text-oracle-muted">{coin.symbol}</span>
        </Link>
      </td>
      <td className="px-3 py-2.5 text-right font-mono text-[13px] tabular-nums">{formatPrice(coin.price, currency)}</td>
      <Change value={coin.change_1h} />
      <Change value={coin.change_24h} />
      <Change value={coin.change_7d} />
      <td className="px-3 py-2.5 text-right font-mono text-[13px] text-oracle-soft tabular-nums">
        {formatCompact(coin.market_cap, currency)}
      </td>
      <td className="px-3 py-2.5 text-right font-mono text-[13px] text-oracle-soft tabular-nums">
        {formatCompact(coin.volume, currency)}
      </td>
      <td className="py-2.5 pl-5"><Sparkline prices={coin.week} /></td>
    </tr>
  );
}

function Change({ value }: { value: number | null }) {
  const color = value === null ? "text-oracle-muted" : value >= 0 ? "text-oracle-up-text" : "text-oracle-down-text";
  return (
    <td className={`px-3 py-2.5 text-right font-mono text-[13px] tabular-nums ${color}`}>
      {value === null ? "–" : formatPct(value)}
    </td>
  );
}

function Sparkline({ prices }: { prices: number[] }) {
  if (prices.length < 2) return null;
  const [w, h] = [88, 26];
  const min = Math.min(...prices);
  const range = Math.max(...prices) - min || 1;
  const points = prices
    .map((p, i) => `${((i / (prices.length - 1)) * w).toFixed(1)},${(h - ((p - min) / range) * h).toFixed(1)}`)
    .join(" ");
  return (
    <svg width={w} height={h} className="overflow-visible" aria-hidden>
      <polyline points={points} fill="none" stroke="var(--color-oracle-muted)" strokeWidth="1.5" strokeLinejoin="round" />
    </svg>
  );
}

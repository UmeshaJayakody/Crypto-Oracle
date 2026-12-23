import Link from "next/link";
import { clsx } from "clsx";
import { CoinIcon } from "@/components/ui/CoinIcon";
import { Explain } from "@/components/ui/Explain";
import type { BacktestReport, Settings, TradeSignal } from "@/lib/engine-types";
import { formatDay, formatPct, formatPrice, formatTime } from "@/lib/formatters";
import {
  SIDE_WORDS,
  VERDICT_WORDS,
  endMoment,
  inFavour,
  kindLabel,
  position,
  rewardToRisk,
  signalWords,
  testFor,
  testedWords,
} from "@/lib/trades";

interface Props {
  plan: TradeSignal;
  report?: BacktestReport | null;
  settings: Settings;
  currency: string;
  image?: string;
  /** Today's price, in the same currency. */
  now?: number;
}

/** One trade plan: what to do, where to get out, how much to risk, and how such trades did in tests. */
export function PlanCard({ plan: p, report, settings, currency, image, now }: Props) {
  const long = p.side === "long";
  const money = (v: number) => formatPrice(v, currency);
  const pct = (v: number) => formatPct(100 * (v / p.entry - 1), 1);
  const test = testFor(report, p);
  const size = position(p.entry, p.stop, settings.account_size, settings.risk_pct);
  const ratio = rewardToRisk(p);
  const moved = now ? inFavour(p.side, p.entry, now) : null;
  const pastStop = now !== undefined && (long ? now <= p.stop : now >= p.stop);
  const pastTarget = now !== undefined && p.target !== null && (long ? now >= p.target : now <= p.target);

  return (
    <article className="rounded-2xl border border-white/[0.08] bg-white/[0.02] p-4">
      <header className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <Link href={`/coin?id=${p.coin_id}`} className="flex items-center gap-2.5 hover:underline">
          <CoinIcon src={image} ticker={p.ticker} size={26} />
          <span className="text-lg font-medium">{p.name}</span>
          <span className="font-mono text-xs text-oracle-muted">{p.ticker}</span>
        </Link>
        <span
          className={clsx(
            "rounded-md px-2 py-0.5 text-sm font-semibold",
            long ? "bg-oracle-up/15 text-oracle-up-text" : "bg-oracle-down/15 text-oracle-down-text",
          )}
        >
          {long ? "▲" : "▼"} {SIDE_WORDS[p.side]}
        </span>
        <span
          className={clsx(
            "rounded-full border px-2 py-0.5 text-[11px]",
            p.level === "clear" ? "border-oracle-cyan/50 text-oracle-cyan" : "border-white/10 text-oracle-muted",
          )}
        >
          {p.level === "clear" ? "Strong" : "Moderate"}
        </span>
        <span
          className={clsx(
            "ml-auto rounded-full border px-2 py-0.5 text-[11px]",
            p.verdict === "proven" ? "border-oracle-up/50 text-oracle-up-text" : "border-oracle-amber/50 text-oracle-amber",
          )}
        >
          {VERDICT_WORDS[p.verdict]}
        </span>
      </header>
      <p className="mt-2 text-sm text-oracle-soft">
        {signalWords(p)}. <span className="text-oracle-muted">({kindLabel(p.kind, p.horizon, p.level)}.)</span>
      </p>

      <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-3 text-sm sm:grid-cols-4">
        <Level label="Entry" value={money(p.entry)} note={`close of ${formatDay(p.made_for, false)}`} />
        <Level
          label="Stop-loss"
          value={money(p.stop)}
          note={pct(p.stop)}
          tone="down"
          explain="If the price reaches this level, close the trade. The loss is then about what the position size below risks."
        />
        <Level
          label="Target"
          value={p.target === null ? "none" : money(p.target)}
          note={p.target === null ? "hold to the end" : pct(p.target)}
          tone="up"
          explain={
            p.target === null
              ? "This kind of trade did best in tests without a target: it is held to the end unless the stop is hit."
              : "Take the profit if the price reaches this level."
          }
        />
        <Level
          label="Ends"
          value={formatDay(p.ends, false)}
          note={`close at ${formatTime(endMoment(p.ends), settings.timezone, settings.time_format)}`}
          explain="If neither the stop nor the target was reached, close the trade at the end of this day: its daily close at 00:00 UTC, shown below in your time zone."
        />
      </dl>

      <div className="mt-4 grid gap-x-6 gap-y-2 border-t border-white/[0.07] pt-3 text-sm text-oracle-soft sm:grid-cols-2">
        <p>
          <span className="text-oracle-muted">Position size: </span>
          about{" "}
          <span className="font-mono text-oracle-text tabular-nums">
            {size.coins.toLocaleString("en-US", { maximumSignificantDigits: 4 })} {p.ticker}
          </span>{" "}
          ({money(size.value)}), so the stop loses about {money(size.risk)}: {settings.risk_pct}% of {money(settings.account_size)}.
          <Explain>Change the account size and the risk per trade in Settings. Fees and slippage are included.</Explain>
        </p>
        <p>
          <span className="text-oracle-muted">Reward to risk: </span>
          {ratio === null ? "no target, held to the end" : `${ratio.toFixed(1)} to 1`}
          {now !== undefined && moved !== null && (
            <>
              <span className="text-oracle-muted"> · Now </span>
              {money(now)}{" "}
              <span className={moved >= 0 ? "text-oracle-up-text" : "text-oracle-down-text"}>
                ({formatPct(100 * moved, 1)} for this trade)
              </span>
            </>
          )}
        </p>
      </div>
      {(pastStop || pastTarget) && (
        <p className="mt-2 text-sm text-oracle-amber">
          The price is already past the {pastStop ? "stop" : "target"}: this plan no longer works at today&apos;s price.
        </p>
      )}
      {test && <p className="mt-3 text-xs leading-relaxed text-oracle-muted">{testedWords(test)}</p>}
      {p.note && <p className="mt-2 text-xs leading-relaxed text-oracle-amber">{p.note}</p>}
    </article>
  );
}

function Level({
  label,
  value,
  note,
  tone,
  explain,
}: {
  label: string;
  value: string;
  note: string;
  tone?: "up" | "down";
  explain?: string;
}) {
  return (
    <div>
      <dt className="flex items-center text-xs text-oracle-muted">
        {label}
        {explain && <Explain>{explain}</Explain>}
      </dt>
      <dd className="mt-0.5 font-mono text-base text-oracle-text tabular-nums">{value}</dd>
      <dd
        className={clsx(
          "text-xs",
          tone === "up" ? "text-oracle-up-text" : tone === "down" ? "text-oracle-down-text" : "text-oracle-muted",
        )}
      >
        {note}
      </dd>
    </div>
  );
}

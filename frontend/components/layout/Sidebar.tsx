"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { clsx } from "clsx";
import { WatchList } from "@/components/market/WatchList";
import { OracleLogo } from "@/components/ui/OracleLogo";
import type { SourceStatus, SystemStatus } from "@/lib/engine-types";
import { useApi } from "@/lib/hooks/useApi";

const NAV_LINKS = [
  { href: "/",             label: "Dashboard",    icon: "◈" },
  { href: "/signals",      label: "Signals",      icon: "✦" },
  { href: "/reports",      label: "Reports",      icon: "▤" },
  { href: "/track-record", label: "Track record", icon: "◉" },
  { href: "/news",         label: "News",         icon: "◎" },
  { href: "/settings",     label: "Settings",     icon: "◇" },
] as const;

export function Sidebar() {
  const path = usePathname();

  return (
    <aside className="hidden w-60 shrink-0 flex-col border-r border-white/[0.07] bg-white/[0.018] lg:flex">
      <Link href="/" className="flex items-center gap-3 border-b border-white/[0.07] px-5 py-5">
        <OracleLogo size={38} />
        <span>
          <span className="block font-mono text-sm font-semibold tracking-[0.12em]">CRYPTO ORACLE</span>
          <span className="block text-xs text-oracle-muted">Measured forecasts</span>
        </span>
      </Link>

      <nav className="space-y-1 px-3 py-4" aria-label="Main">
        {NAV_LINKS.map(({ href, label, icon }) => (
          <Link
            key={href}
            href={href}
            aria-current={path === href ? "page" : undefined}
            className={clsx(
              "flex items-center gap-3 rounded-lg px-3 py-2 text-sm transition-colors",
              path === href
                ? "bg-white/[0.09] text-oracle-text"
                : "text-oracle-soft hover:bg-white/[0.05] hover:text-oracle-text",
            )}
          >
            <span aria-hidden className={clsx("w-5 text-center font-mono", path === href && "text-oracle-cyan")}>
              {icon}
            </span>
            {label}
          </Link>
        ))}
      </nav>

      <div className="flex-1 overflow-y-auto border-t border-white/[0.07]">
        <WatchList />
      </div>

      <Sources />
    </aside>
  );
}

/** The same links as one row, for narrow screens. */
export function MobileNav() {
  const path = usePathname();
  return (
    <nav className="flex gap-1 overflow-x-auto border-b border-white/[0.07] px-3 py-2 lg:hidden" aria-label="Main">
      {NAV_LINKS.map(({ href, label }) => (
        <Link
          key={href}
          href={href}
          aria-current={path === href ? "page" : undefined}
          className={clsx(
            "rounded-lg px-3 py-1.5 text-sm whitespace-nowrap",
            path === href ? "bg-white/[0.09] text-oracle-text" : "text-oracle-soft",
          )}
        >
          {label}
        </Link>
      ))}
    </nav>
  );
}

/** Real state of every data source, grouped into four lines. */
function Sources() {
  const { data, error } = useApi<SystemStatus>("/api/settings/system", 30);
  const group = (test: (s: SourceStatus) => boolean) => (data?.sources ?? []).filter(test);
  const lines = [
    { label: "Forecast engine", sources: [], engine: true },
    { label: "Binance", sources: group((s) => s.name.startsWith("Binance")) },
    { label: "CoinGecko", sources: group((s) => s.name.startsWith("CoinGecko")) },
    { label: "News feeds", sources: group((s) => s.name.startsWith("News")) },
  ];

  return (
    <div className="space-y-2 border-t border-white/[0.07] px-5 py-4">
      <p className="eyebrow mb-2">Data sources</p>
      {lines.map(({ label, sources, engine }) => {
        const broken = sources.filter((s) => !s.ok);
        // Some of several sources failing is a warning: the others still bring data in.
        let state: State = !sources.length ? "wait" : !broken.length ? "ok" : broken.length < sources.length ? "some" : "bad";
        let detail = broken.map((s) => `${s.name}: ${s.detail}`).join("\n") || "Working";
        let word: string | undefined = state === "some" ? `${sources.length - broken.length} of ${sources.length}` : undefined;
        if (engine) {
          state = error ? "bad" : data?.stage === "ready" ? "ok" : data?.stage === "problem" ? "bad" : "wait";
          detail = error?.message ?? data?.message ?? "Starting";
        } else if (state === "wait") {
          detail = "Not used yet";
        }
        if (engine) word = undefined;
        return <StatusLine key={label} label={label} state={state} detail={detail} word={word} />;
      })}
    </div>
  );
}

type State = "ok" | "some" | "bad" | "wait";

function StatusLine({ label, state, detail, word }: { label: string; state: State; detail: string; word?: string }) {
  word ??= { ok: "OK", some: "Partly", bad: "Problem", wait: "Waiting" }[state];
  return (
    <div className="flex items-center gap-2.5 text-xs" title={detail}>
      <span
        aria-hidden
        className={clsx(
          "size-2 rounded-full",
          state === "ok" && "bg-oracle-up",
          state === "bad" && "bg-oracle-down",
          state === "some" && "bg-oracle-amber",
          state === "wait" && "bg-white/25",
        )}
      />
      <span className="text-oracle-soft">{label}</span>
      <span
        className={clsx(
          "ml-auto",
          state === "bad" ? "text-oracle-down-text" : state === "some" ? "text-oracle-amber" : "text-oracle-muted",
        )}
      >
        {word}
      </span>
    </div>
  );
}

import type {
  BacktestReport,
  Confidence,
  Exit,
  Kind,
  Score,
  Side,
  TradeMonth,
  TradeRow,
  TradeSignal,
  TradeTest,
  Verdict,
} from "./engine-types";
import { formatPct, formatShare } from "./formatters";
import { dayCount } from "./wording";

/** Fees and slippage on entry and exit, as in the engine's trade test. */
export const COSTS = 0.0014;

/** "Next-day call, strong" or "7 days vs other coins, moderate". */
export function kindLabel(kind: Kind, horizon: number, level: Confidence): string {
  const what = kind === "next-day" ? "Next-day call" : `${dayCount(horizon)} vs other coins`;
  return `${what}, ${level === "clear" ? "strong" : "moderate"}`;
}

/** What the signal itself says, in a few words. */
export function signalWords(s: { kind: Kind; horizon: number; side: Side }): string {
  const up = s.side === "long";
  if (s.kind === "next-day") return up ? "More likely to close higher tomorrow" : "More likely to close lower tomorrow";
  return `${up ? "Stronger" : "Weaker"} than most coins over ${dayCount(s.horizon)}`;
}

export const SIDE_WORDS: Record<Side, string> = { long: "Long", short: "Short" };

export const VERDICT_WORDS: Record<Verdict, string> = {
  proven: "Made money in tests",
  "small-edge": "Small edge, could be luck",
  "not-worth": "Not worth trading",
};

export const EXIT_WORDS: Record<Exit, string> = {
  target: "Target hit",
  stop: "Stopped out",
  end: "Ended at the last close",
};

export function testFor(
  report: BacktestReport | null | undefined,
  s: { kind: Kind; horizon: number; level: Confidence },
): TradeTest | undefined {
  return report?.trades.find((t) => t.kind === s.kind && t.horizon === s.horizon && t.level === s.level);
}

/** +0.13R */
export function formatR(r: number, digits = 2): string {
  const text = Math.abs(r).toFixed(digits);
  if (Number(text) === 0) return `${text}R`;
  return `${r < 0 ? "−" : "+"}${text}R`;
}

/** A fraction such as 0.0107 as "+1.07%". */
export const formatNet = (v: number, digits = 2) => formatPct(100 * v, digits);

function margin(s: Score | null, show: (v: number) => string): string {
  return s ? ` (margin ${show(s.low)} to ${show(s.high)})` : "";
}

/** The tested forecast for a kind of trade, in two sentences. */
export function testedWords(t: TradeTest): string {
  const won = t.fresh_win ? formatShare(t.fresh_win.accuracy, 0) : "—";
  const net = t.fresh_net ? formatNet(t.fresh_net.accuracy) : "—";
  const ends =
    t.target_sigma === null
      ? `Stopped out ${formatShare(t.stop_first, 0)} of the time, otherwise held to the end.`
      : `Target first ${formatShare(t.target_first, 0)}, stop first ${formatShare(t.stop_first, 0)}, ended in between ${formatShare(t.ended, 0)}.`;
  return (
    `In 2024–2026 tests, ${t.fresh_trades.toLocaleString("en-US")} trades like this made money ${won} of the time ` +
    `and ${net} per trade on average after costs${margin(t.fresh_net, (v) => formatNet(v))}. ${ends}`
  );
}

/** Why a signal of a kind that lost money has no trade plan. */
export function lostWords(t: TradeTest | undefined): string {
  if (!t?.fresh_net) return "Not enough tested trades to judge this kind.";
  const net = t.fresh_net.accuracy;
  return net < 0
    ? `Not worth trading: in 2024–2026 tests this kind lost ${formatNet(-net).replace("+", "")} per trade after costs.`
    : "Not worth trading: in 2024–2026 tests this kind did not make money after costs and risk.";
}

/** The money at risk and the position that risks it, from the person's settings. */
export function position(entry: number, stop: number, account: number, riskPct: number) {
  const risk = (account * riskPct) / 100;
  const lossPerCoin = Math.abs(entry - stop) + entry * COSTS;
  const coins = lossPerCoin > 0 ? risk / lossPerCoin : 0;
  return { risk, coins, value: coins * entry };
}

/** Change in the trade's favour, as a fraction. */
export function inFavour(side: Side, entry: number, price: number): number {
  return (side === "long" ? 1 : -1) * (price / entry - 1);
}

/** Reward to risk of a plan, both measured from the entry. */
export function rewardToRisk(s: { entry: number; stop: number; target: number | null }): number | null {
  return s.target === null ? null : Math.abs(s.target - s.entry) / Math.abs(s.entry - s.stop);
}

/** The moment a trade ends: the daily close of `ends`, which is 00:00 UTC the next day. */
export function endMoment(ends: string): string {
  return new Date(new Date(`${ends}T00:00:00Z`).getTime() + 86_400_000).toISOString();
}

/** Monthly test results from 2024 on, with the average, best and worst month. */
export function freshMonths(months: TradeMonth[]) {
  const list = months.filter((m) => m.month >= "2024-01");
  const sums = list.map((m) => m.r_sum);
  return {
    list,
    average: sums.length ? sums.reduce((a, b) => a + b, 0) / sums.length : 0,
    worst: sums.length ? Math.min(...sums) : 0,
    best: sums.length ? Math.max(...sums) : 0,
    losing: sums.filter((v) => v < 0).length,
  };
}

/** The closed trades as a CSV file. */
export function tradesCsv(rows: TradeRow[], currency: string): string {
  const head = [
    "coin", "side", "kind", "given_for", "ends", "closed", "how", `entry_${currency}`, `stop_${currency}`,
    `target_${currency}`, `exit_${currency}`, "gross_pct", "funding_pct", "net_pct", "r",
  ];
  const lines = rows.map((r) => {
    const x = r.result;
    return [
      r.ticker, r.side, kindLabel(r.kind, r.horizon, r.level), r.made_for, r.ends, x?.closed ?? "", x?.how ?? "",
      r.entry, r.stop, r.target ?? "", x?.price ?? "", x ? 100 * x.gross : "", x ? 100 * x.funding : "",
      x ? 100 * x.net : "", x?.r ?? "",
    ]
      .map((v) => (typeof v === "string" && /[",\n]/.test(v) ? `"${v.replace(/"/g, '""')}"` : String(v)))
      .join(",");
  });
  return [head.join(","), ...lines].join("\n");
}

export function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

/** Signals without a trade plan, one row per coin and kind, with the reason there is no plan. */
export interface OtherSignal {
  key: string;
  coinId: string;
  name: string;
  ticker: string;
  side: Side;
  title: string;
  strong: boolean;
  reason: string;
}

export function otherSignals(today: TradeSignal[], report: BacktestReport | null | undefined): OtherSignal[] {
  const groups = new Map<string, TradeSignal[]>();
  for (const s of today.filter((x) => !x.plan)) {
    const key = `${s.coin_id}-${s.kind}-${s.side}`;
    groups.set(key, [...(groups.get(key) ?? []), s]);
  }
  return [...groups.entries()].map(([key, list]) => {
    const s = list[0];
    const days = list.map((x) => x.horizon).sort((a, b) => a - b);
    const title =
      s.kind === "next-day"
        ? signalWords(s)
        : `${s.side === "long" ? "Stronger" : "Weaker"} than most coins over ${
            days.length === 1 ? dayCount(days[0]) : `${days.slice(0, -1).join(", ")} and ${days.at(-1)} days`
          }`;
    const noted = list.find((x) => x.note);
    return {
      key,
      coinId: s.coin_id,
      name: s.name,
      ticker: s.ticker,
      side: s.side,
      title,
      strong: list.some((x) => x.level === "clear"),
      reason: noted?.note ?? lostWords(testFor(report, s)),
    };
  });
}

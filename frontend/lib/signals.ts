import type { BacktestReport, CoinForecast } from "./engine-types";
import { formatChance, formatShare } from "./formatters";
import { bigMoveLabel, dayCount } from "./wording";

export type SignalKind = "direction" | "strength" | "big";
export type Tone = "up" | "down" | "warn" | "calm";

export interface Signal {
  key: string;
  kind: SignalKind;
  coinId: string;
  name: string;
  ticker: string;
  tone: Tone;
  /** What the signal says, in a few words. */
  title: string;
  /** The number behind it. */
  value: string;
  strong: boolean;
  /** How unusual the signal is, for sorting: about 0.3 for a weak one, 1 for a very strong one. */
  score: number;
  /** How often signals like it were right in tests, in one sentence. */
  tested: string | null;
}

export const KIND_WORDS: Record<SignalKind, string> = {
  direction: "Up or down",
  strength: "Against other coins",
  big: "Big move",
};

const count = (n: number) => n.toLocaleString("en-US");

/**
 * Every signal in today's forecasts. Only kinds that beat chance (or the usual rate) in tests
 * are included, and a forecast becomes a signal only at the confidence levels that did.
 */
export function findSignals(coins: CoinForecast[], report?: BacktestReport | null): Signal[] {
  const out: Signal[] = [];
  for (const f of coins) {
    const base = { coinId: f.coin_id, name: f.name, ticker: f.ticker };

    const d = f.direction;
    if (d.confidence !== "none") {
      const up = d.chance > 0.5;
      const right = d.measured?.accuracy ?? 0.5;
      out.push({
        ...base,
        key: `${f.coin_id}-direction`,
        kind: "direction",
        tone: up ? "up" : "down",
        title: d.confidence === "lean" ? `Leaning ${up ? "up" : "down"} tomorrow` : `${up ? "Up" : "Down"} tomorrow`,
        value: `${formatShare(up ? d.chance : 1 - d.chance, 0)} chance`,
        strong: d.confidence === "clear",
        score: (right - 0.5) / 0.1,
        tested: d.measured
          ? `Calls this confident were right ${formatShare(right)} of the time in ${count(d.measured.count)} tests.`
          : null,
      });
    }

    for (const stronger of [true, false]) {
      const calls = f.strength.filter((s) => s.confidence !== "none" && s.chance > 0.5 === stronger);
      if (calls.length === 0) continue;
      const best = calls.reduce((a, b) => ((b.measured?.accuracy ?? 0) > (a.measured?.accuracy ?? 0) ? b : a));
      const right = best.measured?.accuracy ?? 0.5;
      out.push({
        ...base,
        key: `${f.coin_id}-strength-${stronger}`,
        kind: "strength",
        tone: stronger ? "up" : "down",
        title: `${stronger ? "Stronger" : "Weaker"} than most coins`,
        value: `over ${joinDays(calls.map((c) => c.horizon))}`,
        strong: calls.some((c) => c.confidence === "clear"),
        score: (right - 0.5) / 0.1,
        tested: best.measured
          ? `The ${best.horizon}-day call at this confidence was right ${formatShare(right)} of the time in ${count(best.measured.count)} tests.`
          : null,
      });
    }

    for (const b of f.big_moves) {
      const ratio = b.chance / b.usual;
      if (ratio > 0.75 && ratio < 1.3) continue;
      const more = ratio >= 1.3;
      const test = report?.big_moves.find((r) => r.horizon === b.horizon);
      const top = test?.buckets.at(-1);
      const bottom = test?.buckets[0];
      out.push({
        ...base,
        key: `${f.coin_id}-big-${b.horizon}`,
        kind: "big",
        tone: more ? "warn" : "calm",
        title: `${bigMoveLabel(b)}: ${more ? "more" : "less"} likely than usual`,
        value: `${formatChance(b.chance)} (usual ${formatChance(b.usual)})`,
        strong: ratio >= 1.6 || ratio <= 0.6,
        // A warning matters more than a quiet spell, and neither outranks a tested call by size alone.
        score: Math.min(1, Math.abs(Math.log2(ratio))) * (more ? 1 : 0.5),
        tested:
          top && bottom
            ? more
              ? `In tests, the riskiest fifth of days had such a move ${formatShare(top.happened, 0)} of the time, against ${formatShare(test.happened, 0)} on average.`
              : `In tests, the calmest fifth of days had such a move only ${formatShare(bottom.happened, 0)} of the time, against ${formatShare(test.happened, 0)} on average.`
            : null,
      });
    }
  }
  return out.sort((a, b) => Number(b.strong) - Number(a.strong) || b.score - a.score);
}

/** "3, 7 and 14 days" */
function joinDays(days: number[]): string {
  const sorted = [...days].sort((a, b) => a - b);
  if (sorted.length === 1) return dayCount(sorted[0]);
  return `${sorted.slice(0, -1).join(", ")} and ${sorted.at(-1)} days`;
}

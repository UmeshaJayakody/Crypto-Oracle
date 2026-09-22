import type { NewsItem } from "./engine-types";

export type Mood = "good" | "bad" | "neutral" | "unscored";

/** Scores run from -1 to +1. Small ones do not count as good or bad. */
export function moodOf(score: number | undefined): Mood {
  if (score === undefined) return "unscored";
  return score >= 0.15 ? "good" : score <= -0.15 ? "bad" : "neutral";
}

/** Average score of the headlines Claude has read, or null if there are none. */
export function averageScore(items: NewsItem[]): { value: number; count: number } | null {
  const scores = items.flatMap((n) => (n.score ? [n.score.score] : []));
  if (scores.length === 0) return null;
  return { value: scores.reduce((sum, s) => sum + s, 0) / scores.length, count: scores.length };
}

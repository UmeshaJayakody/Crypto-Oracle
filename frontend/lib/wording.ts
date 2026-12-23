import type { Call } from "./engine-types";

/**
 * Turns a yes/no forecast into words. "Clear" and "lean" are used only where that level of
 * confidence beat a coin flip in the test; everything else is honestly "no clear call".
 */
export function describe(call: Call, yes: string, no: string, none: string): string {
  if (call.confidence === "none") return none;
  const side = call.chance > 0.5 ? yes : no;
  return call.confidence === "lean" ? `Leaning ${side}` : side.charAt(0).toUpperCase() + side.slice(1);
}

export const directionWords = (c: Call) => describe(c, "up", "down", "No clear call");
export const strengthWords = (c: Call) => describe(c, "stronger", "weaker", "No edge");

/** "1 day", "7 days" */
export function dayCount(days: number): string {
  return days === 1 ? "1 day" : `${days} days`;
}

/** The day's expected move compared with the coin's usual one. */
export function moodWords(mood: string): string {
  return ({ calm: "smaller than usual", rough: "bigger than usual" } as Record<string, string>)[mood] ?? "usual size";
}

/** "a move over 5% by tomorrow's close" */
export function bigMoveLabel(b: { horizon: number; threshold_pct: number }): string {
  return b.horizon === 1
    ? `Over ±${b.threshold_pct}% tomorrow`
    : `Over ±${b.threshold_pct}% in ${dayCount(b.horizon)}`;
}

/** How the chance of a big move compares with what is usual for the coin. */
export function bigMoveWords(b: { chance: number; usual: number }): "more likely" | "less likely" | "about usual" {
  const ratio = b.chance / b.usual;
  return ratio >= 1.3 ? "more likely" : ratio <= 0.75 ? "less likely" : "about usual";
}

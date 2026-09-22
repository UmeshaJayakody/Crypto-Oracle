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

import { CURRENCIES } from "./constants";

function symbolOf(currency: string): string {
  const code = currency.toLowerCase();
  return CURRENCIES.find((c) => c.code === code)?.symbol ?? `${code.toUpperCase()} `;
}

function plain(value: number): string {
  const size = Math.abs(value);
  if (size >= 1_000) return value.toLocaleString("en-US", { maximumFractionDigits: 0 });
  if (size >= 1) return value.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  if (size === 0) return "0";
  // Small prices need their first digits, not two decimals: DOGE is 0.0479, PEPE is 0.00000349.
  return value.toLocaleString("en-US", { minimumSignificantDigits: 3, maximumSignificantDigits: 4 });
}

/** A price with enough digits to be useful at any size: $45,513, $57.47, $0.0479. */
export function formatPrice(value: number, currency: string): string {
  return `${symbolOf(currency)}${plain(value)}`;
}

/** Axis labels with just enough digits for the steps between them: $0.998, $0.999, $1.000. */
export function formatAxis(values: readonly number[], currency: string): string[] {
  const step = Math.min(...values.slice(1).map((v, i) => Math.abs(v - values[i])));
  if (!Number.isFinite(step) || step <= 0) return values.map((v) => formatPrice(v, currency));
  let digits = Math.min(Math.max(Math.ceil(-Math.log10(step) - 1e-9), 0), 15);
  // A step of 0.0025 needs one digit more than a step of 0.002.
  const scaled = step * 10 ** digits;
  if (digits > 0 && Math.abs(scaled - Math.round(scaled)) > 0.01) digits += 1;
  return values.map(
    (v) =>
      symbolOf(currency) +
      v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits }),
  );
}

/** Big amounts in short form: $1.7T, Rs 304.56T. */
export function formatCompact(value: number, currency: string): string {
  const short = value.toLocaleString("en-US", { notation: "compact", maximumFractionDigits: 2 });
  return `${symbolOf(currency)}${short}`;
}

/** A signed change in percent: +1.25%, −0.40%. */
export function formatPct(value: number, digits = 2): string {
  const text = Math.abs(value).toFixed(digits);
  if (Number(text) === 0) return `${text}%`;
  return `${value < 0 ? "−" : "+"}${text}%`;
}

/** A share between 0 and 1 as a percentage: 54.8%. */
export function formatShare(value: number, digits = 1): string {
  return `${(value * 100).toFixed(digits)}%`;
}

/** A chance in whole percent, with "<1%" for tiny ones instead of a misleading "0%". */
export function formatChance(value: number): string {
  return value < 0.01 ? "<1%" : formatShare(value, 0);
}

/** A UTC calendar day such as "2026-12-15", shown as "15 Dec 2026". */
export function formatDay(day: string, withYear = true): string {
  return new Date(`${day}T00:00:00Z`).toLocaleDateString("en-GB", {
    timeZone: "UTC",
    day: "numeric",
    month: "short",
    year: withYear ? "numeric" : undefined,
  });
}

/** A moment in the person's own time zone. */
export function formatTime(iso: string, timeZone: string, timeFormat: string): string {
  return new Date(iso).toLocaleString("en-GB", {
    timeZone,
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    hour12: timeFormat === "12h",
  });
}

export function formatTimeAgo(iso: string): string {
  const minutes = Math.floor((Date.now() - new Date(iso).getTime()) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? "1 day ago" : `${days} days ago`;
}

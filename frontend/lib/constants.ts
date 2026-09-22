export const CURRENCIES = [
  { code: "usd", symbol: "$",   name: "US Dollar" },
  { code: "lkr", symbol: "Rs ", name: "Sri Lankan Rupee" },
  { code: "eur", symbol: "€",   name: "Euro" },
  { code: "gbp", symbol: "£",   name: "British Pound" },
  { code: "inr", symbol: "₹",   name: "Indian Rupee" },
  { code: "jpy", symbol: "¥",   name: "Japanese Yen" },
  { code: "aud", symbol: "A$",  name: "Australian Dollar" },
  { code: "sgd", symbol: "S$",  name: "Singapore Dollar" },
  { code: "myr", symbol: "RM",  name: "Malaysian Ringgit" },
  { code: "cad", symbol: "C$",  name: "Canadian Dollar" },
] as const;

export const TIMEZONES = [
  { tz: "Asia/Colombo",     label: "Colombo (UTC+5:30)" },
  { tz: "Asia/Kolkata",     label: "Mumbai (UTC+5:30)" },
  { tz: "UTC",              label: "UTC" },
  { tz: "America/New_York", label: "New York" },
  { tz: "Europe/London",    label: "London" },
  { tz: "Asia/Singapore",   label: "Singapore (UTC+8)" },
  { tz: "Asia/Tokyo",       label: "Tokyo (UTC+9)" },
] as const;

/** Past days that can be shown on the price chart. */
export const HISTORY_RANGES = [
  { label: "1M",  days: 30 },
  { label: "3M",  days: 90 },
  { label: "6M",  days: 180 },
  { label: "1Y",  days: 365 },
  { label: "3Y",  days: 1095 },
  { label: "All", days: 3000 },
] as const;

/** Future days that can be drawn on the price chart. */
export const FORECAST_RANGES = [7, 14, 30] as const;

/** Forecast lengths the engine is tested on. */
export const HORIZONS = [1, 3, 7, 14, 30] as const;

/** The same colours as in globals.css, for the canvas chart. */
export const CHART_COLORS = {
  text:     "#8790a5",
  grid:     "rgba(255,255,255,0.05)",
  border:   "rgba(255,255,255,0.12)",
  up:       "#1fa38a",
  down:     "#e8635f",
  forecast: "#5b8def",
  example:  "rgba(180,188,205,0.55)",
  missed:   "#f0b04a",
} as const;

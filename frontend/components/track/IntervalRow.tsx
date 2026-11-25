import { clsx } from "clsx";
import { formatShare } from "@/lib/formatters";

interface Props {
  label: string;
  value: number;
  low?: number;
  high?: number;
  /** Both ends of the scale and the line everything is compared with. */
  from: number;
  to: number;
  line: number;
  tone?: "main" | "strong" | "old";
  /** Extra single dots, for example one per year. */
  dots?: { value: number; title: string }[];
  note?: string;
}

const COLUMNS =
  "grid grid-cols-[7.5rem_minmax(6rem,1fr)_3.4rem] items-center gap-x-3 sm:grid-cols-[9.5rem_minmax(8rem,1fr)_3.4rem_7.6rem]";

/** One measured number on a shared scale, with its 95% margin and a comparison line. */
export function IntervalRow({ label, value, low, high, from, to, line, tone = "main", dots, note }: Props) {
  const at = (v: number) => `${Math.min(Math.max((v - from) / (to - from), 0), 1) * 100}%`;
  const color = tone === "old" ? "bg-oracle-muted" : "bg-oracle-forecast";
  const margin = low !== undefined && high !== undefined ? `${formatShare(low)}–${formatShare(high)}` : undefined;

  return (
    <div
      className={clsx(COLUMNS, "rounded py-0.5 hover:bg-white/[0.04]")}
      title={margin && `${label}: ${formatShare(value)}, margin ${margin}`}
    >
      <span className={clsx("text-sm", tone === "old" ? "text-oracle-muted" : "text-oracle-soft")}>{label}</span>
      <span className="relative block h-5" aria-hidden>
        <span className="absolute inset-x-0 top-1/2 h-px bg-white/[0.07]" />
        <span className="absolute inset-y-0 border-l-[1.5px] border-dashed border-oracle-soft/60" style={{ left: at(line) }} />
        {low !== undefined && high !== undefined && (
          <span
            className={clsx("absolute top-1/2 h-0.5 -translate-y-1/2 opacity-70", color)}
            style={{ left: at(low), right: `calc(100% - ${at(high)})` }}
          />
        )}
        {dots?.map((d) => (
          <span
            key={d.title}
            title={d.title}
            className="absolute top-1/2 size-1.5 -translate-1/2 rounded-full bg-white/40"
            style={{ left: at(d.value) }}
          />
        ))}
        <span
          className={clsx(
            "absolute top-1/2 -translate-1/2 rounded-full ring-2 ring-oracle-surface",
            color,
            tone === "strong" ? "size-3" : "size-2.5",
          )}
          style={{ left: at(value) }}
        />
      </span>
      <span className="text-right font-mono text-sm tabular-nums">{formatShare(value)}</span>
      <span className="hidden text-right font-mono text-xs text-oracle-muted tabular-nums sm:block">{note ?? margin}</span>
    </div>
  );
}

/** The numbers under a group of rows. */
export function IntervalAxis({ from, to, ticks, lineName }: { from: number; to: number; ticks: number[]; lineName: string }) {
  return (
    <div className={COLUMNS} aria-hidden>
      <span className="text-xs text-oracle-muted">{lineName}</span>
      <span className="relative block h-5 font-mono text-xs text-oracle-muted tabular-nums">
        {ticks.map((t) => (
          <span key={t} className="absolute -translate-x-1/2" style={{ left: `${((t - from) / (to - from)) * 100}%` }}>
            {Math.round(t * 100)}%
          </span>
        ))}
      </span>
    </div>
  );
}

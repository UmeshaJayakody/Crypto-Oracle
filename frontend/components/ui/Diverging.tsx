import { clsx } from "clsx";

interface Props {
  /** Distance from the middle, between -1 and 1. */
  value: number;
  /** Grey bar: the number exists but proves nothing. */
  faint?: boolean;
  className?: string;
}

/** A bar that grows left or right from a middle line. The number always stands beside it. */
export function Diverging({ value, faint, className }: Props) {
  const size = Math.min(Math.abs(value), 1) * 50;
  return (
    <div className={clsx("relative h-2 rounded-full bg-white/[0.06]", className)} aria-hidden>
      <div
        className={clsx(
          "absolute inset-y-0",
          value >= 0 ? "left-1/2 rounded-r" : "right-1/2 rounded-l",
          faint ? "bg-white/30" : value >= 0 ? "bg-oracle-up" : "bg-oracle-down",
        )}
        style={{ width: `${size}%` }}
      />
      <div className="absolute -inset-y-0.5 left-1/2 w-px bg-white/40" />
    </div>
  );
}

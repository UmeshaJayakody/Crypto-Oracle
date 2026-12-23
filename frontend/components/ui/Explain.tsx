"use client";

import { useId } from "react";
import { clsx } from "clsx";

interface Props {
  /** The explanation, in one or two plain sentences. */
  children: React.ReactNode;
  /** Opens to the left, for labels near the right edge. */
  left?: boolean;
  className?: string;
}

/** A small "?" that explains the label next to it, on hover or keyboard focus. */
export function Explain({ children, left = false, className }: Props) {
  const id = useId();
  return (
    <span className={clsx("group relative inline-flex align-middle", className)}>
      <button
        type="button"
        aria-describedby={id}
        aria-label="What does this mean?"
        className="ml-1 inline-flex h-4 w-4 items-center justify-center rounded-full border border-white/25 text-[10px] leading-none text-oracle-muted hover:border-oracle-cyan hover:text-oracle-cyan focus-visible:border-oracle-cyan focus-visible:text-oracle-cyan focus-visible:outline-none"
      >
        ?
      </button>
      <span
        id={id}
        role="tooltip"
        className={clsx(
          "pointer-events-none invisible absolute top-6 z-30 w-64 rounded-lg border border-white/10 bg-oracle-card px-3 py-2 text-left text-xs leading-relaxed font-normal tracking-normal normal-case text-oracle-soft opacity-0 shadow-xl transition-opacity group-focus-within:visible group-focus-within:opacity-100 group-hover:visible group-hover:opacity-100",
          left ? "right-0" : "left-0",
        )}
      >
        {children}
      </span>
    </span>
  );
}

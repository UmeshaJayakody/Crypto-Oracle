"use client";

import { useState } from "react";

/** A coin's logo, or its first letter while there is no picture. */
export function CoinIcon({ src, ticker, size }: { src?: string; ticker: string; size: number }) {
  const [broken, setBroken] = useState<string | null>(null);
  const box = { width: size, height: size };

  if (!src || broken === src) {
    return (
      <span
        aria-hidden
        style={{ ...box, fontSize: size * 0.5 }}
        className="inline-flex shrink-0 items-center justify-center rounded-full bg-white/10 font-mono text-oracle-soft"
      >
        {ticker.charAt(0)}
      </span>
    );
  }
  return (
    <img
      src={src}
      alt=""
      loading="lazy"
      style={box}
      className="shrink-0 rounded-full"
      onError={() => setBroken(src)}
    />
  );
}

"use client";

import { useRouter } from "next/navigation";
import { useEffect, useId, useRef, useState } from "react";
import { clsx } from "clsx";
import { CoinIcon } from "@/components/ui/CoinIcon";
import type { CoinHit } from "@/lib/engine-types";
import { useApi } from "@/lib/hooks/useApi";

/** Finds any coin by name or ticker and opens its page. */
export function CoinSearch() {
  const router = useRouter();
  const listId = useId();
  const box = useRef<HTMLDivElement>(null);
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);

  // Wait for a short pause in typing, so one word is one request.
  useEffect(() => {
    const timer = setTimeout(() => setQuery(text.trim()), 350);
    return () => clearTimeout(timer);
  }, [text]);

  useEffect(() => {
    const close = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, []);

  const ready = query.length >= 2;
  const { data, error, isLoading } = useApi<CoinHit[]>(
    ready ? `/api/coins/search?q=${encodeURIComponent(query)}` : null,
  );
  const hits = ready ? (data ?? []) : [];

  const choose = (hit: CoinHit | undefined) => {
    if (!hit) return;
    setText("");
    setQuery("");
    setOpen(false);
    router.push(`/coin?id=${encodeURIComponent(hit.id)}`);
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      setActive((i) => (hits.length ? (i + step + hits.length) % hits.length : 0));
    } else if (e.key === "Enter") {
      choose(hits[active]);
    } else if (e.key === "Escape") {
      setOpen(false);
    }
  };

  return (
    <div ref={box} className="relative">
      <input
        type="search"
        role="combobox"
        aria-label="Search coins"
        aria-expanded={open && ready}
        aria-controls={listId}
        aria-activedescendant={open && hits.length ? `${listId}-${active}` : undefined}
        placeholder="Search any coin"
        autoComplete="off"
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setActive(0);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={onKeyDown}
      />
      {open && ready && (
        <ul
          id={listId}
          role="listbox"
          className="absolute inset-x-0 top-full mt-1 overflow-hidden rounded-lg border border-white/[0.14] bg-oracle-card shadow-2xl"
        >
          {hits.map((hit, i) => (
            <li
              key={hit.id}
              id={`${listId}-${i}`}
              role="option"
              aria-selected={i === active}
              onMouseDown={() => choose(hit)}
              onMouseEnter={() => setActive(i)}
              className={clsx("flex cursor-pointer items-center gap-2.5 px-3 py-2 text-sm", i === active && "bg-white/[0.07]")}
            >
              <CoinIcon src={hit.thumb} ticker={hit.symbol} size={18} />
              <span className="truncate">{hit.name}</span>
              <span className="ml-auto font-mono text-xs text-oracle-muted">{hit.symbol}</span>
            </li>
          ))}
          {hits.length === 0 && (
            <li className="px-3 py-2.5 text-sm text-oracle-muted">
              {error ? error.message : isLoading || query !== text.trim() ? "Searching…" : "No coin found"}
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

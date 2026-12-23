"use client";

import { useEffect, useState } from "react";

interface Props {
  /** Remembers per page whether the box was closed. */
  id: string;
  title: string;
  /** List items. */
  children: React.ReactNode;
}

/** A short explanation of a page, open until the reader closes it once. */
export function HowToRead({ id, title, children }: Props) {
  const key = `oracle-help-${id}`;
  const [open, setOpen] = useState(true);
  useEffect(() => {
    setOpen(localStorage.getItem(key) !== "closed");
  }, [key]);

  return (
    <details
      open={open}
      onToggle={(e) => {
        const now = e.currentTarget.open;
        setOpen(now);
        localStorage.setItem(key, now ? "open" : "closed");
      }}
      className="mb-4 rounded-xl border border-white/[0.08] bg-white/[0.02] px-4 py-3 text-sm"
    >
      <summary className="cursor-pointer text-oracle-cyan select-none">{title}</summary>
      <ul className="mt-2 max-w-4xl list-disc space-y-1.5 pl-5 leading-relaxed text-oracle-soft [&_b]:font-medium [&_b]:text-oracle-text">
        {children}
      </ul>
    </details>
  );
}

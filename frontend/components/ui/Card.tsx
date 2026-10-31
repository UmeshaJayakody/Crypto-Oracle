import { clsx } from "clsx";

interface Props {
  title?: string;
  /** Shown on the right side of the title. */
  aside?: React.ReactNode;
  className?: string;
  children: React.ReactNode;
}

export function Card({ title, aside, className, children }: Props) {
  return (
    <section className={clsx("glass-static p-5", className)}>
      {(title || aside) && (
        <div className="mb-4 flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          {title && <h2 className="eyebrow">{title}</h2>}
          {aside}
        </div>
      )}
      {children}
    </section>
  );
}

/** A problem or an empty state, in plain words. */
export function Notice({ children, bad = false }: { children: React.ReactNode; bad?: boolean }) {
  return (
    <p
      role={bad ? "alert" : undefined}
      className={clsx(
        "rounded-xl border px-4 py-3 text-sm",
        bad ? "border-oracle-down/40 bg-oracle-down/10 text-oracle-down-text" : "border-white/[0.08] text-oracle-soft",
      )}
    >
      {children}
    </p>
  );
}

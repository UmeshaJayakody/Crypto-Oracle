"use client";

interface Props<T extends string | number> {
  label: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  /** Hide the label visually; screen readers still get it. */
  quiet?: boolean;
}

/** One row of buttons where exactly one is active. */
export function Choices<T extends string | number>({ label, options, value, onChange, quiet }: Props<T>) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap items-center gap-1.5">
      {!quiet && <span className="mr-1 text-xs text-oracle-muted">{label}</span>}
      {options.map((o) => (
        <button key={o.value} type="button" className="chip" aria-pressed={o.value === value} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

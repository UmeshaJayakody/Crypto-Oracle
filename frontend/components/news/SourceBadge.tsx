export function SourceBadge({ source }: { source: string }) {
  return (
    <span className="rounded-md border border-white/12 bg-white/[0.04] px-2 py-0.5 text-xs text-oracle-soft">{source}</span>
  );
}

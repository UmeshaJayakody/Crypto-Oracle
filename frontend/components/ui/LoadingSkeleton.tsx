import { clsx } from "clsx";

export function LoadingSkeleton({ className }: { className?: string }) {
  return <div className={clsx("skeleton", className)} aria-hidden />;
}

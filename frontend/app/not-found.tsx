import Link from "next/link";

export default function NotFound() {
  return (
    <div className="mx-auto max-w-lg space-y-3 p-10 text-center">
      <h1 className="font-display text-2xl">This page does not exist</h1>
      <Link href="/" className="text-oracle-cyan underline">Back to the dashboard</Link>
    </div>
  );
}

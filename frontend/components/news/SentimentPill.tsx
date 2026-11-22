import { clsx } from "clsx";
import type { NewsScore } from "@/lib/engine-types";
import { moodOf } from "@/lib/mood";

/** Claude's score for one headline. */
export function SentimentPill({ score }: { score: NewsScore | null }) {
  const mood = moodOf(score?.score);
  if (!score || mood === "unscored") return <span className="text-xs text-oracle-muted">Not scored</span>;
  const { icon, word } = {
    good: { icon: "▲", word: "Good" },
    bad: { icon: "▼", word: "Bad" },
    neutral: { icon: "●", word: "Neutral" },
  }[mood];
  return (
    <span
      title={`Scored by ${score.model}`}
      className={clsx(
        "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-xs whitespace-nowrap",
        mood === "good" && "border-oracle-up/45 text-oracle-up-text",
        mood === "bad" && "border-oracle-down/45 text-oracle-down-text",
        mood === "neutral" && "border-white/15 text-oracle-soft",
      )}
    >
      <span aria-hidden>{icon}</span>
      {word}
      <span className="font-mono">
        {score.score < 0 ? "−" : "+"}
        {Math.abs(score.score).toFixed(2)}
      </span>
    </span>
  );
}

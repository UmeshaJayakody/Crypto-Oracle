import { SentimentPill } from "./SentimentPill";
import { SourceBadge } from "./SourceBadge";
import type { NewsItem } from "@/lib/engine-types";
import { formatTimeAgo } from "@/lib/formatters";

const HORIZON_WORDS: Record<string, string> = {
  short: "matters for days",
  medium: "matters for weeks",
  long: "matters for months",
};

export function NewsCard({ article, compact = false }: { article: NewsItem; compact?: boolean }) {
  return (
    <a href={article.url} target="_blank" rel="noopener noreferrer" className="glass block p-4">
      <span className="mb-2 flex flex-wrap items-center gap-2">
        <SourceBadge source={article.source} />
        <span className="text-xs text-oracle-muted">{formatTimeAgo(article.published)}</span>
        <span className="ml-auto"><SentimentPill score={article.score} /></span>
      </span>
      <span className="block leading-snug font-medium">{article.title}</span>
      {!compact && article.summary && (
        <span className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-oracle-muted">{article.summary}</span>
      )}
      {article.score && (
        <span className="mt-2 block border-t border-white/[0.07] pt-2 text-xs leading-relaxed text-oracle-soft">
          Claude: {article.score.reason}{" "}
          <span className="text-oracle-muted">({HORIZON_WORDS[article.score.horizon]})</span>
        </span>
      )}
    </a>
  );
}

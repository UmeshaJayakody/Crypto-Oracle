"use client";

import { useState } from "react";
import { NewsCard } from "./NewsCard";
import { Card, Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { NewsItem } from "@/lib/engine-types";
import { useApi } from "@/lib/hooks/useApi";
import { averageScore } from "@/lib/mood";

type Scope = "coin" | "market";

/** News about one coin, and news about the whole market that also moves it. */
export function NewsFeed({ coinId, ticker, hours }: { coinId: string; ticker: string; hours: number }) {
  const [scope, setScope] = useState<Scope>("coin");
  const { data, error } = useApi<NewsItem[]>(
    `/api/news/${encodeURIComponent(coinId)}?hours_back=${Math.max(hours, 72)}&limit=100`,
    300,
  );
  const about = data?.filter((n) => n.coins.includes(coinId)) ?? [];
  const market = data?.filter((n) => !n.coins.includes(coinId)) ?? [];
  const shown = (scope === "coin" ? about : market).slice(0, 12);
  const average = averageScore(about);

  return (
    <Card
      title="News"
      aside={
        <Choices<Scope>
          quiet
          label="News about"
          options={[
            { value: "coin", label: `${ticker} (${about.length})` },
            { value: "market", label: `Whole market (${market.length})` },
          ]}
          value={scope}
          onChange={setScope}
        />
      }
    >
      {average && scope === "coin" && (
        <p className="mb-3 text-xs text-oracle-muted">
          Claude&apos;s average score: {average.value.toFixed(2)} from {average.count} headlines. It is shown for you to
          read and does not change the forecast.
        </p>
      )}
      {error && !data && <Notice bad>{error.message}</Notice>}
      {!error && !data && <LoadingSkeleton className="h-40" />}
      {data && shown.length === 0 && <Notice>No news about this in the last {Math.max(hours, 72)} hours.</Notice>}
      <div className="grid gap-3 md:grid-cols-2">
        {shown.map((article) => <NewsCard key={article.id} article={article} compact />)}
      </div>
    </Card>
  );
}

"use client";

import { useState } from "react";
import { NewsCard } from "@/components/news/NewsCard";
import { Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { ForecastList, NewsItem } from "@/lib/engine-types";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { averageScore, moodOf, type Mood } from "@/lib/mood";

export default function NewsPage() {
  const [coin, setCoin] = useState("all");
  const [mood, setMood] = useState<Mood | "all">("all");
  const { settings } = useSettings();
  const { data, error } = useApi<NewsItem[]>(
    settings ? `/api/news?hours_back=${settings.news_hours}&limit=300` : null,
    300,
  );
  const { data: forecasts } = useApi<ForecastList>("/api/forecast?vs_currency=usd");

  const byCoin = (data ?? []).filter((n) => coin === "all" || n.coins.includes(coin));
  const count = (m: Mood) => byCoin.filter((n) => moodOf(n.score?.score) === m).length;
  const shown = byCoin.filter((n) => mood === "all" || moodOf(n.score?.score) === mood);
  const average = averageScore(byCoin);
  const unscored = count("unscored");

  return (
    <div className="mx-auto max-w-[1300px] space-y-4 p-4 sm:p-6">
      <h1 className="font-display text-2xl">News</h1>

      <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
        <label className="flex items-center gap-2 text-xs text-oracle-muted">
          About
          <select value={coin} onChange={(e) => setCoin(e.target.value)}>
            <option value="all">Everything</option>
            <option value="market">The whole market</option>
            {forecasts?.coins.map((f) => <option key={f.coin_id} value={f.coin_id}>{f.name}</option>)}
          </select>
        </label>
        <Choices<Mood | "all">
          label="Mood"
          options={[
            { value: "all", label: `All (${byCoin.length})` },
            { value: "good", label: `Good (${count("good")})` },
            { value: "bad", label: `Bad (${count("bad")})` },
            { value: "neutral", label: `Neutral (${count("neutral")})` },
            { value: "unscored", label: `Not scored (${unscored})` },
          ]}
          value={mood}
          onChange={setMood}
        />
      </div>

      {average && (
        <p className="text-sm text-oracle-soft">
          Claude&apos;s average score is {average.value.toFixed(2)} (from −1 bad to +1 good) over {average.count} headlines.
          Scores are for reading only. They do not change the forecast until they have proven that they help.
        </p>
      )}
      {data && unscored > 0 && (
        <Notice>
          {unscored} {unscored === 1 ? "headline has" : "headlines have"} no score yet. In Claude Code, run{" "}
          <code className="font-mono text-oracle-cyan">/score-news</code> and Claude reads them for you.
        </Notice>
      )}

      {error && !data && <Notice bad>{error.message}</Notice>}
      {data && shown.length === 0 && (
        <Notice>No headlines match this in the last {settings?.news_hours} hours.</Notice>
      )}
      <div className="grid gap-3 lg:grid-cols-2">
        {!data && !error && Array.from({ length: 6 }, (_, i) => <LoadingSkeleton key={i} className="h-32" />)}
        {shown.map((article) => <NewsCard key={article.id} article={article} />)}
      </div>
    </div>
  );
}

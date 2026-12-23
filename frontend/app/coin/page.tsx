"use client";

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { CandlestickChart, ChartLegend } from "@/components/chart/CandlestickChart";
import { NewsFeed } from "@/components/news/NewsFeed";
import { BigMovePanel } from "@/components/prediction/BigMovePanel";
import { DayTable } from "@/components/prediction/DayTable";
import { HowToRead } from "@/components/ui/HowToRead";
import { OracleScore } from "@/components/prediction/OracleScore";
import { PredictionPanel, type ChartChoices } from "@/components/prediction/PredictionPanel";
import { PredictionStats } from "@/components/prediction/PredictionStats";
import { SignalBreakdown } from "@/components/prediction/SignalBreakdown";
import { StrengthPanel } from "@/components/prediction/StrengthPanel";
import { Card, Notice } from "@/components/ui/Card";
import { CoinIcon } from "@/components/ui/CoinIcon";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import type { CoinInfo, ForecastView, History, PastForecast, Settings, TrackRecord } from "@/lib/engine-types";
import { formatCompact, formatDay, formatPct, formatPrice } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { useSettings } from "@/lib/hooks/useSettings";
import { useWatchlist } from "@/lib/hooks/useWatchlist";

export default function CoinPage() {
  return (
    <Suspense>
      <FromAddress />
    </Suspense>
  );
}

/** Pages are plain files, so the coin is named in the address: /coin?id=bitcoin */
function FromAddress() {
  const id = useSearchParams().get("id")?.toLowerCase();
  const { settings, error } = useSettings();

  if (!id) return <NoCoin reason="No coin is chosen." />;
  if (!settings) return <div className="p-6">{error && <Notice bad>{error.message}</Notice>}</div>;
  // A new coin starts with a fresh page, so no number of the last coin stays behind.
  return <Coin key={id} id={id} settings={settings} />;
}

function NoCoin({ reason }: { reason: string }) {
  return (
    <div className="p-6">
      <Notice>
        {reason} Search for one above, or <Link href="/" className="text-oracle-cyan underline">open the dashboard</Link>.
      </Notice>
    </div>
  );
}

function Coin({ id, settings }: { id: string; settings: Settings }) {
  const [view, setView] = useState<ChartChoices>({
    history: settings.history_days,
    days: settings.forecast_days,
    examples: settings.show_examples,
    past: settings.show_past,
    log: false,
  });
  const money = `vs_currency=${settings.currency}`;
  const name = encodeURIComponent(id);
  const { data: info, error: infoError } = useApi<CoinInfo>(`/api/coins/${name}?${money}`, 60);
  const { data: history, error: historyError } = useApi<History>(`/api/history/${name}?${money}&days=${view.history}`, 60);
  const { data: made, error: forecastError } = useApi<ForecastView>(`/api/forecast/${name}?${money}`, 300);
  // Both replies name their currency. They are drawn together only when they agree.
  const forecast = made && (!history || made.currency === history.currency) ? made.forecast : undefined;
  const showPast = view.past && !!forecast?.tested;
  const { data: past } = useApi<PastForecast[]>(showPast ? `/api/forecast/${name}/past?${money}&horizon=7` : null);
  const { data: record } = useApi<TrackRecord>("/api/track-record", 3600);
  const title = info?.name ?? forecast?.name ?? id;
  // The same price as on the chart, when the chart has a live one.
  const live = history?.live && history.source === "Binance" && history.currency === info?.currency;
  const price = (live ? history.candles.at(-1)?.close : undefined) ?? info?.price;

  if (infoError?.status === 404 && !info) return <NoCoin reason={`CoinGecko does not know a coin called "${id}".`} />;

  return (
    <div className="mx-auto max-w-[1500px] space-y-4 p-4 sm:p-6">
      <title>{`${title} | Crypto Oracle`}</title>
      <Header id={id} title={title} info={info} price={price} ticker={info?.symbol ?? forecast?.ticker} />
      {infoError && !info && <Notice bad>{infoError.message}</Notice>}
      {forecast && (
        <HowToRead id="coin" title="How to read this page">
          <li>
            <b>The chart</b> shows past daily prices, then the forecast: the blue line is the middle, the darker band
            is where the price should be half the time, the lighter band 8 times out of 10. The bands widen because the
            future gets less certain. The thin lines are example paths, to show how bumpy a real path is.
          </li>
          <li>
            <b>Tomorrow</b> says whether a higher or a lower close is more likely, and how often calls like it were
            right. It is only a little better than a coin flip, so the app makes a call only when it was confident
            enough to beat one in tests.
          </li>
          <li>
            <b>Price in N days</b> lists the same bands as numbers. <b>Big moves</b> gives the chance of a large move
            either way. Both were measured to hold as often as they say.
          </li>
          <li>
            <b>Against the other coins</b> is the chance of doing better than the middle one of the 12 tested coins.
          </li>
        </HowToRead>
      )}

      {/* On a narrow screen: chart, forecast, then news. On a wide one the forecast stands beside the other two. */}
      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px] xl:grid-rows-[auto_1fr]">
        <div className="min-w-0">
          <Card>
            <PredictionPanel value={view} onChange={setView} hasForecast={!!forecast} hasPast={!!forecast?.tested} />
            <div className="mt-4">
              {history ? (
                <>
                  <CandlestickChart
                    history={history}
                    forecast={forecast}
                    days={view.days}
                    examples={view.examples}
                    past={showPast ? past : undefined}
                    log={view.log}
                  />
                  <div className="mt-3">
                    <ChartLegend examples={view.examples} past={showPast} hasForecast={!!forecast} />
                  </div>
                  {showPast && past?.length === 0 && (
                    <p className="mt-2 text-xs text-oracle-muted">There are no saved 7-day forecasts for this coin.</p>
                  )}
                  {showPast && !!past?.length && past.every((p) => p.held === null) && (
                    <p className="mt-2 text-xs text-oracle-muted">
                      The saved 7-day forecasts are drawn on the day they are about. None of those days has closed yet.
                    </p>
                  )}
                </>
              ) : historyError ? (
                <Notice bad>{historyError.message}</Notice>
              ) : (
                <LoadingSkeleton className="h-[460px]" />
              )}
            </div>
          </Card>
        </div>

        <div className="space-y-4 xl:col-start-2 xl:row-span-2 xl:row-start-1">
          {forecastError && !made && (
            <Notice bad={![404, 503].includes(forecastError.status)}>{forecastError.message}</Notice>
          )}
          {!made && !forecastError && [1, 2, 3].map((i) => <LoadingSkeleton key={i} className="h-52" />)}
          {made && !made.forecast.tested && (
            <Notice>
              {made.forecast.name} was not part of the accuracy test, so treat this forecast as less certain than those on
              the dashboard.
            </Notice>
          )}
          {forecast && made && (
            <>
              <OracleScore forecast={forecast} />
              <PredictionStats forecast={forecast} currency={made.currency} days={view.days} record={record} />
              <BigMovePanel forecast={forecast} record={record} />
              <StrengthPanel forecast={forecast} record={record} />
              <SignalBreakdown forecast={forecast} />
              <p className="px-1 text-xs leading-relaxed text-oracle-muted">
                A research tool, not financial advice. Made from prices up to the close of {formatDay(forecast.as_of)} (UTC).
              </p>
            </>
          )}
        </div>

        <div className="min-w-0 space-y-4">
          {forecast && made && <DayTable forecast={forecast} currency={made.currency} days={view.days} />}
          <NewsFeed coinId={id} ticker={info?.symbol ?? forecast?.ticker ?? id} hours={settings.news_hours} />
        </div>
      </div>
    </div>
  );
}

interface HeaderProps {
  id: string;
  title: string;
  ticker?: string;
  price?: number | null;
  info?: CoinInfo;
}

function Header({ id, title, ticker, price, info }: HeaderProps) {
  const { ids, toggle } = useWatchlist();
  const watched = ids.includes(id);

  return (
    <header className="flex flex-wrap items-center gap-x-5 gap-y-3">
      <div className="flex items-center gap-3">
        <CoinIcon src={info?.image} ticker={ticker ?? title} size={36} />
        <h1 className="font-display text-2xl">{title}</h1>
        <span className="font-mono text-sm text-oracle-muted">{ticker}</span>
        <button
          type="button"
          aria-pressed={watched}
          aria-label={watched ? `Remove ${title} from the watchlist` : `Add ${title} to the watchlist`}
          title={watched ? "Remove from the watchlist" : "Add to the watchlist"}
          className={`px-1 text-xl leading-none ${watched ? "text-oracle-amber" : "text-oracle-muted hover:text-oracle-text"}`}
          onClick={() => toggle(id)}
        >
          {watched ? "★" : "☆"}
        </button>
      </div>
      {info && price != null && (
        <div className="flex items-baseline gap-3">
          <span className="text-2xl font-semibold">{formatPrice(price, info.currency)}</span>
          {info.change_24h != null && (
            <span className={`text-sm ${info.change_24h >= 0 ? "text-oracle-up-text" : "text-oracle-down-text"}`}>
              {formatPct(info.change_24h)} in 24h
            </span>
          )}
        </div>
      )}
      {info && (
        <dl className="ml-auto flex gap-6 text-xs">
          {info.rank != null && <Fact label="Rank" value={`#${info.rank}`} />}
          {info.market_cap != null && <Fact label="Market cap" value={formatCompact(info.market_cap, info.currency)} />}
          {info.volume != null && <Fact label="24h volume" value={formatCompact(info.volume, info.currency)} />}
        </dl>
      )}
    </header>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <dt className="text-oracle-muted">{label}</dt>
      <dd className="font-mono text-oracle-soft">{value}</dd>
    </div>
  );
}

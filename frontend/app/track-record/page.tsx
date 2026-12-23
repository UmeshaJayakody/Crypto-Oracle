"use client";

import { useState } from "react";
import { Calibration } from "@/components/track/Calibration";
import { IntervalAxis, IntervalRow } from "@/components/track/IntervalRow";
import { TradeTests } from "@/components/track/TradeTests";
import { Card, Notice } from "@/components/ui/Card";
import { Choices } from "@/components/ui/Choices";
import { HowToRead } from "@/components/ui/HowToRead";
import { LoadingSkeleton } from "@/components/ui/LoadingSkeleton";
import { HORIZONS } from "@/lib/constants";
import type {
  BacktestReport,
  DirectionReport,
  Experiment,
  LiveBig,
  LiveLine,
  LiveRecord,
  TrackRecord,
} from "@/lib/engine-types";
import { formatDay, formatShare } from "@/lib/formatters";
import { useApi } from "@/lib/hooks/useApi";
import { dayCount } from "@/lib/wording";

export default function TrackRecordPage() {
  const { data, error } = useApi<TrackRecord>("/api/track-record", 300);

  return (
    <div className="mx-auto max-w-[1300px] space-y-4 p-4 sm:p-6">
      <div>
        <h1 className="font-display text-2xl">Track record</h1>
        <p className="mt-1 max-w-3xl text-sm leading-relaxed text-oracle-soft">
          How often the forecasts were right, measured on days the model had not seen. A coin flip is right 50% of the
          time. Nobody can predict crypto prices with high accuracy, and this page shows exactly how far this model
          gets.
        </p>
      </div>
      <HowToRead id="track-record" title="How to read this page">
        <li>
          <b>50% is a coin flip</b> for up-or-down and stronger-coin forecasts. A result counts as better than a coin
          flip only if its whole margin (the thin bar around each dot) is above 50%.
        </li>
        <li>
          <b>Most confident fifth</b> means the 1 in 5 forecasts the model was surest about. They are right more often,
          which is why the app only makes a call at those confidence levels.
        </li>
        <li>
          <b>Test on past data</b> replays 2020 to today: the model only ever learned from days before the ones it was
          tested on. <b>Live</b> counts forecasts saved by this app since you started it.
        </li>
        <li>
          <b>Price ranges and big moves</b> are judged differently: did the price stay inside as often as promised,
          and did a big move come as often as the chance said?
        </li>
      </HowToRead>
      {error && !data && <Notice bad>{error.message}</Notice>}
      {!data && !error && <LoadingSkeleton className="h-96" />}
      {data && !data.backtest && (
        <Notice>
          The accuracy test is running for the first time. It takes about 2 minutes, then the results appear here.
        </Notice>
      )}
      {data?.backtest && <Tiles report={data.backtest} />}
      {data && <Live live={data.live} />}
      {data?.backtest && <Backtest report={data.backtest} />}
      {data && data.experiments.length > 0 && <Experiments list={data.experiments} />}
    </div>
  );
}

function Tiles({ report }: { report: BacktestReport }) {
  const day = report.direction.find((r) => r.horizon === 1)!;
  const week = report.strength.find((r) => r.horizon === 7)!;
  const range = report.range.find((r) => r.horizon === 7)!;
  const big = report.big_moves.find((b) => b.horizon === 1);
  const [calm, rough] = [big?.buckets[0], big?.buckets.at(-1)];
  const tiles = [
    {
      value: formatShare(day.confident.accuracy),
      label: "Next day up or down",
      text: `for the most confident fifth of forecasts, ${formatShare(day.all.accuracy)} for all`,
    },
    {
      value: formatShare(week.confident.accuracy),
      label: "Stronger than other coins, 7 days",
      text: `for the most confident fifth of forecasts, ${formatShare(week.all.accuracy)} for all`,
    },
    {
      value: formatShare(range.held80),
      label: "80% price range held, 7 days",
      text: "the goal is 80%",
    },
    ...(calm && rough
      ? [
          {
            value: formatShare(rough.happened, 0),
            label: "Big move after a risky forecast",
            text: `of the riskiest fifth of days had a move over 5%, against ${formatShare(calm.happened, 0)} of the calmest fifth`,
          },
        ]
      : []),
  ];
  return (
    <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
      {tiles.map((t) => (
        <div key={t.label} className="glass-static px-5 py-4">
          <div className="text-xs text-oracle-muted">{t.label}</div>
          <div className="mt-1 text-3xl font-semibold">{t.value}</div>
          <div className="mt-1 text-xs text-oracle-muted">{t.text}</div>
        </div>
      ))}
    </div>
  );
}

// ---- live ------------------------------------------------------------------

function Live({ live }: { live: LiveRecord }) {
  const total = live.days_recorded + live.days_missed;
  return (
    <Card title="Live, since the app was started">
      <p className="mb-4 max-w-3xl text-sm leading-relaxed text-oracle-soft">
        Every forecast is saved before its result is known and can never be changed.{" "}
        {live.first_day ? (
          <>
            Saved on {live.days_recorded} of {dayCount(total)} since {formatDay(live.first_day)}. Days when this
            computer was off are counted as missed and never filled in later.
          </>
        ) : (
          "The first forecasts will be saved soon."
        )}
      </p>
      {live.first_day && (
        <div className="overflow-x-auto">
          <table className="w-full min-w-[760px] text-sm">
            <thead className="border-b border-white/[0.08] text-xs text-oracle-muted">
              <tr>
                <th scope="col" className="py-2 text-left font-normal">
                  Share that was right
                </th>
                {HORIZONS.map((h) => (
                  <th key={h} scope="col" className="py-2 pl-4 text-right font-normal">
                    {dayCount(h)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              <LiveRow name="Up or down calls" lines={[live.calls]} />
              <LiveRow name="Stronger than the middle coin" lines={live.strength} />
              <LiveRow name="80% price range held" lines={live.range} />
              <BigLiveRow lines={live.big_moves} />
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

/** Big moves: the average chance given next to how often one came. */
function BigLiveRow({ lines }: { lines: LiveBig[] }) {
  return (
    <tr className="border-b border-white/[0.05] align-top">
      <td className="py-2.5 text-oracle-soft">Big move came (chance given)</td>
      {HORIZONS.map((h) => {
        const line = lines.find((l) => l.horizon === h);
        if (!line)
          return (
            <td key={h} className="py-2.5 pl-4 text-right text-xs text-oracle-muted">
              not forecast
            </td>
          );
        if (line.settled + line.waiting === 0)
          return (
            <td key={h} className="py-2.5 pl-4 text-right text-xs text-oracle-muted">
              over ±{line.threshold_pct}%: starts with the next forecasts
            </td>
          );
        return (
          <td key={h} className="py-2.5 pl-4 text-right">
            <span className="block font-mono tabular-nums">
              {line.settled ? formatShare(line.happened / line.settled) : "–"}
              {line.settled > 0 && <span className="text-xs text-oracle-muted"> ({formatShare(line.said)})</span>}
            </span>
            <span className="block text-xs text-oracle-muted">
              over ±{line.threshold_pct}%, {line.settled > 0 && `${line.settled.toLocaleString("en-US")} finished, `}
              {line.waiting.toLocaleString("en-US")} waiting
            </span>
          </td>
        );
      })}
    </tr>
  );
}

function LiveRow({ name, lines }: { name: string; lines: LiveLine[] }) {
  return (
    <tr className="border-b border-white/[0.05] align-top">
      <td className="py-2.5 text-oracle-soft">{name}</td>
      {HORIZONS.map((h) => {
        const line = lines.find((l) => l.horizon === h);
        if (!line)
          return (
            <td key={h} className="py-2.5 pl-4 text-right text-xs text-oracle-muted">
              no calls
            </td>
          );
        return (
          <td key={h} className="py-2.5 pl-4 text-right">
            <span className="block font-mono tabular-nums">
              {line.settled ? formatShare(line.right / line.settled) : "–"}
            </span>
            <span className="block text-xs text-oracle-muted">
              {line.settled > 0 && `${line.settled.toLocaleString("en-US")} finished, `}
              {line.waiting.toLocaleString("en-US")} waiting
            </span>
            {line.margin && (
              <span className="block text-xs text-oracle-muted">
                margin {formatShare(line.margin.low)}–{formatShare(line.margin.high)}
              </span>
            )}
          </td>
        );
      })}
    </tr>
  );
}

// ---- test on past data -----------------------------------------------------

type Target = "up" | "beat";
const SCALE = { from: 0.4, to: 0.65 };
const TICKS = [0.4, 0.5, 0.6];

function Backtest({ report }: { report: BacktestReport }) {
  const [target, setTarget] = useState<Target>("up");
  const [horizon, setHorizon] = useState<number>(1);
  const list = target === "up" ? report.direction : report.strength;
  const chosen = list.find((r) => r.horizon === horizon)!;

  return (
    <>
      <div className="flex flex-wrap items-baseline justify-between gap-2 pt-2">
        <h2 className="font-display text-xl">Test on past data</h2>
        <p className="text-xs text-oracle-muted">
          {formatDay(report.first_day)} to {formatDay(report.last_day)}, {report.coins.length} coins, model{" "}
          {report.model}
        </p>
      </div>

      <div className="grid gap-4 xl:grid-cols-2">
        <Card title="Up or down">
          <Forest list={report.direction} old />
        </Card>
        <div className="space-y-4">
          <Card title="Stronger than the middle coin">
            <Forest list={report.strength} />
            {report.strength_coins > report.coins.length && (
              <p className="mt-3 text-xs leading-relaxed text-oracle-muted">
                For 1 to 7 days the model learns from {report.strength_coins} coins, including ones that later
                collapsed or were delisted, and is scored on the {report.coins.length} tested coins. That tested better
                than learning from the {report.coins.length} alone.
              </p>
            )}
          </Card>
          <RangeHeld report={report} />
        </div>
      </div>
      {report.big_moves.length > 0 && <BigMoves report={report} />}
      <TradeTests report={report} />

      <div className="flex flex-wrap items-center gap-x-6 gap-y-3 pt-2">
        <Choices<Target>
          label="Details for"
          options={[
            { value: "up", label: "Up or down" },
            { value: "beat", label: "Stronger than the middle coin" },
          ]}
          value={target}
          onChange={setTarget}
        />
        <Choices
          label="Over"
          options={HORIZONS.map((h) => ({
            value: h as number,
            label: `${h}d`,
          }))}
          value={horizon}
          onChange={setHorizon}
        />
      </div>

      <div className="grid gap-4 xl:grid-cols-2">
        <Card title="Is the chance honest?">
          <Calibration buckets={chosen.buckets} />
        </Card>
        <div className="space-y-4">
          <Card title="Year by year">
            {chosen.years.map((y) => (
              <IntervalRow
                key={y.year}
                label={String(y.year)}
                value={y.accuracy}
                line={0.5}
                {...SCALE}
                note={`${y.count.toLocaleString("en-US")} forecasts`}
              />
            ))}
            <IntervalAxis {...SCALE} ticks={TICKS} lineName="Dashed: coin flip" />
            <p className="mt-3 text-xs leading-relaxed text-oracle-muted">
              All forecasts, not only the confident ones. A model that only worked in one lucky year would show it here.
            </p>
          </Card>
          <Card title="How this was measured">
            <ul className="list-disc space-y-1.5 pl-5 text-sm leading-relaxed text-oracle-soft">
              <li>
                The model learned only from days before each test day, then the test moved on 60 days and it learned
                again.
              </li>
              <li>The margin is a 95% interval. It allows for coins moving together and for overlapping days.</li>
              <li>A result counts as better than a coin flip only if its whole margin is above 50%.</li>
              <li>
                All {report.coins.length} coins still exist today. Coins that died are not in the test, which can
                flatter it.
              </li>
              <li>
                These right-or-wrong rates leave out trading fees, and an edge of 2 to 4 points can disappear in
                them. The trade plan test above includes fees, slippage and funding.
              </li>
            </ul>
          </Card>
        </div>
      </div>
    </>
  );
}

function BigMoves({ report }: { report: BacktestReport }) {
  return (
    <div className="grid gap-4 xl:grid-cols-2">
      {report.big_moves.map((b) => (
        <Card key={b.horizon} title={`Big moves: over ±${b.threshold_pct}% in ${dayCount(b.horizon)}`}>
          <Calibration buckets={b.buckets} group="a fifth" />
          <p className="mt-3 text-xs leading-relaxed text-oracle-muted">
            A big move came after{" "}
            {formatShare(b.happened)} of all {b.count.toLocaleString("en-US")} test days. The chance{" "}
            {b.gain.low > 0
              ? "did clearly better than each coin's usual rate, so it is shown on the coin pages."
              : "did not do clearly better than each coin's usual rate."}
          </p>
        </Card>
      ))}
    </div>
  );
}

function RangeHeld({ report }: { report: BacktestReport }) {
  return (
    <Card title="How often the 80% price range held">
      {report.range.map((r) => (
        <IntervalRow
          key={r.horizon}
          label={dayCount(r.horizon)}
          value={r.held80}
          from={0.6}
          to={1}
          line={0.8}
          tone="strong"
          dots={r.years.map((y) => ({
            value: y.held80,
            title: `${y.year}: ${formatShare(y.held80)}`,
          }))}
          note={`years ${formatShare(r.worst_year, 0)}–${formatShare(r.best_year, 0)}`}
        />
      ))}
      <IntervalAxis from={0.6} to={1} ticks={[0.6, 0.7, 0.8, 0.9, 1]} lineName="Dashed: the goal" />
      <p className="mt-3 text-xs leading-relaxed text-oracle-muted">
        The big dot is all years together, small dots are single years. Up to 14 days the range holds steadily. At 30
        days single years differ much more, so the chart draws those days lighter.
      </p>
    </Card>
  );
}

const OLD_NAMES: Record<string, string> = {
  "Old app: recent trend continues": "Old app, trend",
  "Old app: Fear & Greed": "Old app, Fear & Greed",
};

function Forest({ list, old = false }: { list: DirectionReport[]; old?: boolean }) {
  return (
    <>
      {list.map((r) => (
        <div key={r.horizon} className="mb-3">
          <h3 className="text-xs text-oracle-muted">{dayCount(r.horizon)}</h3>
          <IntervalRow
            label="Most confident fifth"
            value={r.confident.accuracy}
            low={r.confident.low}
            high={r.confident.high}
            line={0.5}
            tone="strong"
            {...SCALE}
          />
          <IntervalRow
            label="All forecasts"
            value={r.all.accuracy}
            low={r.all.low}
            high={r.all.high}
            line={0.5}
            {...SCALE}
          />
          {old &&
            r.old_app.map((o) => (
              <IntervalRow
                key={o.name}
                label={OLD_NAMES[o.name] ?? o.name}
                value={o.score.accuracy}
                low={o.score.low}
                high={o.score.high}
                line={0.5}
                tone="old"
                {...SCALE}
              />
            ))}
        </div>
      ))}
      <IntervalAxis {...SCALE} ticks={TICKS} lineName="Dashed: coin flip" />
    </>
  );
}

// ---- experiments -----------------------------------------------------------

const TARGET_WORDS: Record<string, string> = {
  up: "Up or down",
  beat: "Stronger coin",
  range: "Price range",
  big: "Big move",
};

function Experiments({ list }: { list: Experiment[] }) {
  return (
    <Card title="Ideas tested">
      <p className="mb-4 max-w-3xl text-sm leading-relaxed text-oracle-soft">
        A new idea joins the model only if it beats the current one on the same test days, by more than its margin of
        error. Failures stay on this list too. When an idea passes for only one forecast out of many, that can be luck,
        so the note says whether the model uses it.
      </p>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[820px] text-sm">
          <thead className="border-b border-white/[0.08] text-left text-xs text-oracle-muted">
            <tr>
              <th scope="col" className="py-2 font-normal">
                Idea
              </th>
              <th scope="col" className="px-3 py-2 font-normal">
                Forecast
              </th>
              <th scope="col" className="px-3 py-2 text-right font-normal">
                Accuracy before
              </th>
              <th scope="col" className="px-3 py-2 text-right font-normal">
                Accuracy after
              </th>
              <th scope="col" className="px-3 py-2 text-right font-normal">
                Error saved (95% margin)
              </th>
              <th scope="col" className="py-2 pl-3 font-normal">
                Result
              </th>
            </tr>
          </thead>
          <tbody>
            {list.map((e, i) => {
              // Each idea is tested at several horizons: its name and note are shown once.
              const first = i === 0 || list[i - 1].name !== e.name;
              return (
                <tr
                  key={`${e.run_at}-${i}`}
                  className={`align-top ${first && i > 0 ? "border-t border-white/[0.08]" : ""}`}
                >
                  <td className="py-2">
                    {first && (
                      <>
                        {e.name}
                        {e.note && <span className="block max-w-md text-xs text-oracle-muted">{e.note}</span>}
                      </>
                    )}
                  </td>
                  <td className="px-3 py-2 whitespace-nowrap text-oracle-soft">
                    {TARGET_WORDS[e.target] ?? e.target}, {dayCount(e.horizon)}
                  </td>
                  <td className="px-3 py-2 text-right font-mono tabular-nums">{formatShare(e.base_accuracy)}</td>
                  <td className="px-3 py-2 text-right font-mono tabular-nums">{formatShare(e.new_accuracy)}</td>
                  <td className="px-3 py-2 text-right font-mono text-xs whitespace-nowrap text-oracle-soft tabular-nums">
                    {(e.gain * 1000).toFixed(2)} ({(e.gain_low * 1000).toFixed(2)} to {(e.gain_high * 1000).toFixed(2)})
                  </td>
                  <td
                    className={`py-2 pl-3 whitespace-nowrap ${e.passed ? "text-oracle-up-text" : "text-oracle-muted"}`}
                  >
                    {e.passed ? "✓ Passed" : "✕ Failed"}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="mt-3 text-xs text-oracle-muted">
        Error is in thousandths: of log loss for up-or-down and stronger-coin forecasts, of the range penalty for price
        ranges. Higher savings are better. For price ranges, accuracy is how often the 80% range held. For big moves it
        is the ranking score: how often a day with a big move had a higher chance than a day without one (50% is no
        skill).
      </p>
    </Card>
  );
}

/** Two small drawing plugins for Lightweight Charts: a filled band and a row of past ranges. */
import {
  customSeriesDefaultOptions,
  type CustomData,
  type CustomSeriesOptions,
  type ICustomSeriesPaneRenderer,
  type ICustomSeriesPaneView,
  type PaneRendererCustomData,
  type PriceToCoordinateConverter,
  type Time,
  type WhitespaceData,
} from "lightweight-charts";

type Target = Parameters<ICustomSeriesPaneRenderer["draw"]>[0];

export interface BandPoint extends CustomData<Time> {
  low: number;
  high: number;
  /** Days where the range held less steadily in tests are drawn lighter. */
  faint: boolean;
}

export interface BandOptions extends CustomSeriesOptions {
  fill: string;
  faintFill: string;
}

/** Fills the area between `low` and `high`. */
export class BandSeries implements ICustomSeriesPaneView<Time, BandPoint, BandOptions> {
  private data: PaneRendererCustomData<Time, BandPoint> | null = null;
  private options: BandOptions | null = null;

  renderer(): ICustomSeriesPaneRenderer {
    return { draw: (target, toY) => this.draw(target, toY) };
  }

  update(data: PaneRendererCustomData<Time, BandPoint>, options: BandOptions) {
    this.data = data;
    this.options = options;
  }

  priceValueBuilder(p: BandPoint) {
    return [p.low, p.high, (p.low + p.high) / 2];
  }

  isWhitespace(p: BandPoint | WhitespaceData<Time>): p is WhitespaceData<Time> {
    return (p as Partial<BandPoint>).low === undefined;
  }

  defaultOptions(): BandOptions {
    return { ...customSeriesDefaultOptions, fill: "transparent", faintFill: "transparent" };
  }

  private draw(target: Target, toY: PriceToCoordinateConverter) {
    const { data, options } = this;
    if (!data || !options || data.bars.length < 2) return;
    target.useBitmapCoordinateSpace(({ context, horizontalPixelRatio: rx, verticalPixelRatio: ry }) => {
      const points = data.bars.map((b) => ({
        x: b.x * rx,
        low: (toY(b.originalData.low) ?? 0) * ry,
        high: (toY(b.originalData.high) ?? 0) * ry,
        faint: b.originalData.faint,
      }));
      const firstFaint = points.findIndex((p) => p.faint);
      const split = firstFaint < 0 ? points.length : firstFaint;
      const fill = (part: typeof points, color: string) => {
        if (part.length < 2) return;
        context.beginPath();
        part.forEach((p, i) => (i ? context.lineTo(p.x, p.high) : context.moveTo(p.x, p.high)));
        [...part].reverse().forEach((p) => context.lineTo(p.x, p.low));
        context.closePath();
        context.fillStyle = color;
        context.fill();
      };
      fill(points.slice(0, split), options.fill);
      fill(points.slice(Math.max(split - 1, 0)), options.faintFill);
    });
  }
}

export interface PastPoint extends CustomData<Time> {
  low: number;
  high: number;
  /** Whether the price closed inside the range; null while the day has not closed. */
  held: boolean | null;
}

export interface PastOptions extends CustomSeriesOptions {
  heldColor: string;
  missedColor: string;
}

/** One upright line per earlier forecast, from the low to the high end of its range. */
export class PastRangeSeries implements ICustomSeriesPaneView<Time, PastPoint, PastOptions> {
  private data: PaneRendererCustomData<Time, PastPoint> | null = null;
  private options: PastOptions | null = null;

  renderer(): ICustomSeriesPaneRenderer {
    return { draw: (target, toY) => this.draw(target, toY) };
  }

  update(data: PaneRendererCustomData<Time, PastPoint>, options: PastOptions) {
    this.data = data;
    this.options = options;
  }

  priceValueBuilder(p: PastPoint) {
    return [p.low, p.high, (p.low + p.high) / 2];
  }

  isWhitespace(p: PastPoint | WhitespaceData<Time>): p is WhitespaceData<Time> {
    return (p as Partial<PastPoint>).low === undefined;
  }

  defaultOptions(): PastOptions {
    return { ...customSeriesDefaultOptions, heldColor: "transparent", missedColor: "transparent" };
  }

  private draw(target: Target, toY: PriceToCoordinateConverter) {
    const { data, options } = this;
    if (!data || !options) return;
    target.useBitmapCoordinateSpace(({ context, horizontalPixelRatio: rx, verticalPixelRatio: ry }) => {
      const cap = Math.max(2, data.barSpacing * 0.3) * rx;
      context.lineWidth = Math.max(1, Math.round(1.5 * rx));
      for (const bar of data.bars) {
        const { low, high, held } = bar.originalData;
        const x = bar.x * rx;
        const [top, bottom] = [(toY(high) ?? 0) * ry, (toY(low) ?? 0) * ry];
        context.strokeStyle = held === false ? options.missedColor : options.heldColor;
        // A missed range is dashed too, so the two kinds differ without colour.
        context.setLineDash(held === false ? [4 * ry, 3 * ry] : []);
        context.beginPath();
        context.moveTo(x, top);
        context.lineTo(x, bottom);
        context.stroke();
        context.setLineDash([]);
        context.beginPath();
        context.moveTo(x - cap, top);
        context.lineTo(x + cap, top);
        context.moveTo(x - cap, bottom);
        context.lineTo(x + cap, bottom);
        context.stroke();
      }
    });
  }
}

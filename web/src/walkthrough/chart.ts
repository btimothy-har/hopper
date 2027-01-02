import { numberIn, readTable, type TableData } from "./table";

/** More colours than these cannot be told apart. The others are in the numbers. */
const MOST_SERIES = 5;

export interface Series {
  name: string;
  column: number;
}

export interface ChartData {
  series: Series[];
  /** The values along the side, from the lowest to the highest. */
  ticks: number[];
}

/** Whole steps of 1, 2 or 5 that take in both ends. */
export function ticksFor(low: number, high: number): number[] {
  const rough = (high - low || 1) / 4;
  const ten = 10 ** Math.floor(Math.log10(rough));
  const times = [1, 2, 5, 10].find((one) => one * ten >= rough) ?? 10;
  const step = times * ten;
  const first = Math.floor(low / step);
  const last = Math.ceil(high / step);
  // By division where a step is below 1, or 0.1 three times is not 0.3.
  const at = (index: number) => (ten < 1 ? (index * times) / Math.round(1 / ten) : index * step);
  return Array.from({ length: last - first + 1 }, (_, index) => at(first + index));
}

/**
 * Reads what a chart draws from its table, or nothing where there is no number in it. All versions share one scale, or
 * the switch between them would lie.
 */
export function chartOf(table: TableData, versions: string[]): ChartData | null {
  const series = table.head
    .map((name, column) => ({ name, column }))
    .filter(({ column }) => column > 0 && table.rows.some((row) => numberIn(row[column]) !== null))
    .slice(0, MOST_SERIES);
  if (series.length === 0) return null;
  const values = versions
    .flatMap((text) => readTable(text).rows)
    .flatMap((row) => series.map(({ column }) => numberIn(row[column]) ?? 0));
  return { series, ticks: ticksFor(Math.min(0, ...values), Math.max(0, ...values)) };
}

/** A value beside the chart, in few letters. */
export const shortNumber = (value: number): string =>
  Math.abs(value) >= 10_000
    ? `${Number((value / 1000).toFixed(1))}k`
    : `${Number(value.toFixed(3))}`;

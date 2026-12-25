import type { Basket } from "../types/Basket";
import type { Index } from "../types/Index";
import type { Security } from "../types/Security";

/** One ticker held by the basket, the index, or both. */
export interface CompositionRow {
  ticker: string;
  name: string;
  sector: string;
  basketWeight: number;
  indexWeight: number;
  /** basketWeight − indexWeight. */
  activeWeight: number;
}

export type SortColumn = keyof CompositionRow;

export interface Sort {
  column: SortColumn;
  descending: boolean;
}

/**
 * Joins a basket with its index (and the universe, for names and sectors), one row per ticker
 * in either. A ticker missing from one side counts as weight 0 there.
 */
export function compositionRows(
  basket: Basket,
  index: Index,
  securities: readonly Security[],
): CompositionRow[] {
  const basketWeights = new Map(basket.positions.map((p) => [p.ticker, p.weight]));
  const indexWeights = new Map(index.constituents.map((c) => [c.ticker, c.weight]));
  const byTicker = new Map(securities.map((s) => [s.ticker, s]));
  const tickers = new Set([...indexWeights.keys(), ...basketWeights.keys()]);
  return [...tickers].map((ticker) => {
    const basketWeight = basketWeights.get(ticker) ?? 0;
    const indexWeight = indexWeights.get(ticker) ?? 0;
    const security = byTicker.get(ticker);
    return {
      ticker,
      name: security?.name ?? ticker,
      sector: security?.sector ?? "Unknown",
      basketWeight,
      indexWeight,
      activeWeight: basketWeight - indexWeight,
    };
  });
}

/** A sorted copy; ties broken by ticker so the order is stable. */
export function sortRows(rows: readonly CompositionRow[], sort: Sort): CompositionRow[] {
  const direction = sort.descending ? -1 : 1;
  return [...rows].sort((a, b) => {
    const x = a[sort.column];
    const y = b[sort.column];
    const order =
      typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y));
    return order !== 0 ? direction * order : a.ticker.localeCompare(b.ticker);
  });
}

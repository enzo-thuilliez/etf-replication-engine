import { useMemo, useState } from "react";
import { Bar, BarChart, CartesianGrid, Legend, Tooltip, XAxis, YAxis } from "recharts";
import type { Basket } from "../types/Basket";
import type { Index } from "../types/Index";
import type { Security } from "../types/Security";
import { compositionRows, sortRows, type Sort, type SortColumn } from "./composition";
import { formatActiveWeight, formatWeight } from "./format";

export interface BasketCompositionProps {
  basket: Basket;
  index: Index;
  securities: readonly Security[];
}

const COLUMNS: { id: SortColumn; label: string; numeric: boolean }[] = [
  { id: "ticker", label: "Ticker", numeric: false },
  { id: "sector", label: "Sector", numeric: false },
  { id: "basketWeight", label: "Basket", numeric: true },
  { id: "indexWeight", label: "Index", numeric: true },
  { id: "activeWeight", label: "Active", numeric: true },
];

const CHART_WIDTH = 900;
const CHART_HEIGHT = 320;

/** A basket against its index: what it holds, what it misses, and by how much. */
export function BasketComposition({ basket, index, securities }: BasketCompositionProps) {
  const [sort, setSort] = useState<Sort>({ column: "indexWeight", descending: true });
  const rows = useMemo(
    () => sortRows(compositionRows(basket, index, securities), sort),
    [basket, index, securities, sort],
  );

  function toggle(column: SortColumn, numeric: boolean) {
    // A new column starts with the largest values first for numbers, A→Z for text.
    setSort((previous) =>
      previous.column === column
        ? { column, descending: !previous.descending }
        : { column, descending: numeric },
    );
  }

  return (
    <section aria-labelledby="composition-title">
      <h2 id="composition-title">Basket vs {index.name}</h2>
      <p>
        {basket.positions.length} positions; index has {index.constituents.length} constituents.
      </p>
      <BarChart
        width={CHART_WIDTH}
        height={CHART_HEIGHT}
        data={rows.map((row) => ({
          ticker: row.ticker,
          basket: row.basketWeight * 100,
          index: row.indexWeight * 100,
        }))}
        accessibilityLayer
      >
        <CartesianGrid strokeDasharray="3 3" />
        <XAxis dataKey="ticker" interval={0} angle={-45} textAnchor="end" height={60} />
        <YAxis unit="%" />
        <Tooltip formatter={(value) => `${Number(value).toFixed(2)}%`} />
        <Legend />
        <Bar dataKey="index" name="Index" fill="#9ca3af" />
        <Bar dataKey="basket" name="Basket" fill="#2563eb" />
      </BarChart>
      <table>
        <thead>
          <tr>
            {COLUMNS.map(({ id, label, numeric }) => (
              <th
                key={id}
                scope="col"
                aria-sort={
                  sort.column !== id ? "none" : sort.descending ? "descending" : "ascending"
                }
              >
                <button type="button" onClick={() => toggle(id, numeric)}>
                  {label}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.ticker}>
              <th scope="row" title={row.name}>
                {row.ticker}
              </th>
              <td>{row.sector}</td>
              <td>{formatWeight(row.basketWeight)}</td>
              <td>{formatWeight(row.indexWeight)}</td>
              <td>{formatActiveWeight(row.activeWeight)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

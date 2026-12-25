import { useMemo, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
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

/** Width before the container is measured (and in tests, where nothing is). */
const INITIAL_WIDTH = 900;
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
      <ResponsiveContainer
        width="100%"
        height={CHART_HEIGHT}
        initialDimension={{ width: INITIAL_WIDTH, height: CHART_HEIGHT }}
      >
        <BarChart
          barGap={2}
          data={rows.map((row) => ({
            ticker: row.ticker,
            basket: row.basketWeight * 100,
            index: row.indexWeight * 100,
          }))}
          accessibilityLayer
        >
          <CartesianGrid vertical={false} stroke="var(--grid)" />
          <XAxis dataKey="ticker" interval={0} angle={-45} textAnchor="end" height={60} />
          <YAxis unit="%" />
          <Tooltip formatter={(value) => `${Number(value).toFixed(2)}%`} />
          <Legend />
          <Bar dataKey="index" name="Index" fill="var(--series-2)" radius={[4, 4, 0, 0]} />
          <Bar dataKey="basket" name="Basket" fill="var(--series-1)" radius={[4, 4, 0, 0]} />
        </BarChart>
      </ResponsiveContainer>
      <table>
        <thead>
          <tr>
            {COLUMNS.map(({ id, label, numeric }) => (
              <th
                key={id}
                scope="col"
                className={numeric ? "num" : undefined}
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
              <td className="num">{formatWeight(row.basketWeight)}</td>
              <td className="num">{formatWeight(row.indexWeight)}</td>
              <td className="num">{formatActiveWeight(row.activeWeight)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

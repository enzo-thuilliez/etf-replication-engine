import { useEffect, useState, type FormEvent } from "react";
import { Bar, BarChart, CartesianGrid, Cell, ReferenceLine, Tooltip, XAxis, YAxis } from "recharts";
import { api as defaultClient, describeError, type ApiClient, type ApiError } from "../api/client";
import type { Basket } from "../types/Basket";
import type { TrackingErrorReport } from "../types/TrackingErrorReport";
import { formatActiveWeight, formatBps } from "./format";

export interface TrackingErrorPanelProps {
  indexId: string;
  basket: Basket;
  /** Trading days of return history: the longest window the engine accepts. */
  historyDays?: number;
  client?: ApiClient;
}

/** The engine rejects a window shorter than 2 days (docs/SPECS.md §2). */
export const MIN_LOOKBACK_DAYS = 2;

type State =
  | { status: "loading" }
  | { status: "ready"; report: TrackingErrorReport }
  | { status: "failed"; error: ApiError };

const CHART_WIDTH = 640;
const ROW_HEIGHT = 28;
const POSITIVE = "#2563eb";
const NEGATIVE = "#dc2626";

/**
 * A basket's tracking error against its index, and why: the volatilities behind it and the
 * active weight by sector. Every number shown is the API's own; the browser only formats them.
 */
export function TrackingErrorPanel({
  indexId,
  basket,
  historyDays,
  client = defaultClient,
}: TrackingErrorPanelProps) {
  // `undefined` = the full history (the engine's default).
  const [lookbackDays, setLookbackDays] = useState<number | undefined>(undefined);
  const [draft, setDraft] = useState("");
  const [state, setState] = useState<State>({ status: "loading" });

  useEffect(() => {
    let current = true;
    setState({ status: "loading" });
    client
      .computeTrackingError({
        index_id: indexId,
        basket,
        ...(lookbackDays === undefined ? {} : { lookback_days: lookbackDays }),
      })
      .then((result) => {
        // A newer request (another basket or window) supersedes this one.
        if (!current) return;
        setState(
          result.ok
            ? { status: "ready", report: result.value }
            : { status: "failed", error: result.error },
        );
      });
    return () => {
      current = false;
    };
  }, [client, indexId, basket, lookbackDays]);

  function apply(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = draft.trim();
    setLookbackDays(value === "" ? undefined : Number(value));
  }

  return (
    <section aria-labelledby="tracking-error-title" aria-busy={state.status === "loading"}>
      <h2 id="tracking-error-title">Tracking error</h2>
      <form onSubmit={apply}>
        <label>
          Lookback (trading days)
          <input
            type="number"
            min={MIN_LOOKBACK_DAYS}
            max={historyDays}
            step={1}
            placeholder={
              historyDays === undefined ? "Full history" : `Full history (${historyDays} days)`
            }
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
          />
        </label>
        <button type="submit">Apply</button>
      </form>
      {state.status === "loading" && <p>Computing tracking error…</p>}
      {state.status === "failed" && <p role="alert">{describeError(state.error)}</p>}
      {state.status === "ready" && <Report report={state.report} />}
    </section>
  );
}

function Report({ report }: { report: TrackingErrorReport }) {
  // Sorting only orders the API's values; it computes none.
  const sectors = Object.entries(report.active_weight_by_sector)
    .map(([sector, activeWeight]) => ({ sector, activeWeight }))
    .sort((a, b) => b.activeWeight - a.activeWeight || a.sector.localeCompare(b.sector));

  return (
    <>
      <dl>
        <dt>Tracking error (annualized)</dt>
        <dd>{formatBps(report.tracking_error_bps)}</dd>
        <dt>Basket volatility</dt>
        <dd>{formatBps(report.basket_volatility_bps)}</dd>
        <dt>Index volatility</dt>
        <dd>{formatBps(report.index_volatility_bps)}</dd>
      </dl>
      <h3>Active weight by sector</h3>
      <BarChart
        layout="vertical"
        width={CHART_WIDTH}
        height={Math.max(sectors.length, 1) * ROW_HEIGHT + 40}
        data={sectors}
        margin={{ left: 160 }}
        accessibilityLayer
      >
        <CartesianGrid strokeDasharray="3 3" horizontal={false} />
        <XAxis type="number" tickFormatter={formatActiveWeight} />
        <YAxis type="category" dataKey="sector" width={150} interval={0} />
        <Tooltip formatter={(value) => formatActiveWeight(Number(value))} />
        <ReferenceLine x={0} stroke="#374151" />
        <Bar dataKey="activeWeight" name="Active weight">
          {sectors.map(({ sector, activeWeight }) => (
            <Cell key={sector} fill={activeWeight >= 0 ? POSITIVE : NEGATIVE} />
          ))}
        </Bar>
      </BarChart>
      <table>
        <caption>Active weight by sector (basket − index)</caption>
        <thead>
          <tr>
            <th scope="col">Sector</th>
            <th scope="col">Active weight</th>
          </tr>
        </thead>
        <tbody>
          {sectors.map(({ sector, activeWeight }) => (
            <tr key={sector}>
              <th scope="row">{sector}</th>
              <td>{formatActiveWeight(activeWeight)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

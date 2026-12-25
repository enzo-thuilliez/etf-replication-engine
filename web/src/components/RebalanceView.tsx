import type { RebalanceResult } from "../types/RebalanceResult";
import { formatBps, formatWeight } from "./format";

/** What it takes to go from the current basket to a target: trades, turnover, cost. */
export function RebalanceView({ result }: { result: RebalanceResult }) {
  return (
    <section aria-labelledby="rebalance-title">
      <h2 id="rebalance-title">Rebalance from the current basket</h2>
      <dl>
        <dt>Turnover</dt>
        <dd>{formatWeight(result.turnover)}</dd>
        <dt>Estimated cost</dt>
        <dd>{formatBps(result.total_cost_bps)}</dd>
      </dl>
      {result.trades.length === 0 ? (
        <p>No trade needed: the current basket already matches the proposal.</p>
      ) : (
        <table>
          <caption>Trades ({result.trades.length})</caption>
          <thead>
            <tr>
              <th scope="col">Ticker</th>
              <th scope="col">Direction</th>
              <th scope="col" className="num">
                Size
              </th>
            </tr>
          </thead>
          <tbody>
            {result.trades.map((trade) => (
              <tr key={trade.ticker}>
                <th scope="row">{trade.ticker}</th>
                <td>{trade.direction === "buy" ? "Buy" : "Sell"}</td>
                <td className="num">{formatWeight(trade.delta_weight)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}

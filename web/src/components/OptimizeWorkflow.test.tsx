import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockClient } from "../test/mockClient";
import type { OptimizeResult } from "../types/OptimizeResult";
import type { RebalanceResult } from "../types/RebalanceResult";
import type { TrackingErrorReport } from "../types/TrackingErrorReport";
import { index, securities } from "./fixtures";
import { OptimizeWorkflow } from "./OptimizeWorkflow";

const proposal: OptimizeResult = {
  feasible: true,
  basket: {
    positions: [
      { ticker: "AAPL", weight: 0.5 },
      { ticker: "MSFT", weight: 0.5 },
    ],
  },
  expected_tracking_error_bps: 412.34,
  infeasible_reason: null,
};

const report: TrackingErrorReport = {
  tracking_error_bps: 412.34,
  basket_volatility_bps: 1900,
  index_volatility_bps: 1800,
  active_weight_by_sector: { Energy: -0.2, "Information Technology": 0.2 },
};

const rebalance: RebalanceResult = {
  trades: [
    { ticker: "MSFT", direction: "buy", delta_weight: 0.5 },
    { ticker: "XOM", direction: "sell", delta_weight: 0.5 },
  ],
  total_cost_bps: 5,
  turnover: 0.5,
};

function feasibleClient() {
  return mockClient({
    optimizeBasket: async () => ({ ok: true, value: proposal }),
    computeTrackingError: async () => ({ ok: true, value: report }),
    simulateRebalance: async () => ({ ok: true, value: rebalance }),
  });
}

async function fill(label: string, value: string) {
  const user = userEvent.setup();
  const field = screen.getByLabelText(label);
  await user.clear(field);
  if (value !== "") await user.type(field, value);
}

describe("OptimizeWorkflow", () => {
  it("optimizes, then shows the proposal, its tracking error and the rebalance cost", async () => {
    const user = userEvent.setup();
    const client = feasibleClient();
    render(<OptimizeWorkflow index={index} securities={securities} client={client} />);

    await fill("Max weight (%)", "50");
    await fill("Max positions", "2");
    await fill("Transaction cost (bps)", "10");
    await fill("Current basket (optional, one “TICKER weight%” per line)", "AAPL 50\nXOM 50");
    await user.click(screen.getByRole("button", { name: "Optimize" }));

    expect(await screen.findByText(/expected tracking error 412.3 bps/)).toBeInTheDocument();
    const current = {
      positions: [
        { ticker: "AAPL", weight: 0.5 },
        { ticker: "XOM", weight: 0.5 },
      ],
    };
    const constraints = {
      min_weight: 0,
      max_weight: 0.5,
      max_positions: 2,
      transaction_cost_bps: 10,
    };
    expect(client.optimizeBasket).toHaveBeenCalledWith({
      index_id: "test_index",
      constraints,
      current_basket: current,
    });
    expect(client.simulateRebalance).toHaveBeenCalledWith({
      current_basket: current,
      target_basket: proposal.basket,
      constraints,
    });

    expect(screen.getByRole("heading", { name: "Basket vs Test Index" })).toBeInTheDocument();
    expect(screen.getByLabelText("Lookback (trading days)")).toHaveAttribute("max", "252");
    expect(await screen.findByText("1900.0 bps")).toBeInTheDocument();
    const rebalanceSection = screen.getByRole("region", {
      name: "Rebalance from the current basket",
    });
    expect(within(rebalanceSection).getByText("50.00%", { selector: "dd" })).toBeInTheDocument();
    expect(within(rebalanceSection).getByText("5.0 bps")).toBeInTheDocument();
    const trades = within(rebalanceSection)
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.textContent);
    expect(trades).toEqual(["MSFTBuy50.00%", "XOMSell50.00%"]);
  });

  it("skips the rebalance without a current basket", async () => {
    const user = userEvent.setup();
    const client = feasibleClient();
    render(<OptimizeWorkflow index={index} securities={securities} client={client} />);

    await user.click(screen.getByRole("button", { name: "Optimize" }));

    expect(await screen.findByText(/Enter a current basket/)).toBeInTheDocument();
    expect(client.optimizeBasket).toHaveBeenCalledWith({
      index_id: "test_index",
      constraints: { min_weight: 0, max_weight: 1, max_positions: null, transaction_cost_bps: 0 },
    });
    expect(client.simulateRebalance).not.toHaveBeenCalled();
  });

  it("shows the engine's reason for an infeasible proposal", async () => {
    const user = userEvent.setup();
    const reason = "max_weight=0.01 × 30 securities = 0.3 < 1: the basket cannot be fully invested";
    const client = mockClient({
      optimizeBasket: async () => ({
        ok: true,
        value: {
          feasible: false,
          basket: null,
          expected_tracking_error_bps: null,
          infeasible_reason: reason,
        },
      }),
    });
    render(<OptimizeWorkflow index={index} securities={securities} client={client} />);

    await fill("Max weight (%)", "1");
    await user.click(screen.getByRole("button", { name: "Optimize" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(`Infeasible: ${reason}`);
    expect(screen.queryByRole("heading", { name: /Basket vs/ })).not.toBeInTheDocument();
  });

  it("shows an engine error as returned", async () => {
    const user = userEvent.setup();
    const client = mockClient({
      optimizeBasket: async () => ({
        ok: false,
        error: { type: "tool", status: 422, error: { kind: "unknown_ticker", ticker: "ZZZZ" } },
      }),
    });
    render(<OptimizeWorkflow index={index} securities={securities} client={client} />);

    await fill("Current basket (optional, one “TICKER weight%” per line)", "ZZZZ 100");
    await user.click(screen.getByRole("button", { name: "Optimize" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Unknown ticker: ZZZZ");
  });

  it("catches an invalid input before calling the engine", async () => {
    const user = userEvent.setup();
    const client = feasibleClient();
    render(<OptimizeWorkflow index={index} securities={securities} client={client} />);

    await fill("Min weight (%)", "20");
    await fill("Max weight (%)", "10");
    await user.click(screen.getByRole("button", { name: "Optimize" }));

    const field = screen.getByLabelText("Min weight (%)");
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(field).toHaveAccessibleDescription("min weight 20% is greater than max weight 10%");
    expect(client.optimizeBasket).not.toHaveBeenCalled();
  });
});

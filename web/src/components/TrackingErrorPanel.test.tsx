import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ApiClient, ApiResult } from "../api/client";
import type { TrackingErrorReport } from "../types/TrackingErrorReport";
import type { TrackingErrorRequest } from "../types/TrackingErrorRequest";
import { basket } from "./fixtures";
import { TrackingErrorPanel } from "./TrackingErrorPanel";

const report: TrackingErrorReport = {
  tracking_error_bps: 365.554,
  basket_volatility_bps: 1820.04,
  index_volatility_bps: 1755.96,
  active_weight_by_sector: {
    Energy: -0.2,
    "Information Technology": 0.1,
    Unknown: 0.1,
  },
};

function mockClient(respond: (request: TrackingErrorRequest) => ApiResult<TrackingErrorReport>) {
  const computeTrackingError = vi.fn(async (request: TrackingErrorRequest) => respond(request));
  const unused = () => Promise.reject(new Error("not used by this panel"));
  const client: ApiClient = {
    computeTrackingError,
    optimizeBasket: unused,
    simulateRebalance: unused,
    getIndex: unused,
    getSecurities: unused,
  };
  return { client, computeTrackingError };
}

describe("TrackingErrorPanel", () => {
  it("requests the full history by default and shows the API's figures", async () => {
    const { client, computeTrackingError } = mockClient(() => ({ ok: true, value: report }));
    render(<TrackingErrorPanel indexId="test_index" basket={basket} client={client} />);

    expect(await screen.findByText("365.6 bps")).toBeInTheDocument();
    expect(screen.getByText("1820.0 bps")).toBeInTheDocument();
    expect(screen.getByText("1756.0 bps")).toBeInTheDocument();
    expect(computeTrackingError).toHaveBeenCalledTimes(1);
    expect(computeTrackingError).toHaveBeenCalledWith({ index_id: "test_index", basket });
  });

  it("lists sectors by active weight, largest overweight first", async () => {
    const { client } = mockClient(() => ({ ok: true, value: report }));
    render(<TrackingErrorPanel indexId="test_index" basket={basket} client={client} />);

    const table = await screen.findByRole("table", { name: /Active weight by sector/ });
    const rows = within(table)
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.textContent);
    expect(rows).toEqual([
      "Information Technology+10.00 pp",
      "Unknown+10.00 pp",
      "Energy−20.00 pp",
    ]);
  });

  it("sends the lookback window on apply and goes back to the full history when cleared", async () => {
    const user = userEvent.setup();
    const { client, computeTrackingError } = mockClient(() => ({ ok: true, value: report }));
    render(<TrackingErrorPanel indexId="test_index" basket={basket} client={client} />);
    await screen.findByText("365.6 bps");

    const input = screen.getByLabelText("Lookback (trading days)");
    expect(input).toHaveAttribute("min", "2");
    await user.type(input, "60");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    expect(computeTrackingError).toHaveBeenLastCalledWith({
      index_id: "test_index",
      basket,
      lookback_days: 60,
    });

    await user.clear(input);
    await user.click(screen.getByRole("button", { name: "Apply" }));
    expect(computeTrackingError).toHaveBeenLastCalledWith({ index_id: "test_index", basket });
  });

  it("bounds the lookback by the index's history when it is known", async () => {
    const { client } = mockClient(() => ({ ok: true, value: report }));
    const { rerender } = render(
      <TrackingErrorPanel indexId="test_index" basket={basket} client={client} />,
    );
    const input = screen.getByLabelText("Lookback (trading days)");
    expect(input).not.toHaveAttribute("max");
    expect(input).toHaveAttribute("placeholder", "Full history");

    rerender(
      <TrackingErrorPanel indexId="test_index" basket={basket} historyDays={252} client={client} />,
    );
    expect(input).toHaveAttribute("max", "252");
    expect(input).toHaveAttribute("placeholder", "Full history (252 days)");
    await screen.findByText("365.6 bps");
  });

  it("shows the engine's own reason when it rejects the request", async () => {
    const { client } = mockClient(() => ({
      ok: false,
      error: {
        type: "tool",
        status: 422,
        error: {
          kind: "invalid_constraints",
          reason: "lookback_days=500 must be between 2 and the 252 days of history",
        },
      },
    }));
    render(<TrackingErrorPanel indexId="test_index" basket={basket} client={client} />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Invalid constraints: lookback_days=500 must be between 2 and the 252 days of history",
    );
  });
});

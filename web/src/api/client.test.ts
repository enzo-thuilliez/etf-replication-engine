import { describe, expect, it, vi } from "vitest";
import { createApiClient, describeError, type Fetch } from "./client";

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function fakeFetch(response: Response | Error) {
  return vi.fn<Fetch>(async () => {
    if (response instanceof Error) {
      throw response;
    }
    return response;
  });
}

describe("createApiClient", () => {
  it("posts the request as JSON under /api and returns the result", async () => {
    const result = {
      trades: [{ ticker: "AAPL", direction: "sell", delta_weight: 0.5 }],
      turnover: 0.5,
      total_cost_bps: 5,
    };
    const fetchFn = fakeFetch(jsonResponse(200, result));
    const client = createApiClient(fetchFn);
    const request = {
      current_basket: { positions: [{ ticker: "AAPL", weight: 1 }] },
      target_basket: {
        positions: [
          { ticker: "AAPL", weight: 0.5 },
          { ticker: "MSFT", weight: 0.5 },
        ],
      },
      constraints: {
        min_weight: 0,
        max_weight: 1,
        max_positions: null,
        transaction_cost_bps: 10,
      },
    };

    const response = await client.simulateRebalance(request);

    expect(response).toEqual({ ok: true, value: result });
    expect(fetchFn).toHaveBeenCalledWith("/api/simulate_rebalance", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    });
  });

  it("gets the index with an encoded id", async () => {
    const index = { id: "us_large_cap_30", name: "US", constituents: [] };
    const fetchFn = fakeFetch(jsonResponse(200, index));

    const response = await createApiClient(fetchFn).getIndex("us large/cap");

    expect(response).toEqual({ ok: true, value: index });
    expect(fetchFn).toHaveBeenCalledWith("/api/indices/us%20large%2Fcap", undefined);
  });

  it("returns a tool error with its kind and status", async () => {
    const error = { kind: "unknown_index", index_id: "sp500" };
    const client = createApiClient(fakeFetch(jsonResponse(422, error)));

    const response = await client.getIndex("sp500");

    expect(response).toEqual({ ok: false, error: { type: "tool", status: 422, error } });
  });

  it("returns a request error for a body the HTTP layer rejects", async () => {
    const error = { kind: "invalid_request", reason: "missing field `basket`" };
    const client = createApiClient(fakeFetch(jsonResponse(422, error)));

    const response = await client.getSecurities();

    expect(response).toEqual({ ok: false, error: { type: "request", status: 422, error } });
  });

  it("reports the API as unavailable when fetch fails", async () => {
    const client = createApiClient(fakeFetch(new TypeError("Failed to fetch")));

    const response = await client.getSecurities();

    expect(response.ok).toBe(false);
    expect(!response.ok && response.error.type).toBe("unavailable");
  });

  it("reports the API as unavailable on a gateway error or an empty 500", async () => {
    for (const status of [502, 500]) {
      const client = createApiClient(fakeFetch(new Response("", { status })));
      const response = await client.getSecurities();
      expect(!response.ok && response.error.type).toBe("unavailable");
    }
  });

  it("flags any other response as unexpected", async () => {
    const client = createApiClient(fakeFetch(jsonResponse(404, { message: "no route" })));

    const response = await client.getSecurities();

    expect(response).toEqual({
      ok: false,
      error: { type: "unexpected", status: 404, message: "unexpected response with status 404" },
    });
  });
});

describe("describeError", () => {
  it("uses the tool's own reason", () => {
    expect(
      describeError({
        type: "tool",
        status: 200,
        error: { kind: "infeasible", reason: "max_weight=0.01 × 30 securities < 1" },
      }),
    ).toBe("Infeasible: max_weight=0.01 × 30 securities < 1");
    expect(
      describeError({
        type: "tool",
        status: 422,
        error: { kind: "unknown_ticker", ticker: "ZZZZ" },
      }),
    ).toBe("Unknown ticker: ZZZZ");
  });

  it("describes request errors and an unavailable API", () => {
    expect(
      describeError({
        type: "request",
        status: 400,
        error: { kind: "invalid_request", reason: "bad JSON" },
      }),
    ).toBe("Invalid request: bad JSON");
    expect(describeError({ type: "unavailable", message: "down" })).toBe("API unavailable: down");
  });
});

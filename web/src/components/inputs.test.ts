import { describe, expect, it } from "vitest";
import { DEFAULT_FORM, parseBasket, parseForm } from "./inputs";

describe("parseForm", () => {
  it("turns the defaults into the spec's default constraints and no current basket", () => {
    expect(parseForm(DEFAULT_FORM)).toEqual({
      ok: true,
      constraints: { min_weight: 0, max_weight: 1, max_positions: null, transaction_cost_bps: 0 },
      currentBasket: null,
    });
  });

  it("sends percentages as fractions", () => {
    const parsed = parseForm({
      minWeightPct: "1",
      maxWeightPct: "12.5",
      maxPositions: "10",
      transactionCostBps: "5",
      currentBasket: "aapl 60\nMSFT, 40%",
    });
    expect(parsed).toEqual({
      ok: true,
      constraints: {
        min_weight: 0.01,
        max_weight: 0.125,
        max_positions: 10,
        transaction_cost_bps: 5,
      },
      currentBasket: {
        positions: [
          { ticker: "AAPL", weight: 0.6 },
          { ticker: "MSFT", weight: 0.4 },
        ],
      },
    });
  });

  it("rejects what the engine rejects, field by field", () => {
    const parsed = parseForm({
      minWeightPct: "20",
      maxWeightPct: "10",
      maxPositions: "0",
      transactionCostBps: "-1",
      currentBasket: "",
    });
    expect(parsed).toEqual({
      ok: false,
      errors: {
        minWeightPct: "min weight 20% is greater than max weight 10%",
        maxPositions: "max positions must be a whole number, at least 1 (empty: no cap)",
        transactionCostBps: "transaction cost must be a non-negative number of bps",
      },
    });
  });

  it("rejects weights outside [0, 100]% and non-numbers", () => {
    const parsed = parseForm({ ...DEFAULT_FORM, minWeightPct: "abc", maxWeightPct: "120" });
    expect(parsed.ok).toBe(false);
    expect(!parsed.ok && Object.keys(parsed.errors)).toEqual(["minWeightPct", "maxWeightPct"]);
  });
});

describe("parseBasket", () => {
  it("rejects a duplicate ticker, a bad line and a basket not fully invested", () => {
    expect(parseBasket("AAPL 50\naapl 50")).toEqual({
      ok: false,
      error: "ticker AAPL appears more than once",
    });
    expect(parseBasket("AAPL")).toEqual({
      ok: false,
      error: 'line 1: expected "TICKER weight%", got "AAPL"',
    });
    expect(parseBasket("AAPL 50\nMSFT 49")).toEqual({
      ok: false,
      error: "weights sum to 99.0000%, expected 100% (fully invested)",
    });
  });

  it("accepts thirds within the engine's tolerance only if they sum to 100%", () => {
    expect(parseBasket("A 33.3333333\nB 33.3333333\nC 33.3333334").ok).toBe(true);
    expect(parseBasket("A 33.33\nB 33.33\nC 33.33").ok).toBe(false);
  });
});

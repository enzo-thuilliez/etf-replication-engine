import { describe, expect, it } from "vitest";
import { compositionRows, sortRows } from "./composition";
import { formatActiveWeight, formatBps, formatWeight } from "./format";
import { basket, index, securities } from "./fixtures";

describe("compositionRows", () => {
  it("joins basket, index and universe, with 0 for a missing side", () => {
    const rows = compositionRows(basket, index, securities);
    expect(rows).toHaveLength(4);
    const byTicker = Object.fromEntries(rows.map((r) => [r.ticker, r]));
    expect(byTicker.AAPL).toMatchObject({
      sector: "Information Technology",
      basketWeight: 0.65,
      indexWeight: 0.5,
    });
    expect(byTicker.AAPL.activeWeight).toBeCloseTo(0.15);
    // Held by the index only.
    expect(byTicker.XOM).toMatchObject({ basketWeight: 0, indexWeight: 0.2, activeWeight: -0.2 });
    // Held by the basket only, and unknown to the universe.
    expect(byTicker.ZZZZ).toMatchObject({
      name: "ZZZZ",
      sector: "Unknown",
      basketWeight: 0.1,
      indexWeight: 0,
    });
  });
});

describe("sortRows", () => {
  const rows = compositionRows(basket, index, securities);

  it("sorts numbers and breaks ties by ticker", () => {
    const sorted = sortRows(rows, { column: "basketWeight", descending: true });
    expect(sorted.map((r) => r.ticker)).toEqual(["AAPL", "MSFT", "ZZZZ", "XOM"]);
  });

  it("sorts text ascending", () => {
    const sorted = sortRows(rows, { column: "ticker", descending: false });
    expect(sorted.map((r) => r.ticker)).toEqual(["AAPL", "MSFT", "XOM", "ZZZZ"]);
  });
});

describe("format", () => {
  it("formats weights, active weights and bps", () => {
    expect(formatWeight(0.1234)).toBe("12.34%");
    expect(formatActiveWeight(-0.015)).toBe("−1.50 pp");
    expect(formatActiveWeight(0.1)).toBe("+10.00 pp");
    expect(formatActiveWeight(1e-7)).toBe("0.00 pp");
    expect(formatBps(365.554)).toBe("365.6 bps");
  });
});

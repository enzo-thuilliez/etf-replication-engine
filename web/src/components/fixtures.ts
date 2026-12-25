// A small fixed basket and index for component tests: weights chosen to check by hand.
import type { Basket } from "../types/Basket";
import type { Index } from "../types/Index";
import type { Security } from "../types/Security";

export const securities: Security[] = [
  { ticker: "AAPL", name: "Apple Inc.", sector: "Information Technology" },
  { ticker: "MSFT", name: "Microsoft Corp.", sector: "Information Technology" },
  { ticker: "XOM", name: "Exxon Mobil Corp.", sector: "Energy" },
];

export const index: Index = {
  id: "test_index",
  name: "Test Index",
  constituents: [
    { ticker: "AAPL", weight: 0.5 },
    { ticker: "MSFT", weight: 0.3 },
    { ticker: "XOM", weight: 0.2 },
  ],
};

/** Overweights AAPL, underweights MSFT, misses XOM, holds a ticker outside the index. */
export const basket: Basket = {
  positions: [
    { ticker: "AAPL", weight: 0.65 },
    { ticker: "MSFT", weight: 0.25 },
    { ticker: "ZZZZ", weight: 0.1 },
  ],
};

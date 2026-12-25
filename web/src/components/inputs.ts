// Parses the optimize form into API requests, with the engine's own validation rules
// (engine/src/model.rs `Constraints::validate` and `Basket::validate`), so a bad input is caught
// before the call with the same wording. The engine stays the authority: anything it rejects
// anyway is shown as it returns it.
//
// Weights are typed as percentages (12.5 for 12.5%) and sent as fractions (0.125).

import type { Basket } from "../types/Basket";
import type { Constraints } from "../types/Constraints";

/** The engine's tolerance on a basket's weight sum, as a fraction (engine `WEIGHT_SUM_TOLERANCE`). */
export const WEIGHT_SUM_TOLERANCE = 1e-6;

/** The form as typed: every field is the input's raw text. */
export interface OptimizeForm {
  minWeightPct: string;
  maxWeightPct: string;
  /** Empty: no cardinality cap. */
  maxPositions: string;
  transactionCostBps: string;
  /** One `TICKER weight%` per line; empty: no current basket. */
  currentBasket: string;
}

/** The docs/SPECS.md §2 defaults: no bounds, no cap, no cost, no current basket. */
export const DEFAULT_FORM: OptimizeForm = {
  minWeightPct: "0",
  maxWeightPct: "100",
  maxPositions: "",
  transactionCostBps: "0",
  currentBasket: "",
};

export type FieldErrors = Partial<Record<keyof OptimizeForm, string>>;

export type ParsedForm =
  | { ok: true; constraints: Constraints; currentBasket: Basket | null }
  | { ok: false; errors: FieldErrors };

function parseNumber(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : null;
}

export function parseForm(form: OptimizeForm): ParsedForm {
  const errors: FieldErrors = {};

  const minPct = parseNumber(form.minWeightPct);
  const maxPct = parseNumber(form.maxWeightPct);
  if (minPct === null || minPct < 0 || minPct > 100) {
    errors.minWeightPct = "min weight must be a number in [0, 100]%";
  }
  if (maxPct === null || maxPct < 0 || maxPct > 100) {
    errors.maxWeightPct = "max weight must be a number in [0, 100]%";
  }
  if (
    errors.minWeightPct === undefined &&
    errors.maxWeightPct === undefined &&
    minPct !== null &&
    maxPct !== null &&
    minPct > maxPct
  ) {
    errors.minWeightPct = `min weight ${minPct}% is greater than max weight ${maxPct}%`;
  }

  let maxPositions: number | null = null;
  if (form.maxPositions.trim() !== "") {
    const value = parseNumber(form.maxPositions);
    if (value === null || !Number.isInteger(value) || value < 1) {
      errors.maxPositions = "max positions must be a whole number, at least 1 (empty: no cap)";
    } else {
      maxPositions = value;
    }
  }

  const cost = parseNumber(form.transactionCostBps);
  if (cost === null || cost < 0) {
    errors.transactionCostBps = "transaction cost must be a non-negative number of bps";
  }

  const basket = parseBasket(form.currentBasket);
  if (!basket.ok) {
    errors.currentBasket = basket.error;
  }

  if (Object.keys(errors).length > 0 || !basket.ok) {
    return { ok: false, errors };
  }
  return {
    ok: true,
    constraints: {
      min_weight: (minPct ?? 0) / 100,
      max_weight: (maxPct ?? 100) / 100,
      max_positions: maxPositions,
      transaction_cost_bps: cost ?? 0,
    },
    currentBasket: basket.basket,
  };
}

type ParsedBasket = { ok: true; basket: Basket | null } | { ok: false; error: string };

/** `AAPL 12.5` per line (comma, tab or spaces between; a trailing `%` is allowed). */
export function parseBasket(text: string): ParsedBasket {
  const lines = text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
  if (lines.length === 0) {
    return { ok: true, basket: null };
  }
  const seen = new Set<string>();
  const positions = [];
  for (const [i, line] of lines.entries()) {
    const match = /^([A-Za-z.\-]+)[\s,]+([^\s,%]+)\s*%?$/.exec(line);
    if (match === null) {
      return { ok: false, error: `line ${i + 1}: expected "TICKER weight%", got "${line}"` };
    }
    const ticker = match[1].toUpperCase();
    const pct = parseNumber(match[2]);
    if (pct === null || pct < 0 || pct > 100) {
      return { ok: false, error: `weight of ${ticker} must be a number in [0, 100]%` };
    }
    if (seen.has(ticker)) {
      return { ok: false, error: `ticker ${ticker} appears more than once` };
    }
    seen.add(ticker);
    positions.push({ ticker, weight: pct / 100 });
  }
  const total = positions.reduce((sum, p) => sum + p.weight, 0);
  if (Math.abs(total - 1) > WEIGHT_SUM_TOLERANCE) {
    return {
      ok: false,
      error: `weights sum to ${(total * 100).toFixed(4)}%, expected 100% (fully invested)`,
    };
  }
  return { ok: true, basket: { positions } };
}

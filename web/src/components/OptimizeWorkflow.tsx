import { useState, type FormEvent } from "react";
import { api as defaultClient, describeError, type ApiClient, type ApiError } from "../api/client";
import type { Basket } from "../types/Basket";
import type { IndexResponse } from "../types/IndexResponse";
import type { OptimizeResult } from "../types/OptimizeResult";
import type { RebalanceResult } from "../types/RebalanceResult";
import type { Security } from "../types/Security";
import { BasketComposition } from "./BasketComposition";
import { formatBps } from "./format";
import { DEFAULT_FORM, parseForm, type FieldErrors, type OptimizeForm } from "./inputs";
import { RebalanceView } from "./RebalanceView";
import { TrackingErrorPanel } from "./TrackingErrorPanel";

export interface OptimizeWorkflowProps {
  index: IndexResponse;
  securities: readonly Security[];
  client?: ApiClient;
}

type Rebalance =
  | { status: "none" }
  | { status: "ready"; result: RebalanceResult }
  | { status: "failed"; error: ApiError };

type Outcome =
  | { status: "idle" }
  | { status: "running" }
  | { status: "failed"; error: ApiError }
  | { status: "infeasible"; reason: string }
  | {
      status: "proposed";
      basket: Basket;
      expectedTrackingErrorBps: number | null;
      rebalance: Rebalance;
    };

const FIELDS: { name: keyof OptimizeForm; label: string; hint?: string }[] = [
  { name: "minWeightPct", label: "Min weight (%)" },
  { name: "maxWeightPct", label: "Max weight (%)" },
  { name: "maxPositions", label: "Max positions", hint: "Empty: no cap" },
  { name: "transactionCostBps", label: "Transaction cost (bps)" },
];

/**
 * Constraints in, `optimize_basket` proposal out, then what it costs to get there from the
 * current basket (`simulate_rebalance`). Each step shows the engine's result or error as is.
 */
export function OptimizeWorkflow({
  index,
  securities,
  client = defaultClient,
}: OptimizeWorkflowProps) {
  const [form, setForm] = useState<OptimizeForm>(DEFAULT_FORM);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [outcome, setOutcome] = useState<Outcome>({ status: "idle" });

  function update(name: keyof OptimizeForm, value: string) {
    setForm((previous) => ({ ...previous, [name]: value }));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const parsed = parseForm(form);
    if (!parsed.ok) {
      setErrors(parsed.errors);
      return;
    }
    setErrors({});
    setOutcome({ status: "running" });
    const { constraints, currentBasket } = parsed;

    const optimized = await client.optimizeBasket({
      index_id: index.id,
      constraints,
      ...(currentBasket === null ? {} : { current_basket: currentBasket }),
    });
    if (!optimized.ok) {
      setOutcome({ status: "failed", error: optimized.error });
      return;
    }
    const result: OptimizeResult = optimized.value;
    if (!result.feasible || result.basket === null) {
      setOutcome({
        status: "infeasible",
        reason: result.infeasible_reason ?? "the engine reported no reason",
      });
      return;
    }

    let rebalance: Rebalance = { status: "none" };
    if (currentBasket !== null) {
      const simulated = await client.simulateRebalance({
        current_basket: currentBasket,
        target_basket: result.basket,
        constraints,
      });
      rebalance = simulated.ok
        ? { status: "ready", result: simulated.value }
        : { status: "failed", error: simulated.error };
    }
    setOutcome({
      status: "proposed",
      basket: result.basket,
      expectedTrackingErrorBps: result.expected_tracking_error_bps,
      rebalance,
    });
  }

  return (
    <>
      <section aria-labelledby="optimize-title">
        <h2 id="optimize-title">Optimize the basket</h2>
        <form onSubmit={submit} noValidate>
          {FIELDS.map(({ name, label, hint }) => (
            <p key={name}>
              <label>
                {label}
                <input
                  inputMode="decimal"
                  value={form[name]}
                  placeholder={hint}
                  aria-invalid={errors[name] !== undefined}
                  aria-describedby={errors[name] ? `${name}-error` : undefined}
                  onChange={(event) => update(name, event.target.value)}
                />
              </label>
              {errors[name] && <span id={`${name}-error`}>{errors[name]}</span>}
            </p>
          ))}
          <p>
            <label>
              Current basket (optional, one “TICKER weight%” per line)
              <textarea
                rows={6}
                value={form.currentBasket}
                placeholder={"AAPL 50\nMSFT 50"}
                aria-invalid={errors.currentBasket !== undefined}
                aria-describedby={errors.currentBasket ? "currentBasket-error" : undefined}
                onChange={(event) => update("currentBasket", event.target.value)}
              />
            </label>
            {errors.currentBasket && <span id="currentBasket-error">{errors.currentBasket}</span>}
          </p>
          <button type="submit" disabled={outcome.status === "running"}>
            Optimize
          </button>
        </form>
      </section>
      <Result outcome={outcome} index={index} securities={securities} client={client} />
    </>
  );
}

function Result({
  outcome,
  index,
  securities,
  client,
}: {
  outcome: Outcome;
  index: IndexResponse;
  securities: readonly Security[];
  client: ApiClient;
}) {
  switch (outcome.status) {
    case "idle":
      return null;
    case "running":
      return <p aria-live="polite">Optimizing…</p>;
    case "failed":
      return <p role="alert">{describeError(outcome.error)}</p>;
    case "infeasible":
      return <p role="alert">Infeasible: {outcome.reason}</p>;
    case "proposed":
      return (
        <>
          <p aria-live="polite">
            Proposal ready
            {outcome.expectedTrackingErrorBps !== null &&
              `: expected tracking error ${formatBps(outcome.expectedTrackingErrorBps)}`}
            .
          </p>
          <BasketComposition basket={outcome.basket} index={index} securities={securities} />
          <TrackingErrorPanel
            indexId={index.id}
            basket={outcome.basket}
            historyDays={index.history_days}
            client={client}
          />
          {outcome.rebalance.status === "none" && (
            <p>Enter a current basket to see the trades and cost of getting to this proposal.</p>
          )}
          {outcome.rebalance.status === "failed" && (
            <p role="alert">Rebalance: {describeError(outcome.rebalance.error)}</p>
          )}
          {outcome.rebalance.status === "ready" && (
            <RebalanceView result={outcome.rebalance.result} />
          )}
        </>
      );
  }
}

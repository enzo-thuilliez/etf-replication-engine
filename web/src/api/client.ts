// Typed client for the HTTP API served by `mcp-server http` (docs/SPECS.md §2, "HTTP API").
//
// Every function returns an `ApiResult` instead of throwing, so each view handles the failure
// the API reports. Request and result types are generated from the Rust structs
// (web/src/types, `make gen-types`); none is written by hand here.

import type { IndexResponse } from "../types/IndexResponse";
import type { OptimizeRequest } from "../types/OptimizeRequest";
import type { OptimizeResult } from "../types/OptimizeResult";
import type { RebalanceRequest } from "../types/RebalanceRequest";
import type { RebalanceResult } from "../types/RebalanceResult";
import type { RequestError } from "../types/RequestError";
import type { Security } from "../types/Security";
import type { ToolError } from "../types/ToolError";
import type { TrackingErrorReport } from "../types/TrackingErrorReport";
import type { TrackingErrorRequest } from "../types/TrackingErrorRequest";

/** Why a call failed. */
export type ApiError =
  /** The engine rejected the input (unknown ticker, infeasible bounds, ...). */
  | { type: "tool"; status: number; error: ToolError }
  /** The HTTP layer rejected the request body before the engine saw it. */
  | { type: "request"; status: number; error: RequestError }
  /** The API could not be reached: not started, or the dev proxy got no answer. */
  | { type: "unavailable"; message: string }
  /** Anything else: a status or a body this client does not expect. */
  | { type: "unexpected"; status: number; message: string };

export type ApiResult<T> = { ok: true; value: T } | { ok: false; error: ApiError };

/** The subset of `fetch` the client needs, so tests can pass a fake. */
export type Fetch = (input: string, init?: RequestInit) => Promise<Response>;

/** Base path of the API as the browser sees it (the Vite dev proxy strips it). */
export const API_BASE = "/api";

const TOOL_ERROR_KINDS: ReadonlySet<string> = new Set<ToolError["kind"]>([
  "infeasible",
  "unknown_ticker",
  "unknown_index",
  "invalid_constraints",
  "invalid_basket",
  "solver_error",
]);

/** Statuses a proxy returns when the upstream API is down. */
const GATEWAY_STATUSES: ReadonlySet<number> = new Set([502, 503, 504]);

export interface ApiClient {
  optimizeBasket(request: OptimizeRequest): Promise<ApiResult<OptimizeResult>>;
  computeTrackingError(request: TrackingErrorRequest): Promise<ApiResult<TrackingErrorReport>>;
  simulateRebalance(request: RebalanceRequest): Promise<ApiResult<RebalanceResult>>;
  getIndex(indexId: string): Promise<ApiResult<IndexResponse>>;
  getSecurities(): Promise<ApiResult<Security[]>>;
}

export function createApiClient(
  fetchFn: Fetch = (input, init) => fetch(input, init),
  base: string = API_BASE,
): ApiClient {
  async function call<T>(path: string, init?: RequestInit): Promise<ApiResult<T>> {
    let response: Response;
    try {
      response = await fetchFn(`${base}${path}`, init);
    } catch (cause) {
      return {
        ok: false,
        error: { type: "unavailable", message: `cannot reach the API: ${String(cause)}` },
      };
    }
    let body: unknown;
    try {
      body = await response.json();
    } catch {
      body = undefined;
    }
    if (response.ok && body !== undefined) {
      return { ok: true, value: body as T };
    }
    return { ok: false, error: classify(response.status, body) };
  }

  function post<T>(path: string, request: unknown): Promise<ApiResult<T>> {
    return call<T>(path, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    });
  }

  return {
    optimizeBasket: (request) => post("/optimize_basket", request),
    computeTrackingError: (request) => post("/compute_tracking_error", request),
    simulateRebalance: (request) => post("/simulate_rebalance", request),
    getIndex: (indexId) => call(`/indices/${encodeURIComponent(indexId)}`),
    getSecurities: () => call("/securities"),
  };
}

function classify(status: number, body: unknown): ApiError {
  const kind = kindOf(body);
  if (kind !== undefined && TOOL_ERROR_KINDS.has(kind)) {
    return { type: "tool", status, error: body as ToolError };
  }
  if (kind === "invalid_request") {
    return { type: "request", status, error: body as RequestError };
  }
  if (GATEWAY_STATUSES.has(status) || (status >= 500 && body === undefined)) {
    return {
      type: "unavailable",
      message: `the API answered ${status}: is it running (make run-api)?`,
    };
  }
  return { type: "unexpected", status, message: `unexpected response with status ${status}` };
}

function kindOf(body: unknown): string | undefined {
  if (typeof body === "object" && body !== null && "kind" in body) {
    const { kind } = body as { kind: unknown };
    return typeof kind === "string" ? kind : undefined;
  }
  return undefined;
}

/** One line for the user, with the API's own reason when it gave one (AGENTS.md principle 3). */
export function describeError(error: ApiError): string {
  switch (error.type) {
    case "tool":
      return describeToolError(error.error);
    case "request":
      return `Invalid request: ${error.error.reason}`;
    case "unavailable":
      return `API unavailable: ${error.message}`;
    case "unexpected":
      return `Unexpected API response: ${error.message}`;
  }
}

function describeToolError(error: ToolError): string {
  switch (error.kind) {
    case "infeasible":
      return `Infeasible: ${error.reason}`;
    case "unknown_ticker":
      return `Unknown ticker: ${error.ticker}`;
    case "unknown_index":
      return `Unknown index: ${error.index_id}`;
    case "invalid_constraints":
      return `Invalid constraints: ${error.reason}`;
    case "invalid_basket":
      return `Invalid basket: ${error.reason}`;
    case "solver_error":
      return `Solver error: ${error.reason}`;
  }
}

/** The client the app uses: the browser's fetch, through the dev proxy. */
export const api: ApiClient = createApiClient();

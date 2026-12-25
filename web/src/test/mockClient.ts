import { vi } from "vitest";
import type { ApiClient } from "../api/client";

/**
 * An `ApiClient` whose every method is a `vi.fn`. Methods a test does not override reject, so a
 * call nobody expected fails the test loudly.
 */
export function mockClient(overrides: Partial<ApiClient> = {}) {
  const unexpected = (name: string) =>
    vi.fn(() => Promise.reject(new Error(`unexpected call to ${name}`)));
  return {
    optimizeBasket: vi.fn(overrides.optimizeBasket ?? unexpected("optimizeBasket")),
    computeTrackingError: vi.fn(
      overrides.computeTrackingError ?? unexpected("computeTrackingError"),
    ),
    simulateRebalance: vi.fn(overrides.simulateRebalance ?? unexpected("simulateRebalance")),
    getIndex: vi.fn(overrides.getIndex ?? unexpected("getIndex")),
    getSecurities: vi.fn(overrides.getSecurities ?? unexpected("getSecurities")),
  } satisfies ApiClient;
}

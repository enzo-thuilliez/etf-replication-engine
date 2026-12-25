// Display formatting only: values are shown as the API returned them, at a fixed precision.

/** A weight (fraction in [0, 1]) as a percentage, e.g. 0.1234 → "12.34%". */
export function formatWeight(weight: number): string {
  return `${(weight * 100).toFixed(2)}%`;
}

/** A signed weight difference in percentage points, e.g. -0.015 → "−1.50 pp". */
export function formatActiveWeight(weight: number): string {
  const points = weight * 100;
  const rounded = Math.abs(points) < 0.005 ? 0 : points;
  const sign = rounded > 0 ? "+" : rounded < 0 ? "−" : "";
  return `${sign}${Math.abs(rounded).toFixed(2)} pp`;
}

/** Basis points, e.g. 365.554 → "365.6 bps". */
export function formatBps(bps: number): string {
  return `${bps.toFixed(1)} bps`;
}

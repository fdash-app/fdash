import { describe, expect, it } from "vitest";
import { COARSE_METRICS, FINE_METRICS, listMetrics } from "./density.ts";

// The constants are compared with the tokens of theme.css in tooling/architecture/src/density-tokens.test.ts.

describe("listMetrics", () => {
  it("uses the fine sizes for a mouse whatever the density, the density's sizes for a finger", () => {
    expect(listMetrics("fine", "comfortable")).toBe(FINE_METRICS.small);
    expect(listMetrics("fine", "compact")).toBe(FINE_METRICS.small);
    expect(listMetrics("fine", "compact", "smallest")).toBe(FINE_METRICS.smallest);
    expect(listMetrics("coarse", "compact", "smallest")).toBe(COARSE_METRICS.compact);
    expect(listMetrics("coarse", "compact")).toBe(COARSE_METRICS.compact);
    expect(listMetrics("coarse", "comfortable")).toBe(COARSE_METRICS.comfortable);
  });
});

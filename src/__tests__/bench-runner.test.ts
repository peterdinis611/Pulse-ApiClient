import { describe, expect, it } from "vitest";
import {
  clampBenchRepeats,
  DEFAULT_BENCH_REPEATS,
  formatMs,
  formatSuccessRate,
  MAX_BENCH_REPEATS,
} from "@/lib/bench-runner";

describe("bench-runner", () => {
  it("clamps repeats into a safe range", () => {
    expect(clampBenchRepeats(0)).toBe(1);
    expect(clampBenchRepeats(5)).toBe(5);
    expect(clampBenchRepeats(999)).toBe(MAX_BENCH_REPEATS);
    expect(clampBenchRepeats(Number.NaN)).toBe(DEFAULT_BENCH_REPEATS);
  });

  it("formats timing and success rate for the panel", () => {
    expect(formatMs(4.2)).toBe("4.2 ms");
    expect(formatMs(42.6)).toBe("43 ms");
    expect(formatMs(null)).toBe("—");
    expect(formatSuccessRate(1)).toBe("100%");
    expect(formatSuccessRate(0.875)).toBe("87.5%");
  });
});

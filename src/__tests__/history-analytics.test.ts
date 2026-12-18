import { describe, expect, it } from "vitest";
import { createHistoryEntry, createRequest } from "@/lib/helpers";
import {
  endpointKey,
  formatMs,
  formatPercent,
  percentile,
  summarizeHistory,
} from "@/lib/history-analytics";

function entry(method: "GET" | "POST", url: string, status: number | null, elapsedMs = 100) {
  return createHistoryEntry(
    createRequest({ method, url }),
    status === null ? undefined : { status, elapsedMs, sizeBytes: 10 },
  );
}

describe("history-analytics", () => {
  it("returns zeros for empty / untimed history", () => {
    const summary = summarizeHistory([entry("GET", "https://a.test/x", null)]);
    expect(summary.timed).toBe(0);
    expect(summary.failRate).toBe(0);
    expect(summary.slowest).toEqual([]);
  });

  it("computes fail rate, percentiles and per-endpoint stats", () => {
    const entries = [
      entry("GET", "https://a.test/users?page=1", 200, 100),
      entry("GET", "https://a.test/users?page=2", 500, 300),
      entry("POST", "https://a.test/orders", 201, 50),
      entry("GET", "https://a.test/users", 404, 500),
    ];
    const summary = summarizeHistory(entries);
    expect(summary.timed).toBe(4);
    expect(summary.failures).toBe(2);
    expect(summary.failRate).toBe(0.5);
    expect(summary.p50Ms).toBe(100);
    expect(summary.p95Ms).toBe(500);
    expect(summary.slowest[0]?.key).toBe("GET a.test/users");
    expect(summary.slowest[0]?.count).toBe(3);
    expect(summary.mostFailing[0]?.failures).toBe(2);
    expect(summary.series).toHaveLength(4);
  });

  it("normalizes endpoints and formats values", () => {
    expect(endpointKey("get", "https://a.test/").key).toBe("GET a.test");
    expect(endpointKey("get", "{{baseUrl}}/users?x=1").path).toBe("{{baseUrl}}/users");
    expect(percentile([1, 2, 3, 4], 50)).toBe(2);
    expect(formatMs(80)).toBe("80 ms");
    expect(formatMs(2400)).toBe("2.4 s");
    expect(formatPercent(0.5)).toBe("50%");
  });
});

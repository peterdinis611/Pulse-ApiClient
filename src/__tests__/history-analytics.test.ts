import { describe, expect, it } from "vitest";
import { createHistoryEntry, createRequest } from "@/lib/helpers";
import {
  compactEndpointPaths,
  endpointKey,
  formatMs,
  formatPercent,
  percentile,
  statusBucket,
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
    expect(summary.statusCounts["2xx"]).toBe(0);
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
    expect(summary.maxMs).toBe(500);
    expect(summary.statusCounts["2xx"]).toBe(2);
    expect(summary.statusCounts["4xx"]).toBe(1);
    expect(summary.statusCounts["5xx"]).toBe(1);
    expect(summary.slowest[0]?.key).toBe("GET a.test/users");
    expect(summary.slowest[0]?.count).toBe(3);
    expect(summary.slowest[0]?.p95Ms).toBe(500);
    expect(summary.mostFailing[0]?.failures).toBe(2);
    expect(summary.series).toHaveLength(4);
    expect(summary.series[0]?.method).toBe("GET");
    expect(summary.slowest[0]?.latestId).toBeTruthy();
  });

  it("ranks slowest by p95, not a single max spike alone", () => {
    const entries = [
      entry("GET", "https://a.test/fast", 200, 40),
      entry("GET", "https://a.test/fast", 200, 50),
      entry("GET", "https://a.test/fast", 200, 60),
      entry("GET", "https://a.test/spike", 200, 900),
      entry("GET", "https://a.test/steady", 200, 400),
      entry("GET", "https://a.test/steady", 200, 420),
      entry("GET", "https://a.test/steady", 200, 440),
    ];
    const summary = summarizeHistory(entries, 2);
    expect(summary.slowest[0]?.path).toBe("a.test/spike");
    expect(summary.slowest[1]?.path).toBe("a.test/steady");
  });

  it("normalizes endpoints and formats values", () => {
    expect(endpointKey("get", "https://a.test/").key).toBe("GET a.test");
    expect(endpointKey("get", "{{baseUrl}}/users?x=1").path).toBe("{{baseUrl}}/users");
    expect(percentile([1, 2, 3, 4], 50)).toBe(2);
    expect(statusBucket(0)).toBe("err");
    expect(statusBucket(204)).toBe("2xx");
    expect(statusBucket(302)).toBe("3xx");
    expect(statusBucket(404)).toBe("4xx");
    expect(statusBucket(503)).toBe("5xx");
    expect(formatMs(80)).toBe("80 ms");
    expect(formatMs(2400)).toBe("2.4 s");
    expect(formatPercent(0.5)).toBe("50%");
  });

  it("compacts shared host prefixes in endpoint paths", () => {
    const labels = compactEndpointPaths([
      "wso2-t.rsd.cz/cde/person",
      "wso2-t.rsd.cz/s-ciselniky/roles",
    ]);
    expect(labels.get("wso2-t.rsd.cz/cde/person")).toBe("/cde/person");
    expect(labels.get("wso2-t.rsd.cz/s-ciselniky/roles")).toBe("/s-ciselniky/roles");
  });
});

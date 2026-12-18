import type { HistoryEntry } from "@/types";

export type EndpointStat = {
  key: string;
  method: string;
  path: string;
  count: number;
  failures: number;
  avgMs: number;
  p95Ms: number;
};

export type HistoryAnalytics = {
  /** Entries that carry a response (status + latency). */
  timed: number;
  failures: number;
  /** 0–1 */
  failRate: number;
  avgMs: number;
  p50Ms: number;
  p95Ms: number;
  /** Oldest → newest, for the sparkline. */
  series: Array<{ id: string; elapsedMs: number; failed: boolean }>;
  slowest: EndpointStat[];
  mostFailing: EndpointStat[];
};

export function isFailedStatus(status: number): boolean {
  return status === 0 || status >= 400;
}

export function percentile(sorted: number[], pct: number): number {
  if (sorted.length === 0) return 0;
  const rank = Math.ceil((pct / 100) * sorted.length) - 1;
  return sorted[Math.min(sorted.length - 1, Math.max(0, rank))]!;
}

/** `GET host/path` without query string; keeps `{{var}}` templates intact. */
export function endpointKey(method: string, url: string): { key: string; path: string } {
  const bare = url.trim().split(/[?#]/)[0] ?? "";
  let path = bare;
  try {
    const parsed = new URL(bare);
    path = `${parsed.host}${parsed.pathname === "/" ? "" : parsed.pathname}`;
  } catch {
    path = bare.replace(/^https?:\/\//i, "");
  }
  const upper = method.toUpperCase();
  return { key: `${upper} ${path}`, path };
}

function average(values: number[]): number {
  return values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;
}

/** Latency / fail-rate summary over local history (newest-first input is fine). */
export function summarizeHistory(entries: HistoryEntry[], topN = 3): HistoryAnalytics {
  const timedEntries = entries.filter(
    (entry): entry is HistoryEntry & { response: NonNullable<HistoryEntry["response"]> } =>
      Boolean(entry.response),
  );
  const latencies = timedEntries.map((entry) => entry.response.elapsedMs).sort((a, b) => a - b);
  const failures = timedEntries.filter((entry) => isFailedStatus(entry.response.status)).length;

  const groups = new Map<string, { method: string; path: string; ms: number[]; failures: number }>();
  for (const entry of timedEntries) {
    const { key, path } = endpointKey(entry.request.method, entry.request.url);
    const group = groups.get(key) ?? { method: entry.request.method.toUpperCase(), path, ms: [], failures: 0 };
    group.ms.push(entry.response.elapsedMs);
    if (isFailedStatus(entry.response.status)) group.failures += 1;
    groups.set(key, group);
  }
  const stats: EndpointStat[] = [...groups.entries()].map(([key, group]) => {
    const sorted = [...group.ms].sort((a, b) => a - b);
    return {
      key,
      method: group.method,
      path: group.path,
      count: group.ms.length,
      failures: group.failures,
      avgMs: average(group.ms),
      p95Ms: percentile(sorted, 95),
    };
  });

  return {
    timed: timedEntries.length,
    failures,
    failRate: timedEntries.length ? failures / timedEntries.length : 0,
    avgMs: average(latencies),
    p50Ms: percentile(latencies, 50),
    p95Ms: percentile(latencies, 95),
    series: [...timedEntries]
      .reverse()
      .map((entry) => ({
        id: entry.id,
        elapsedMs: entry.response.elapsedMs,
        failed: isFailedStatus(entry.response.status),
      })),
    slowest: [...stats].sort((a, b) => b.avgMs - a.avgMs).slice(0, topN),
    mostFailing: stats
      .filter((item) => item.failures > 0)
      .sort((a, b) => b.failures / b.count - a.failures / a.count || b.failures - a.failures)
      .slice(0, topN),
  };
}

export function formatMs(ms: number): string {
  if (ms >= 1000) return `${(ms / 1000).toFixed(ms >= 10_000 ? 0 : 1)} s`;
  return `${Math.round(ms)} ms`;
}

export function formatPercent(ratio: number): string {
  return `${(ratio * 100).toFixed(ratio > 0 && ratio < 0.1 ? 1 : 0)}%`;
}

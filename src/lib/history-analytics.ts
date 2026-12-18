import type { HistoryEntry } from "@/types";

export type EndpointStat = {
  key: string;
  method: string;
  path: string;
  count: number;
  failures: number;
  avgMs: number;
  p95Ms: number;
  maxMs: number;
  /** Newest matching history entry id (for drill-down). */
  latestId: string;
};

export type StatusBucket = "2xx" | "3xx" | "4xx" | "5xx" | "err";

export type HistoryAnalytics = {
  /** Entries that carry a response (status + latency). */
  timed: number;
  failures: number;
  /** 0–1 */
  failRate: number;
  avgMs: number;
  p50Ms: number;
  p95Ms: number;
  maxMs: number;
  /** Status class counts over timed entries. */
  statusCounts: Record<StatusBucket, number>;
  /** Oldest → newest, for the sparkline. */
  series: Array<{
    id: string;
    elapsedMs: number;
    failed: boolean;
    status: number;
    method: string;
    path: string;
  }>;
  slowest: EndpointStat[];
  mostFailing: EndpointStat[];
};

export function isFailedStatus(status: number): boolean {
  return status === 0 || status >= 400;
}

export function statusBucket(status: number): StatusBucket {
  if (status === 0 || status < 100) return "err";
  if (status < 300) return "2xx";
  if (status < 400) return "3xx";
  if (status < 500) return "4xx";
  return "5xx";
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

/** Drop a shared host prefix from paths when every path shares one host. */
export function compactEndpointPaths(paths: string[]): Map<string, string> {
  const result = new Map<string, string>();
  if (paths.length === 0) return result;

  const hosts = paths.map((path) => {
    const slash = path.indexOf("/");
    return slash === -1 ? path : path.slice(0, slash);
  });
  const host = hosts[0]!;
  const shared = host.length > 0 && hosts.every((item) => item === host);

  for (const path of paths) {
    if (!shared) {
      result.set(path, path);
      continue;
    }
    const rest = path.slice(host.length);
    result.set(path, rest.startsWith("/") ? rest : rest || "/");
  }
  return result;
}

function average(values: number[]): number {
  return values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;
}

const EMPTY_STATUS: Record<StatusBucket, number> = {
  "2xx": 0,
  "3xx": 0,
  "4xx": 0,
  "5xx": 0,
  err: 0,
};

/** Latency / fail-rate summary over local history (newest-first input is fine). */
export function summarizeHistory(entries: HistoryEntry[], topN = 3): HistoryAnalytics {
  const timedEntries = entries.filter(
    (entry): entry is HistoryEntry & { response: NonNullable<HistoryEntry["response"]> } =>
      Boolean(entry.response),
  );
  const latencies = timedEntries.map((entry) => entry.response.elapsedMs).sort((a, b) => a - b);
  const failures = timedEntries.filter((entry) => isFailedStatus(entry.response.status)).length;
  const statusCounts = { ...EMPTY_STATUS };
  for (const entry of timedEntries) {
    statusCounts[statusBucket(entry.response.status)] += 1;
  }

  const groups = new Map<
    string,
    { method: string; path: string; ms: number[]; failures: number; latestId: string }
  >();
  for (const entry of timedEntries) {
    const { key, path } = endpointKey(entry.request.method, entry.request.url);
    const group = groups.get(key) ?? {
      method: entry.request.method.toUpperCase(),
      path,
      ms: [],
      failures: 0,
      latestId: entry.id,
    };
    // Input is typically newest-first; keep the first id we see as latest.
    if (group.ms.length === 0) group.latestId = entry.id;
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
      maxMs: sorted[sorted.length - 1] ?? 0,
      latestId: group.latestId,
    };
  });

  return {
    timed: timedEntries.length,
    failures,
    failRate: timedEntries.length ? failures / timedEntries.length : 0,
    avgMs: average(latencies),
    p50Ms: percentile(latencies, 50),
    p95Ms: percentile(latencies, 95),
    maxMs: latencies[latencies.length - 1] ?? 0,
    statusCounts,
    series: [...timedEntries].reverse().map((entry) => {
      const { path } = endpointKey(entry.request.method, entry.request.url);
      return {
        id: entry.id,
        elapsedMs: entry.response.elapsedMs,
        failed: isFailedStatus(entry.response.status),
        status: entry.response.status,
        method: entry.request.method.toUpperCase(),
        path,
      };
    }),
    // Prefer p95 so a single slow call doesn't drown repeated slow endpoints,
    // then fall back to max / sample size.
    slowest: [...stats]
      .sort((a, b) => b.p95Ms - a.p95Ms || b.maxMs - a.maxMs || b.count - a.count)
      .slice(0, topN),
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

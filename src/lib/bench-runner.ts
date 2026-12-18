import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CollectionGroup, Environment, KeyValue, SavedRequest } from "@/types";
import type { CollectionRunExtras } from "@/lib/collection-runner";
import { canUseTauriIpc } from "@/lib/tauri-runtime";

export type BenchTiming = {
  count: number;
  minMs: number;
  maxMs: number;
  meanMs: number;
  stddevMs: number;
  p50Ms: number;
  p95Ms: number;
  p99Ms: number;
};

export type BenchReport = {
  repeats: number;
  failedRuns: number;
  successRate: number;
  ok: boolean;
  timing: BenchTiming;
  runTotals: BenchTiming;
  runs: Array<Record<string, unknown>>;
  collectionId?: string;
  collectionName?: string;
  folderPath?: string;
};

export type BenchProgressEvent = {
  index: number;
  total: number;
  collectionName: string;
  passed: number;
  failed: number;
  httpErrors: number;
};

export const DEFAULT_BENCH_REPEATS = 5;
export const MAX_BENCH_REPEATS = 50;

export function clampBenchRepeats(raw: number): number {
  if (!Number.isFinite(raw)) return DEFAULT_BENCH_REPEATS;
  return Math.min(MAX_BENCH_REPEATS, Math.max(1, Math.round(raw)));
}

export function formatMs(value: number | undefined | null): string {
  if (value == null || !Number.isFinite(value)) return "—";
  if (value < 10) return `${value.toFixed(1)} ms`;
  return `${Math.round(value)} ms`;
}

export function formatSuccessRate(rate: number | undefined | null): string {
  if (rate == null || !Number.isFinite(rate)) return "—";
  return `${Math.round(rate * 1000) / 10}%`;
}

export async function runCollectionBench(
  collectionId: string,
  collectionName: string,
  requests: SavedRequest[],
  environment: Environment | null,
  extras: CollectionRunExtras | undefined,
  repeats: number,
  onProgress?: (event: BenchProgressEvent) => void,
): Promise<BenchReport> {
  if (!canUseTauriIpc()) {
    throw new Error("Bench requires the desktop app.");
  }
  const total = clampBenchRepeats(repeats);
  const unlisten = await listen<BenchProgressEvent>("bench-run-progress", (event) => {
    onProgress?.(event.payload);
  });
  try {
    const report = await invoke<BenchReport>("bench_run", {
      input: {
        collectionId,
        collectionName,
        requests,
        environment,
        globals: extras?.globals ?? [],
        collection: extras?.collection ?? null,
        dataRows: extras?.dataRows ?? [],
        dataFileName: extras?.dataFileName ?? null,
        folderPath: extras?.folderPath ?? null,
        concurrency: extras?.concurrency ?? null,
        maxRetries: extras?.maxRetries ?? null,
      },
      repeats: total,
    });
    return {
      ...report,
      collectionId,
      collectionName,
      folderPath: extras?.folderPath,
    };
  } finally {
    unlisten();
  }
}

export function benchExtrasFromWorkspace(options: {
  collection?: CollectionGroup | null;
  globals?: KeyValue[];
  folderPath?: string;
  concurrency?: number;
}): CollectionRunExtras {
  return {
    collection: options.collection ?? null,
    globals: options.globals,
    folderPath: options.folderPath,
    concurrency: options.concurrency,
    maxRetries: 0,
  };
}

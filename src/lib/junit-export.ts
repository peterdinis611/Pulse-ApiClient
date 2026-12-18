import { invokeEffect } from "@/lib/effect/tauri";
import { runEffect } from "@/lib/effect/run";
import type { CollectionRunResult } from "@/lib/collection-runner";
import { collectionExportFilename, createDownloadBlob, downloadBlob } from "@/lib/download";
import { canUseTauriIpc } from "@/lib/tauri-runtime";

/** Slim payload for `pulse_core::to_junit` — drops response bodies/headers. */
export function toJunitPayload(result: CollectionRunResult) {
  return {
    collectionName: result.collectionName,
    steps: result.steps.map((step) => ({
      saved: { name: step.saved.name },
      response: step.response ? { status: step.response.status, elapsedMs: step.response.elapsedMs } : null,
      error: step.error ?? null,
      testResults: step.testResults ?? null,
    })),
  };
}

export function junitFilename(result: Pick<CollectionRunResult, "collectionName">, date = new Date()): string {
  const stamp = date.toISOString().slice(0, 10);
  return collectionExportFilename(`${result.collectionName}-${stamp}`, "junit.xml");
}

/** Build JUnit XML through the desktop core (`collection_run_junit`). */
export async function collectionRunToJunit(result: CollectionRunResult): Promise<string> {
  if (!canUseTauriIpc()) {
    throw new Error("JUnit export requires the desktop app.");
  }
  return runEffect(
    invokeEffect<string>("collection_run_junit", {
      result: toJunitPayload(result),
      suiteName: result.collectionName,
    }),
  );
}

export async function downloadCollectionRunJunit(result: CollectionRunResult): Promise<string> {
  const xml = await collectionRunToJunit(result);
  const filename = junitFilename(result);
  downloadBlob(createDownloadBlob(xml, "application/xml"), filename);
  return filename;
}

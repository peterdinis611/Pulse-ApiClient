import { invokeEffect } from "@/lib/effect/tauri";
import { runEffect } from "@/lib/effect/run";
import { normalizeRequest } from "@/lib/helpers";
import { canUseTauriIpc } from "@/lib/tauri-runtime";
import type { ApiRequest } from "@/types";

type HarDump = {
  version?: number;
  collectionGroups?: Array<Record<string, unknown>>;
  collections?: Array<{
    id?: string;
    name?: string;
    collectionId?: string;
    folder?: string;
    request?: Partial<ApiRequest>;
  }>;
};

/** True for HAR 1.2 archives (`log.entries`) — cheap structural check, no IPC. */
export function isHarArchive(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed.startsWith("{")) return false;
  try {
    const parsed = JSON.parse(trimmed) as { log?: { entries?: unknown } };
    return Array.isArray(parsed.log?.entries);
  } catch {
    return false;
  }
}

/** Count http(s) entries that pulse-core will turn into requests. */
export function countHarRequests(raw: string): number {
  try {
    const parsed = JSON.parse(raw) as {
      log?: { entries?: Array<{ request?: { url?: string } }> };
    };
    return (parsed.log?.entries ?? []).filter((entry) => /^https?:\/\//i.test(entry.request?.url ?? ""))
      .length;
  } catch {
    return 0;
  }
}

/**
 * Convert a HAR archive to a Pulse workspace JSON string via `pulse_core::har_to_pulse`
 * (Tauri `har_import`). The result feeds the regular `IMPORT_COLLECTIONS` path.
 */
export async function harToPulseWorkspaceJson(raw: string): Promise<string> {
  if (!canUseTauriIpc()) {
    throw new Error("HAR import requires the desktop app.");
  }
  const dump = await runEffect(invokeEffect<HarDump>("har_import", { raw }));
  const collections = (dump.collections ?? []).map((item) => ({
    ...item,
    request: normalizeRequest({ ...item.request, id: undefined }),
  }));
  return JSON.stringify({ ...dump, collections });
}

/** Pass non-HAR payloads through; convert HAR to Pulse workspace JSON first. */
export async function prepareCollectionImport(raw: string): Promise<string> {
  return isHarArchive(raw) ? harToPulseWorkspaceJson(raw) : raw;
}

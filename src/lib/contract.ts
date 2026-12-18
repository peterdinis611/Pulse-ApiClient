import { invokeEffect } from "@/lib/effect/tauri";
import { runEffect } from "@/lib/effect/run";
import { canUseTauriIpc } from "@/lib/tauri-runtime";

export type ContractReport = {
  ok: boolean;
  errors: string[];
};

export async function checkWorkspaceContract(root: string): Promise<ContractReport> {
  if (!canUseTauriIpc()) {
    return { ok: false, errors: ["Contract check requires the desktop app."] };
  }
  return runEffect(invokeEffect<ContractReport>("contract_check_workspace", { root }));
}

export type ResponseContractReport = {
  ok: boolean;
  schemaErrors: string[];
  breakingChanges: string[];
  checkedSchema: boolean;
  checkedBaseline: boolean;
};

/**
 * Compare a live response body to `responseSchema` (e.g. from OpenAPI import) and/or a saved
 * example body via pulse-core (`contract_check_response`).
 */
export async function checkResponseContract(input: {
  body: string;
  schema?: string;
  baseline?: string;
}): Promise<ResponseContractReport> {
  if (!canUseTauriIpc()) {
    throw new Error("Contract check requires the desktop app.");
  }
  return runEffect(
    invokeEffect<ResponseContractReport>("contract_check_response", {
      body: input.body,
      schema: input.schema?.trim() ? input.schema : null,
      baseline: input.baseline?.trim() ? input.baseline : null,
    }),
  );
}

import { invokeEffect } from "@/lib/effect/tauri";
import { runEffect } from "@/lib/effect/run";
import { getGitWorkspaceRoot } from "@/lib/git-workspace";
import { canUseTauriIpc } from "@/lib/tauri-runtime";

export type SnippetScope = "pre-request" | "tests";

export type WorkspaceSnippet = {
  /** Path relative to the workspace root, e.g. `snippets/auth.pre.js`. */
  id: string;
  name: string;
  scope: SnippetScope | "any";
  /** `shared` = `snippets/` (tracked by Git), `local` = `.pulse/snippets/` (gitignored). */
  origin: "shared" | "local";
  content: string;
};

export async function listWorkspaceSnippets(root: string): Promise<WorkspaceSnippet[]> {
  if (!canUseTauriIpc()) return [];
  return runEffect(invokeEffect<WorkspaceSnippet[]>("git_workspace_snippets_list", { root }));
}

export async function saveWorkspaceSnippet(
  root: string,
  name: string,
  scope: SnippetScope,
  content: string,
): Promise<WorkspaceSnippet> {
  return runEffect(
    invokeEffect<WorkspaceSnippet>("git_workspace_snippet_save", { root, name, scope, content }),
  );
}

export function activeSnippetRoot(): string | null {
  return canUseTauriIpc() ? getGitWorkspaceRoot() : null;
}

/** Snippets valid for a script tab: scoped to it, or unscoped (`*.js`). */
export function snippetsForScope(snippets: WorkspaceSnippet[], scope: SnippetScope): WorkspaceSnippet[] {
  return snippets.filter((item) => item.scope === scope || item.scope === "any");
}

/** Append snippet code to an existing script with a provenance comment. */
export function insertSnippetIntoScript(current: string, snippet: Pick<WorkspaceSnippet, "id" | "content">): string {
  const body = snippet.content.trim();
  const block = `// snippet: ${snippet.id}\n${body}`;
  return current.trim() ? `${current.trim()}\n\n${block}\n` : `${block}\n`;
}

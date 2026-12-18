import { useCallback, useEffect, useState } from "react";
import { FolderGit2, Plus, RefreshCw, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useT } from "@/hooks/useLocale";
import { toast } from "@/lib/toast";
import {
  activeSnippetRoot,
  insertSnippetIntoScript,
  listWorkspaceSnippets,
  saveWorkspaceSnippet,
  snippetsForScope,
  type SnippetScope,
  type WorkspaceSnippet,
} from "@/lib/workspace-snippets";
import { cn } from "@/lib/utils";

type WorkspaceSnippetsPanelProps = {
  scope: SnippetScope;
  /** Current script text — used by “save as snippet”. */
  script: string;
  onChangeScript: (next: string) => void;
  className?: string;
};

/** Shared `snippets/*.pre.js` / `*.test.js` from the attached Git workspace: list, insert, save. */
export function WorkspaceSnippetsPanel({
  scope,
  script,
  onChangeScript,
  className,
}: WorkspaceSnippetsPanelProps) {
  const t = useT();
  const root = activeSnippetRoot();
  const [snippets, setSnippets] = useState<WorkspaceSnippet[]>([]);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    if (!root) {
      setSnippets([]);
      return;
    }
    setLoading(true);
    try {
      setSnippets(snippetsForScope(await listWorkspaceSnippets(root), scope));
    } catch (error) {
      toast.error(t("snippets.workspace.loadFailed"), error instanceof Error ? error.message : undefined);
    } finally {
      setLoading(false);
    }
  }, [root, scope, t]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const saveCurrent = async () => {
    if (!root || !script.trim()) return;
    const name = window.prompt(t("snippets.workspace.namePrompt"))?.trim();
    if (!name) return;
    try {
      const saved = await saveWorkspaceSnippet(root, name, scope, script);
      toast.success(t("snippets.workspace.saved"), saved.id);
      await refresh();
    } catch (error) {
      toast.error(t("snippets.workspace.saveFailed"), error instanceof Error ? error.message : undefined);
    }
  };

  return (
    <section className={cn("rounded-lg border border-border bg-card p-4", className)}>
      <div className="mb-3 flex items-center justify-between gap-2">
        <p className="flex items-center gap-2 text-sm font-medium">
          <FolderGit2 className="size-4 text-muted-foreground" />
          {t("snippets.workspace.title")}
        </p>
        <div className="flex items-center gap-1">
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-7"
            disabled={!root || loading}
            aria-label={t("snippets.workspace.refresh")}
            title={t("snippets.workspace.refresh")}
            onClick={() => void refresh()}
          >
            <RefreshCw className={cn("size-3.5", loading && "animate-spin")} />
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-7"
            disabled={!root || !script.trim()}
            aria-label={t("snippets.workspace.saveCurrent")}
            title={t("snippets.workspace.saveCurrent")}
            onClick={() => void saveCurrent()}
          >
            <Save className="size-3.5" />
          </Button>
        </div>
      </div>

      {!root ? (
        <p className="text-xs text-muted-foreground">{t("snippets.workspace.noWorkspace")}</p>
      ) : snippets.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("snippets.workspace.empty")}</p>
      ) : (
        <ul className="max-h-[220px] space-y-1.5 overflow-auto pr-1">
          {snippets.map((snippet) => (
            <li key={snippet.id}>
              <button
                type="button"
                className="group flex w-full items-center gap-2 rounded-md border border-border bg-background/60 px-2 py-1.5 text-left hover:bg-muted/50"
                title={t("snippets.workspace.insert", { name: snippet.name })}
                onClick={() => onChangeScript(insertSnippetIntoScript(script, snippet))}
              >
                <Plus className="size-3.5 shrink-0 text-muted-foreground group-hover:text-foreground" />
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-mono text-[12px]">{snippet.name}</span>
                  <span className="block truncate text-[10px] text-muted-foreground">{snippet.id}</span>
                </span>
                <span
                  className={cn(
                    "shrink-0 rounded px-1.5 py-0.5 text-[10px] uppercase tracking-wide",
                    snippet.origin === "shared"
                      ? "bg-primary/10 text-primary"
                      : "bg-muted text-muted-foreground",
                  )}
                >
                  {t(
                    snippet.origin === "shared"
                      ? "snippets.workspace.origin.shared"
                      : "snippets.workspace.origin.local",
                  )}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

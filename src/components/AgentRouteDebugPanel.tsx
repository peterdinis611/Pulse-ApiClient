import { useState } from "react";
import { Route as RouteIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Panel, PanelBody, PanelHeader } from "@/components/ui/panel";
import { useT } from "@/hooks/useLocale";
import { routeAgentInputAsync, type AgentIntent } from "@/lib/agent-router";
import { toast } from "@/lib/toast";

type AgentRouteDebugPanelProps = {
  /** Last text the user sent in chat — one click to re-route it. */
  lastInput?: string;
};

/** Dry-run of pulse-core `route_agent`: shows the classified intent, never executes it. */
export function AgentRouteDebugPanel({ lastInput }: AgentRouteDebugPanelProps) {
  const t = useT();
  const [input, setInput] = useState("");
  const [intent, setIntent] = useState<AgentIntent | null>(null);
  const [routedInput, setRoutedInput] = useState("");
  const [busy, setBusy] = useState(false);

  const route = async (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed || busy) return;
    setBusy(true);
    try {
      setIntent(await routeAgentInputAsync(trimmed));
      setRoutedInput(trimmed);
    } catch (error) {
      setIntent(null);
      toast.error("Route failed", error instanceof Error ? error.message : undefined);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel className="mt-4" data-testid="agent-route-debug">
      <PanelHeader
        label="DEBUG"
        title={t("agent.route.title")}
        actions={
          <span className="rounded border border-amber-500/35 bg-amber-500/5 px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-amber-700 dark:text-amber-300">
            {t("agent.route.noExecute")}
          </span>
        }
      />
      <PanelBody className="space-y-3">
        <p className="text-[12px] text-muted-foreground">{t("agent.route.description")}</p>
        <form
          className="flex flex-wrap items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            void route(input);
          }}
        >
          <Input
            className="min-w-[240px] flex-1 font-mono text-[12px]"
            value={input}
            placeholder={t("agent.route.placeholder")}
            onChange={(event) => setInput(event.target.value)}
          />
          <Button type="submit" size="sm" disabled={busy || !input.trim()}>
            <RouteIcon className="size-3.5" />
            {t("agent.route.run")}
          </Button>
          {lastInput && (
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() => {
                setInput(lastInput);
                void route(lastInput);
              }}
            >
              {t("agent.route.fromLast")}
            </Button>
          )}
        </form>

        {intent ? (
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2 text-[12px]">
              <span className="text-muted-foreground">{t("agent.route.kind")}</span>
              <code className="rounded bg-primary/10 px-1.5 py-0.5 font-mono font-semibold text-primary">
                {intent.kind}
              </code>
              <span className="min-w-0 truncate font-mono text-muted-foreground">{routedInput}</span>
            </div>
            <pre className="max-h-56 overflow-auto rounded-md border border-border bg-muted/30 p-2 font-mono text-[11px] leading-relaxed">
              {JSON.stringify(intent, null, 2)}
            </pre>
          </div>
        ) : (
          <p className="text-[12px] text-muted-foreground">{t("agent.route.empty")}</p>
        )}
      </PanelBody>
    </Panel>
  );
}

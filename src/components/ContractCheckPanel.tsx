import { useEffect, useMemo, useState } from "react";
import { ShieldAlert, ShieldCheck } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useT } from "@/hooks/useLocale";
import { checkResponseContract, type ResponseContractReport } from "@/lib/contract";
import { toast } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { ApiRequest, HttpResponse } from "@/types";

const NO_BASELINE = "__none__";

type ContractCheckPanelProps = {
  request: ApiRequest;
  response: HttpResponse | null;
  className?: string;
};

/** Last response vs `responseSchema` (OpenAPI) and/or a saved example — runs in pulse-core. */
export function ContractCheckPanel({ request, response, className }: ContractCheckPanelProps) {
  const t = useT();
  const examples = request.examples ?? [];
  const hasSchema = Boolean(request.responseSchema?.trim());
  const successExamples = useMemo(
    () => examples.filter((item) => item.response.status >= 200 && item.response.status < 300),
    [examples],
  );
  const [baselineId, setBaselineId] = useState<string>(NO_BASELINE);
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<ResponseContractReport | null>(null);

  // Default to the first 2xx example once, so “compare to example” is one click.
  useEffect(() => {
    if (baselineId === NO_BASELINE && successExamples[0]) setBaselineId(successExamples[0].id);
  }, [baselineId, successExamples]);

  useEffect(() => {
    setReport(null);
  }, [response, baselineId]);

  const baseline = examples.find((item) => item.id === baselineId) ?? null;
  const canRun = Boolean(response && (hasSchema || baseline));

  const run = async () => {
    if (!response) {
      toast.info(t("contract.noResponse"));
      return;
    }
    setRunning(true);
    try {
      setReport(
        await checkResponseContract({
          body: response.body,
          schema: request.responseSchema,
          baseline: baseline?.response.body,
        }),
      );
    } catch (error) {
      setReport(null);
      toast.error(t("contract.failed"), error instanceof Error ? error.message : undefined);
    } finally {
      setRunning(false);
    }
  };

  const issueCount = report ? report.schemaErrors.length + report.breakingChanges.length : 0;

  return (
    <section className={cn("rounded-lg border border-border bg-card p-4", className)}>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="flex items-center gap-2 text-sm font-medium">
            {report && !report.ok ? (
              <ShieldAlert className="size-4 text-destructive" />
            ) : (
              <ShieldCheck
                className={cn("size-4", report?.ok ? "text-success" : "text-muted-foreground")}
              />
            )}
            {t("contract.title")}
          </p>
          <p className="mt-0.5 text-xs text-muted-foreground">{t("contract.description")}</p>
        </div>
        <Button type="button" size="sm" disabled={!canRun || running} onClick={() => void run()}>
          {running ? t("contract.running") : t("contract.run")}
        </Button>
      </div>

      <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-xs">
        <span
          className={cn(
            "rounded px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wide",
            hasSchema ? "bg-success/15 text-success" : "bg-muted text-muted-foreground",
          )}
        >
          {hasSchema ? t("contract.schema.set") : t("contract.schema.none")}
        </span>
        <label className="flex items-center gap-2 text-muted-foreground">
          {t("contract.baseline")}
          <select
            className="h-7 max-w-[200px] rounded-md border border-border bg-background px-2 text-xs text-foreground"
            value={baselineId}
            onChange={(event) => setBaselineId(event.target.value)}
          >
            <option value={NO_BASELINE}>{t("contract.baseline.none")}</option>
            {examples.map((example) => (
              <option key={example.id} value={example.id}>
                {example.name} ({example.response.status})
              </option>
            ))}
          </select>
        </label>
      </div>

      {!response && <p className="mt-3 text-xs text-muted-foreground">{t("contract.noResponse")}</p>}
      {response && !canRun && (
        <p className="mt-3 text-xs text-muted-foreground">{t("contract.nothing")}</p>
      )}

      {report && (
        <div className="mt-3 space-y-2">
          <p
            className={cn(
              "rounded-md px-2.5 py-1.5 text-[13px] font-medium",
              report.ok ? "bg-success/10 text-success" : "bg-destructive/10 text-destructive",
            )}
          >
            {report.ok ? t("contract.pass") : t("contract.fail", { count: issueCount })}
          </p>
          {report.schemaErrors.length > 0 && (
            <IssueList label={t("contract.schemaErrors")} items={report.schemaErrors} />
          )}
          {report.breakingChanges.length > 0 && (
            <IssueList label={t("contract.breaking")} items={report.breakingChanges} />
          )}
        </div>
      )}
    </section>
  );
}

function IssueList({ label, items }: { label: string; items: string[] }) {
  return (
    <div>
      <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
        {label}
      </p>
      <ul className="mt-1 max-h-40 space-y-1 overflow-auto font-mono text-[12px] text-destructive">
        {items.map((item, index) => (
          <li key={`${item}-${index}`} className="break-all">
            {item}
          </li>
        ))}
      </ul>
    </div>
  );
}

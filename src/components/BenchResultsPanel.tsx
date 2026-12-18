import { createPortal } from "react-dom";
import { Gauge, X } from "lucide-react";
import type { BenchReport } from "@/lib/bench-runner";
import { formatMs, formatSuccessRate } from "@/lib/bench-runner";
import { Button } from "@/components/ui/button";
import { TooltipIconButton } from "@/components/TooltipIconButton";
import { ScrollAreaWithTop } from "@/components/ui/scroll-area-with-top";
import { cn } from "@/lib/utils";

type BenchResultsPanelProps = {
  report: BenchReport;
  onClose: () => void;
  onRunAgain?: () => void;
};

function StatCard({
  label,
  value,
  hint,
  accent,
}: {
  label: string;
  value: string;
  hint?: string;
  accent?: boolean;
}) {
  return (
    <div
      className={cn(
        "rounded-lg border px-3 py-2.5",
        accent
          ? "border-primary/35 bg-primary/8"
          : "border-border/80 bg-muted/25",
      )}
    >
      <p className="font-mono text-[10px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
        {label}
      </p>
      <p className={cn("mt-1 text-lg font-semibold tracking-tight", accent && "text-primary")}>
        {value}
      </p>
      {hint ? <p className="mt-0.5 text-[11px] text-muted-foreground">{hint}</p> : null}
    </div>
  );
}

export function BenchResultsPanel({ report, onClose, onRunAgain }: BenchResultsPanelProps) {
  const timing = report.timing ?? {
    count: 0,
    minMs: 0,
    maxMs: 0,
    meanMs: 0,
    stddevMs: 0,
    p50Ms: 0,
    p95Ms: 0,
    p99Ms: 0,
  };
  const totals = report.runTotals ?? timing;

  return createPortal(
    <div className="fixed inset-0 z-50 flex bg-black/40" onClick={onClose} role="presentation">
      <div
        className="flex h-full w-full min-w-0 flex-col overflow-hidden bg-card text-card-foreground"
        onClick={(event) => event.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-labelledby="bench-results-title"
      >
        <header className="shrink-0 border-b border-border px-5 py-4">
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <p className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                <Gauge className="size-3.5 text-primary" />
                Collection bench
              </p>
              <h2 id="bench-results-title" className="truncate text-lg font-semibold">
                {report.collectionName ?? "Bench"}
              </h2>
              <p className="mt-1 text-[12px] text-muted-foreground">
                {report.repeats} run{report.repeats === 1 ? "" : "s"}
                {report.folderPath ? ` · ${report.folderPath}` : ""}
                {" · "}
                {report.ok ? "within expectations" : `${report.failedRuns} failed run(s)`}
              </p>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              {onRunAgain ? (
                <Button type="button" variant="outline" size="sm" onClick={onRunAgain}>
                  Run again
                </Button>
              ) : null}
              <Button type="button" variant="outline" size="sm" onClick={onClose}>
                Close
              </Button>
              <TooltipIconButton
                variant="ghost"
                size="icon"
                className="size-8"
                label="Close"
                onClick={onClose}
              >
                <X className="size-4" />
              </TooltipIconButton>
            </div>
          </div>
        </header>

        <ScrollAreaWithTop className="min-h-0 flex-1">
          <div className="space-y-5 px-5 py-4">
            <section className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
              <StatCard label="p50" value={formatMs(timing.p50Ms)} hint="Median step latency" accent />
              <StatCard label="p95" value={formatMs(timing.p95Ms)} hint="Tail step latency" accent />
              <StatCard label="Mean" value={formatMs(timing.meanMs)} hint={`σ ${formatMs(timing.stddevMs)}`} />
              <StatCard
                label="Success"
                value={formatSuccessRate(report.successRate)}
                hint={`${report.failedRuns}/${report.repeats} failed`}
              />
            </section>

            <section className="grid gap-2 sm:grid-cols-3">
              <StatCard label="Run total p50" value={formatMs(totals.p50Ms)} />
              <StatCard label="Run total p95" value={formatMs(totals.p95Ms)} />
              <StatCard
                label="Range"
                value={`${formatMs(timing.minMs)} – ${formatMs(timing.maxMs)}`}
                hint={`${timing.count} step sample(s)`}
              />
            </section>

            <section>
              <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                Per-run summary
              </h3>
              <ul className="divide-y divide-border overflow-hidden rounded-lg border border-border">
                {(report.runs ?? []).map((run, index) => {
                  const passed = Number(run.passed ?? 0);
                  const failed = Number(run.failed ?? 0);
                  const httpErrors = Number(run.httpErrors ?? 0);
                  const bad = failed > 0 || httpErrors > 0;
                  return (
                    <li
                      key={`bench-run-${index}`}
                      className="flex items-center justify-between gap-3 px-3 py-2 text-[13px]"
                    >
                      <span className="font-mono text-[11px] text-muted-foreground">
                        #{String(index + 1).padStart(2, "0")}
                      </span>
                      <span className={cn("font-medium", bad ? "text-destructive" : "text-foreground")}>
                        {bad ? "Failed" : "OK"}
                      </span>
                      <span className="text-muted-foreground">
                        {passed} passed · {failed} failed
                        {httpErrors > 0 ? ` · ${httpErrors} HTTP` : ""}
                      </span>
                    </li>
                  );
                })}
              </ul>
            </section>
          </div>
        </ScrollAreaWithTop>
      </div>
    </div>,
    document.body,
  );
}

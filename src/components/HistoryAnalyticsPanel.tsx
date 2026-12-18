import { useMemo } from "react";
import { Activity } from "lucide-react";
import { Panel, PanelBody, PanelHeader } from "@/components/ui/panel";
import { useT } from "@/hooks/useLocale";
import {
  formatMs,
  formatPercent,
  summarizeHistory,
  type EndpointStat,
} from "@/lib/history-analytics";
import { cn } from "@/lib/utils";
import type { HistoryEntry } from "@/types";

const SPARK_MAX = 60;

/** Latency + fail-rate summary computed from recent history (no extra IPC). */
export function HistoryAnalyticsPanel({ entries }: { entries: HistoryEntry[] }) {
  const t = useT();
  const summary = useMemo(() => summarizeHistory(entries), [entries]);
  const series = summary.series.slice(-SPARK_MAX);
  const peak = Math.max(1, ...series.map((item) => item.elapsedMs));

  return (
    <Panel data-testid="history-analytics">
      <PanelHeader
        label="HISTORY"
        title={t("history.analytics.title")}
        actions={
          summary.timed > 0 ? (
            <span className="text-[11px] text-muted-foreground">
              {t("history.analytics.window", { count: summary.timed })}
            </span>
          ) : undefined
        }
      />
      <PanelBody>
        {summary.timed === 0 ? (
          <p className="flex items-center gap-2 text-body text-muted-foreground">
            <Activity className="size-4" />
            {t("history.analytics.empty")}
          </p>
        ) : (
          <div className="grid gap-5 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]">
            <div className="space-y-4">
              <dl className="grid grid-cols-4 gap-3">
                <Metric
                  label={t("history.analytics.failRate")}
                  value={formatPercent(summary.failRate)}
                  tone={summary.failRate > 0.1 ? "danger" : summary.failRate > 0 ? "warn" : "ok"}
                />
                <Metric label={t("history.analytics.p50")} value={formatMs(summary.p50Ms)} />
                <Metric label={t("history.analytics.p95")} value={formatMs(summary.p95Ms)} />
                <Metric label={t("history.analytics.avg")} value={formatMs(summary.avgMs)} />
              </dl>
              <div
                className="flex h-14 items-end gap-px border-b border-border/70"
                role="img"
                aria-label={`${t("history.analytics.title")}: ${summary.failures}/${summary.timed}`}
              >
                {series.map((point) => (
                  <span
                    key={point.id}
                    title={`${formatMs(point.elapsedMs)}${point.failed ? " · failed" : ""}`}
                    className={cn(
                      "min-w-[3px] flex-1 rounded-t-[1px]",
                      point.failed ? "bg-destructive" : "bg-primary/55",
                    )}
                    style={{ height: `${Math.max(6, (point.elapsedMs / peak) * 100)}%` }}
                  />
                ))}
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
              <EndpointList
                title={t("history.analytics.slowest")}
                items={summary.slowest}
                value={(item) => formatMs(item.avgMs)}
                callsLabel={(count) => t("history.analytics.calls", { count })}
              />
              <EndpointList
                title={t("history.analytics.failing")}
                items={summary.mostFailing}
                value={(item) => `${item.failures}/${item.count}`}
                callsLabel={(count) => t("history.analytics.calls", { count })}
                danger
              />
            </div>
          </div>
        )}
      </PanelBody>
    </Panel>
  );
}

function Metric({
  label,
  value,
  tone = "ok",
}: {
  label: string;
  value: string;
  tone?: "ok" | "warn" | "danger";
}) {
  return (
    <div>
      <dt className="text-caption">{label}</dt>
      <dd
        className={cn(
          "mt-1 text-heading tabular-nums",
          tone === "danger" && "text-destructive",
          tone === "warn" && "text-warning",
        )}
      >
        {value}
      </dd>
    </div>
  );
}

function EndpointList({
  title,
  items,
  value,
  callsLabel,
  danger,
}: {
  title: string;
  items: EndpointStat[];
  value: (item: EndpointStat) => string;
  callsLabel: (count: number) => string;
  danger?: boolean;
}) {
  return (
    <div className="min-w-0">
      <p className="text-caption">{title}</p>
      {items.length === 0 ? (
        <p className="mt-1.5 text-[12px] text-muted-foreground">—</p>
      ) : (
        <ul className="mt-1.5 space-y-1.5">
          {items.map((item) => (
            <li key={item.key} className="flex items-baseline justify-between gap-2">
              <span className="min-w-0">
                <span className="block truncate font-mono text-[12px]" title={item.key}>
                  <span className="mr-1 text-[10px] font-semibold text-muted-foreground">
                    {item.method}
                  </span>
                  {item.path}
                </span>
                <span className="text-[10px] text-muted-foreground">{callsLabel(item.count)}</span>
              </span>
              <span
                className={cn(
                  "shrink-0 font-mono text-[12px] tabular-nums",
                  danger && "text-destructive",
                )}
              >
                {value(item)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

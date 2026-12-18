import { useMemo } from "react";
import { Activity } from "lucide-react";
import { Panel, PanelBody, PanelHeader } from "@/components/ui/panel";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { useT } from "@/hooks/useLocale";
import {
  compactEndpointPaths,
  formatMs,
  formatPercent,
  summarizeHistory,
  type EndpointStat,
  type StatusBucket,
} from "@/lib/history-analytics";
import { cn } from "@/lib/utils";
import type { HistoryEntry } from "@/types";

const SPARK_MAX = 80;
const STATUS_ORDER: StatusBucket[] = ["2xx", "3xx", "4xx", "5xx", "err"];

type HistoryAnalyticsPanelProps = {
  entries: HistoryEntry[];
  onOpenEntry?: (entry: HistoryEntry) => void;
  onFilterEndpoint?: (query: string) => void;
};

/** Latency + fail-rate summary computed from recent history (no extra IPC). */
export function HistoryAnalyticsPanel({
  entries,
  onOpenEntry,
  onFilterEndpoint,
}: HistoryAnalyticsPanelProps) {
  const t = useT();
  const byId = useMemo(() => new Map(entries.map((entry) => [entry.id, entry])), [entries]);
  const summary = useMemo(() => summarizeHistory(entries), [entries]);
  const series = summary.series.slice(-SPARK_MAX);
  const peak = Math.max(1, ...series.map((item) => item.elapsedMs));
  const pathLabels = useMemo(() => {
    const paths = [
      ...summary.slowest.map((item) => item.path),
      ...summary.mostFailing.map((item) => item.path),
    ];
    return compactEndpointPaths(paths);
  }, [summary.slowest, summary.mostFailing]);

  const openById = (id: string) => {
    const entry = byId.get(id);
    if (entry) onOpenEntry?.(entry);
  };

  const statusChips = STATUS_ORDER.filter((bucket) => summary.statusCounts[bucket] > 0);

  return (
    <Panel data-testid="history-analytics">
      <PanelHeader
        label="HISTORY"
        title={t("history.analytics.title")}
        actions={
          summary.timed > 0 ? (
            <span className="text-[11px] text-muted-foreground">
              {t("history.analytics.window", { count: summary.timed })}
              {summary.failures > 0
                ? ` · ${t("history.analytics.failuresOf", {
                    failed: summary.failures,
                    total: summary.timed,
                  })}`
                : ""}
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
          <div className="grid gap-5 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
            <div className="space-y-4">
              <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <Metric
                  label={t("history.analytics.failRate")}
                  value={formatPercent(summary.failRate)}
                  hint={
                    summary.failures > 0
                      ? t("history.analytics.failuresOf", {
                          failed: summary.failures,
                          total: summary.timed,
                        })
                      : undefined
                  }
                  tone={summary.failRate > 0.1 ? "danger" : summary.failRate > 0 ? "warn" : "ok"}
                />
                <Metric label={t("history.analytics.p50")} value={formatMs(summary.p50Ms)} />
                <Metric
                  label={t("history.analytics.p95")}
                  value={formatMs(summary.p95Ms)}
                  hint={`max ${formatMs(summary.maxMs)}`}
                />
                <Metric label={t("history.analytics.avg")} value={formatMs(summary.avgMs)} />
              </dl>

              {statusChips.length > 0 && (
                <div className="flex flex-wrap gap-1.5" aria-label={t("history.analytics.statusMix")}>
                  {statusChips.map((bucket) => (
                    <span
                      key={bucket}
                      className={cn(
                        "rounded-md px-1.5 py-0.5 font-mono text-[10px] tabular-nums",
                        bucket === "2xx" && "bg-success/15 text-success",
                        bucket === "3xx" && "bg-muted text-muted-foreground",
                        bucket === "4xx" && "bg-warning/15 text-warning",
                        (bucket === "5xx" || bucket === "err") && "bg-destructive/15 text-destructive",
                      )}
                    >
                      {bucket} {summary.statusCounts[bucket]}
                    </span>
                  ))}
                </div>
              )}

              <TooltipProvider delayDuration={200}>
                <div
                  className="flex h-16 items-end gap-px border-b border-border/70"
                  role="img"
                  aria-label={`${t("history.analytics.title")}: ${summary.failures}/${summary.timed}`}
                >
                  {series.map((point) => {
                    const interactive = Boolean(onOpenEntry);
                    const barClass = cn(
                      "min-w-[3px] flex-1 rounded-t-[1px] transition-opacity",
                      point.failed ? "bg-destructive" : "bg-primary/55",
                      interactive && "cursor-pointer opacity-85 hover:opacity-100 focus-visible:opacity-100",
                      !interactive && "pointer-events-none",
                    );
                    const barStyle = { height: `${Math.max(8, (point.elapsedMs / peak) * 100)}%` };
                    const label = `${point.method} ${point.path} · ${point.status} · ${formatMs(point.elapsedMs)}`;

                    if (!interactive) {
                      return (
                        <span
                          key={point.id}
                          className={barClass}
                          style={barStyle}
                          title={label}
                        />
                      );
                    }

                    return (
                      <Tooltip key={point.id}>
                        <TooltipTrigger asChild>
                          <button
                            type="button"
                            onClick={() => openById(point.id)}
                            className={barClass}
                            style={barStyle}
                            aria-label={label}
                          />
                        </TooltipTrigger>
                        <TooltipContent side="top" className="max-w-[260px]">
                          <p className="font-mono text-[11px]">
                            {point.method} {point.path}
                          </p>
                          <p className="mt-0.5 text-[11px] text-muted-foreground">
                            {point.status || "err"} · {formatMs(point.elapsedMs)}
                            {point.failed ? ` · ${t("history.analytics.failed")}` : ""}
                          </p>
                        </TooltipContent>
                      </Tooltip>
                    );
                  })}
                </div>
              </TooltipProvider>
              {onOpenEntry && (
                <p className="text-[10px] text-muted-foreground">{t("history.analytics.sparkHint")}</p>
              )}
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
              <EndpointList
                title={t("history.analytics.slowest")}
                items={summary.slowest}
                pathLabels={pathLabels}
                value={(item) => formatMs(item.p95Ms)}
                detail={(item) =>
                  t("history.analytics.slowDetail", {
                    avg: formatMs(item.avgMs),
                    count: item.count,
                  })
                }
                onOpen={onOpenEntry ? (item) => openById(item.latestId) : undefined}
                onFilter={
                  onFilterEndpoint
                    ? (item) => onFilterEndpoint(`${item.method} ${item.path}`)
                    : undefined
                }
              />
              <EndpointList
                title={t("history.analytics.failing")}
                items={summary.mostFailing}
                pathLabels={pathLabels}
                value={(item) => `${item.failures}/${item.count}`}
                detail={(item) => formatPercent(item.failures / item.count)}
                danger
                onOpen={onOpenEntry ? (item) => openById(item.latestId) : undefined}
                onFilter={
                  onFilterEndpoint
                    ? (item) => onFilterEndpoint(`${item.method} ${item.path}`)
                    : undefined
                }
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
  hint,
  tone = "ok",
}: {
  label: string;
  value: string;
  hint?: string;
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
      {hint ? <p className="mt-0.5 text-[10px] tabular-nums text-muted-foreground">{hint}</p> : null}
    </div>
  );
}

function EndpointList({
  title,
  items,
  pathLabels,
  value,
  detail,
  danger,
  onOpen,
  onFilter,
}: {
  title: string;
  items: EndpointStat[];
  pathLabels: Map<string, string>;
  value: (item: EndpointStat) => string;
  detail: (item: EndpointStat) => string;
  danger?: boolean;
  onOpen?: (item: EndpointStat) => void;
  onFilter?: (item: EndpointStat) => void;
}) {
  return (
    <div className="min-w-0">
      <p className="text-caption">{title}</p>
      {items.length === 0 ? (
        <p className="mt-1.5 text-[12px] text-muted-foreground">—</p>
      ) : (
        <ul className="mt-1.5 space-y-1.5">
          {items.map((item) => {
            const label = pathLabels.get(item.path) ?? item.path;
            const interactive = Boolean(onOpen || onFilter);
            const body = (
              <>
                <span className="min-w-0">
                  <span className="block truncate font-mono text-[12px]" title={item.key}>
                    <span className="mr-1 text-[10px] font-semibold text-muted-foreground">
                      {item.method}
                    </span>
                    {label}
                  </span>
                  <span className="text-[10px] text-muted-foreground">{detail(item)}</span>
                </span>
                <span
                  className={cn(
                    "shrink-0 font-mono text-[12px] tabular-nums",
                    danger && "text-destructive",
                  )}
                >
                  {value(item)}
                </span>
              </>
            );

            return (
              <li key={item.key}>
                {interactive ? (
                  <button
                    type="button"
                    className="flex w-full items-baseline justify-between gap-2 rounded-md px-1 py-0.5 text-left transition-colors hover:bg-accent/60"
                    onClick={() => (onFilter ? onFilter(item) : onOpen?.(item))}
                    onDoubleClick={() => onOpen?.(item)}
                    title={item.key}
                  >
                    {body}
                  </button>
                ) : (
                  <div className="flex items-baseline justify-between gap-2">{body}</div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

import { useEffect, useMemo, useState } from "react";
import { BookmarkPlus, Copy, Download, Send } from "lucide-react";
import { shallowEqualAppSlice, useAppActions, useAppSelector } from "@/machines";
import { selectActiveEnvironment, selectActiveTab } from "@/machines/appMachine";
import { downloadBytes } from "@/lib/download";
import { formatModShortcut, PULSE_HOTKEYS } from "@/lib/hotkeys";
import { formatBytes } from "@/lib/helpers";
import { toast } from "@/lib/toast";
import { parseGraphqlResponse } from "@/lib/graphql";
import { prettyMaybeJson, unifiedLineDiff } from "@/lib/line-diff";
import { statusBadgeClass } from "@/lib/method-colors";
import {
  defaultResponseBodyFormat,
  decodeResponseBytes,
  formatResponseBody,
  responseMimeType,
  suggestedDownloadFilename,
  type ResponseBodyFormat,
} from "@/lib/response-body";
import { buildJsonTree, parseJsonBody } from "@/lib/json-path";
import { variableTemplate } from "@/lib/env";
import { responseTotalMs } from "@/lib/timing";
import { cn } from "@/lib/utils";
import { EmptyState } from "@/components/EmptyState";
import { JsonTree } from "@/components/JsonTree";
import {
  previewKindForResponse,
  ResponseMediaPreview,
} from "@/components/ResponseMediaPreview";
import { TestResultsList } from "@/components/TestResultsList";
import { TimingWaterfall } from "@/components/TimingWaterfall";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ScrollAreaWithTop } from "@/components/ui/scroll-area-with-top";
import { ContractCheckPanel } from "@/components/ContractCheckPanel";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";

/** Cap pretty/raw text and tree size so huge payloads cannot freeze the UI. */
const MAX_BODY_CHARS = 400_000;
const MAX_DIFF_CHARS = 120_000;
const MAX_JSON_TREE_CHARS = 200_000;

export function ResponsePanel() {
  const slice = useAppSelector((state) => {
    const tab = selectActiveTab(state.context);
    const activeEnvironment = selectActiveEnvironment(state.context);
    return {
      request: tab?.request ?? null,
      response: tab?.response ?? null,
      error: tab?.error ?? null,
      loading: tab?.loading ?? false,
      testResults: tab?.testResults ?? null,
      activeEnvironmentName: activeEnvironment?.name ?? null,
      hasActiveEnvironment: activeEnvironment != null,
    };
  }, shallowEqualAppSlice);
  const { saveResponseExample, upsertEnvironmentVariable } = useAppActions();
  const { request, response, error, loading, testResults, activeEnvironmentName, hasActiveEnvironment } =
    slice;
  const [view, setView] = useState<"body" | "headers" | "tests" | "timing" | "diff">("body");
  const [bodyFormat, setBodyFormat] = useState<ResponseBodyFormat>("pretty");
  const [diffExampleId, setDiffExampleId] = useState<string>("");
  const [forceFullBody, setForceFullBody] = useState(false);

  const previewKind = useMemo(
    () => (response ? previewKindForResponse(response) : "text"),
    [response],
  );
  const isMediaPreview =
    previewKind === "image" || previewKind === "pdf" || previewKind === "excel";

  const [formattedBody, setFormattedBody] = useState<{
    text: string;
    jsonValid: boolean | null;
  }>({ text: "", jsonValid: null });
  const [diffRows, setDiffRows] = useState<Array<{ kind: "same" | "add" | "del"; text: string }>>(
    [],
  );

  useEffect(() => {
    let cancelled = false;
    if (!response || view !== "body") {
      setFormattedBody({ text: "", jsonValid: null });
      return;
    }
    void formatResponseBody(response.body, response.contentType, bodyFormat).then((next) => {
      if (!cancelled) setFormattedBody(next);
    });
    return () => {
      cancelled = true;
    };
  }, [bodyFormat, response, view]);

  const bodyTruncated =
    !forceFullBody && formattedBody.text.length > MAX_BODY_CHARS
      ? `${formattedBody.text.slice(0, MAX_BODY_CHARS)}\n… truncated (${formattedBody.text.length.toLocaleString()} chars)`
      : formattedBody.text;
  const body = bodyTruncated;
  const bodyWasTruncated = !forceFullBody && formattedBody.text.length > MAX_BODY_CHARS;

  const graphqlErrors = useMemo(
    () =>
      view !== "body" || response?.bodyEncoding === "base64"
        ? []
        : (parseGraphqlResponse(response?.body ?? "")?.errors ?? []),
    [response, view],
  );

  const examples = request?.examples ?? [];
  useEffect(() => {
    let cancelled = false;
    if (view !== "diff" || !response) {
      setDiffRows([]);
      return;
    }
    const example = examples.find((item) => item.id === diffExampleId) ?? examples[0] ?? null;
    if (!example) {
      setDiffRows([]);
      return;
    }
    void (async () => {
      try {
        const left = await prettyMaybeJson(example.response.body);
        const right = await prettyMaybeJson(response.body);
        const rows =
          left.length + right.length > MAX_DIFF_CHARS * 2
            ? await unifiedLineDiff(left.slice(0, MAX_DIFF_CHARS), right.slice(0, MAX_DIFF_CHARS))
            : await unifiedLineDiff(left, right);
        if (!cancelled) setDiffRows(rows.slice(0, 2_000));
      } catch {
        if (!cancelled) setDiffRows([]);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [diffExampleId, examples, response, view]);

  const jsonTree = useMemo(() => {
    if (view !== "body") return null;
    if (bodyFormat !== "pretty" && bodyFormat !== "json") return null;
    if (!response || response.bodyEncoding === "base64") return null;
    if (response.body.length > MAX_JSON_TREE_CHARS) return null;
    const parsed = parseJsonBody(response.body);
    return parsed === undefined ? null : buildJsonTree(parsed);
  }, [bodyFormat, response, view]);

  const scrollResetKey = useMemo(
    () =>
      `${response?.requestId ?? "none"}-${response?.elapsedMs ?? 0}-${bodyFormat}-${loading ? "loading" : "idle"}`,
    [bodyFormat, loading, response?.elapsedMs, response?.requestId],
  );

  useEffect(() => {
    if (!response) return;
    setForceFullBody(false);
    setBodyFormat(
      defaultResponseBodyFormat(response.body, response.contentType, response.bodyEncoding),
    );
  }, [response?.body, response?.bodyEncoding, response?.contentType, response?.requestId]);

  useEffect(() => {
    if (testResults && testResults.failed > 0) {
      setView("tests");
    }
  }, [testResults]);

  const copyBody = async () => {
    if (!response) return;
    if (response.bodyEncoding === "base64") {
      toast.info("Binary body", "Use Download to save the file.");
      return;
    }
    if (!body) return;
    await navigator.clipboard.writeText(body);
    toast.success("Copied to clipboard");
  };

  const downloadBody = () => {
    if (!response) return;
    const bytes = decodeResponseBytes(response);
    const mime = responseMimeType(response.contentType, previewKind);
    const filename = suggestedDownloadFilename(response.contentType, previewKind);
    downloadBytes(bytes, mime, filename);
    toast.success("Download started", filename);
  };

  const contentTypeShort = response?.contentType?.split(";")[0]?.trim() ?? null;

  return (
    <section className="flex h-full min-h-0 flex-col bg-surface-1/30">
      <div className="response-toolbar">
        <div className="flex min-w-0 items-center gap-2 overflow-hidden">
          <span className="text-caption shrink-0">Response</span>
          {response && !loading && (
            <>
              <span
                className={cn(
                  "shrink-0 rounded-md border px-1.5 py-0.5 font-mono text-[11px] font-medium",
                  statusBadgeClass(response.status),
                )}
              >
                {response.status}
              </span>
              <span className="truncate font-mono text-[11px] text-muted-foreground">
                {response.statusText && (
                  <span className="mr-1.5 text-foreground/80">{response.statusText}</span>
                )}
                {response.fromCache ? "cached" : `${responseTotalMs(response)} ms`}
                {" · "}
                {formatBytes(response.sizeBytes)}
                {contentTypeShort && (
                  <span className="ml-1.5 text-muted-foreground/70">{contentTypeShort}</span>
                )}
              </span>
              {response.fromCache && response.cacheAgeMs != null && (
                <Badge variant="secondary" className="shrink-0 font-mono text-[11px]">
                  age {response.cacheAgeMs} ms
                </Badge>
              )}
              {graphqlErrors.length > 0 && (
                <Badge className="shrink-0 border-destructive/30 bg-destructive/10 font-mono text-[11px] text-destructive">
                  GraphQL {graphqlErrors.length} err
                </Badge>
              )}
              {testResults && testResults.total > 0 && (
                <Badge
                  className={cn(
                    "shrink-0 font-mono text-[11px]",
                    testResults.failed > 0
                      ? "border-destructive/30 bg-destructive/10 text-destructive"
                      : "status-badge-success",
                  )}
                >
                  {testResults.passed}/{testResults.total} tests
                </Badge>
              )}
            </>
          )}
        </div>

        {response && !loading && (
          <div className="flex shrink-0 items-center gap-1">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 text-muted-foreground"
              onClick={() => void copyBody()}
            >
              <Copy className="size-3.5" />
              Copy
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 text-muted-foreground"
              onClick={downloadBody}
            >
              <Download className="size-3.5" />
              Download
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 text-muted-foreground"
              onClick={() => saveResponseExample()}
            >
              <BookmarkPlus className="size-3.5" />
              Save example
            </Button>
            <div className="mx-1 h-4 w-px bg-border/60" />
            <Tabs value={view} onValueChange={(value) => setView(value as typeof view)}>
              <TabsList className="h-8 border-0 bg-transparent">
                <TabsTrigger value="body" className="h-7 px-2.5 text-xs">
                  Body
                </TabsTrigger>
                <TabsTrigger value="headers" className="h-7 px-2.5 text-xs">
                  Headers
                </TabsTrigger>
                <TabsTrigger value="timing" className="h-7 px-2.5 text-xs">
                  Timing
                </TabsTrigger>
                <TabsTrigger value="tests" className="h-7 px-2.5 text-xs">
                  Tests
                  {testResults && testResults.failed > 0 && (
                    <span className="ml-1 text-destructive">!</span>
                  )}
                </TabsTrigger>
                {examples.length > 0 && (
                  <TabsTrigger value="diff" className="h-7 px-2.5 text-xs">
                    Diff
                  </TabsTrigger>
                )}
              </TabsList>
            </Tabs>
          </div>
        )}
      </div>

      <ScrollAreaWithTop className="min-h-0 flex-1" resetKey={scrollResetKey}>
        <div className="p-4">
          {loading && (
            <div className="flex min-h-[180px] flex-col items-center justify-center gap-3 text-body text-muted-foreground">
              <div className="h-1 w-44 overflow-hidden rounded-full bg-muted">
                <div className="response-loading-bar h-full w-1/3 rounded-full bg-primary" />
              </div>
              Sending request…
            </div>
          )}

          {!loading && error && (
            <div className="rounded-lg border border-destructive/30 bg-destructive/10 p-4">
              <p className="text-body font-medium text-destructive">Request failed</p>
              <p className="mt-1 text-body text-destructive/90">{error}</p>
            </div>
          )}

          {!loading && !error && !response && (
            <EmptyState
              icon={Send}
              title="Waiting for a response"
              description={`Send with the button or press ${formatModShortcut(PULSE_HOTKEYS.send)}. The body, headers, and tests will land here.`}
            />
          )}

          {!loading && response && view === "body" && (
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <Tabs
                  value={bodyFormat}
                  onValueChange={(value) => setBodyFormat(value as ResponseBodyFormat)}
                >
                  <TabsList className="h-7 border border-border/60 bg-muted/30">
                    {isMediaPreview && (
                      <TabsTrigger value="preview" className="h-6 px-2 text-xs">
                        Preview
                      </TabsTrigger>
                    )}
                    <TabsTrigger value="pretty" className="h-6 px-2 text-xs">
                      Pretty
                    </TabsTrigger>
                    <TabsTrigger value="raw" className="h-6 px-2 text-xs">
                      Raw
                    </TabsTrigger>
                    {!isMediaPreview && (
                      <TabsTrigger value="json" className="h-6 px-2 text-xs">
                        JSON
                      </TabsTrigger>
                    )}
                  </TabsList>
                </Tabs>
                {bodyFormat === "json" && formattedBody.jsonValid === false && (
                  <span className="text-xs text-warning">Not valid JSON — showing raw text.</span>
                )}
                {jsonTree && (bodyFormat === "pretty" || bodyFormat === "json") && (
                  <span className="text-[11px] text-muted-foreground">
                    Click a key to set{" "}
                    {hasActiveEnvironment
                      ? `{{name}} in ${activeEnvironmentName}`
                      : "an environment variable"}
                  </span>
                )}
                {!jsonTree &&
                  (bodyFormat === "pretty" || bodyFormat === "json") &&
                  response.body.length > MAX_JSON_TREE_CHARS && (
                    <span className="text-[11px] text-muted-foreground">
                      JSON tree skipped for large body — use Raw or Pretty text
                    </span>
                  )}
              </div>

              {bodyWasTruncated && (
                <div className="flex items-center justify-between rounded-md border border-border/60 bg-muted/30 px-3 py-2 text-[11px] text-muted-foreground">
                  <span>Showing first {MAX_BODY_CHARS.toLocaleString()} characters</span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="h-7"
                    onClick={() => setForceFullBody(true)}
                  >
                    Render full body
                  </Button>
                </div>
              )}

              {bodyFormat === "preview" && isMediaPreview ? (
                <ResponseMediaPreview response={response} kind={previewKind} />
              ) : jsonTree && (bodyFormat === "pretty" || bodyFormat === "json") ? (
                <div className="ui-code-block">
                  <JsonTree
                    node={jsonTree}
                    onSetVariable={(name, value) => {
                      upsertEnvironmentVariable(name, value);
                      void navigator.clipboard.writeText(variableTemplate(name)).catch(() => undefined);
                    }}
                  />
                </div>
              ) : (
                <pre className="ui-code-block">
                  {bodyFormat === "raw" && response.bodyEncoding === "base64"
                    ? `(base64, ${response.sizeBytes.toLocaleString()} bytes)\n${body.slice(0, 4000)}${body.length > 4000 ? "…" : ""}`
                    : body || "(empty body)"}
                </pre>
              )}
            </div>
          )}

          {!loading && response && view === "headers" && (
            <div className="ui-panel divide-y divide-border/60">
              {response.headers.map((header) => (
                <div
                  key={`${header.key}-${header.value}`}
                  className="grid grid-cols-[200px_1fr] gap-4 px-4 py-2.5"
                >
                  <span className="font-mono text-[13px] text-muted-foreground">{header.key}</span>
                  <span className="break-all font-mono text-[13px] text-foreground">{header.value}</span>
                </div>
              ))}
            </div>
          )}

          {!loading && response && view === "timing" && <TimingWaterfall response={response} />}

          {!loading && response && view === "tests" && (
            <>
              {testResults ? (
                <TestResultsList results={testResults} />
              ) : (
                <EmptyState
                  title="No test results"
                  description="Add tests or a JSON Schema in the Tests tab, send the request, then click Run tests."
                />
              )}
              {request && <ContractCheckPanel className="mt-4" request={request} response={response} />}
            </>
          )}

          {!loading && response && view === "diff" && (
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <span className="text-xs text-muted-foreground">Compare current body to</span>
                <select
                  className="h-7 rounded-md border border-border bg-background px-2 text-xs"
                  value={diffExampleId || examples[0]?.id || ""}
                  onChange={(event) => setDiffExampleId(event.target.value)}
                >
                  {examples.map((example) => (
                    <option key={example.id} value={example.id}>
                      {example.name} ({example.response.status})
                    </option>
                  ))}
                </select>
                <span className="text-[11px] text-muted-foreground">red = example, green = current</span>
              </div>
              <pre className="ui-code-block">
                {diffRows.length === 0
                  ? "Save an example first, then diff the current response against it."
                  : diffRows.map((row, index) => (
                      <span
                        key={`${row.kind}-${index}`}
                        className={
                          row.kind === "add"
                            ? "block bg-success/15 text-success"
                            : row.kind === "del"
                              ? "block bg-destructive/15 text-destructive"
                              : "block text-muted-foreground"
                        }
                      >
                        {row.kind === "add" ? "+" : row.kind === "del" ? "-" : " "}
                        {row.text}
                      </span>
                    ))}
              </pre>
            </div>
          )}
        </div>
      </ScrollAreaWithTop>
    </section>
  );
}

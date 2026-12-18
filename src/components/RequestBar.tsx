import { useMemo, useRef, useState } from "react";
import {
  Braces,
  ClipboardCopy,
  Info,
  KeyRound,
  LoaderCircle,
  MoreHorizontal,
  Plug,
  Save,
  Send,
  Square,
  Unplug,
} from "lucide-react";
import { shallowEqualAppSlice, useAppActions, useAppSelector } from "@/machines";
import {
  selectActiveEnvironment,
  selectActiveTab,
  selectWorkspaceEnvironment,
} from "@/machines/appMachine";
import { canSendGraphqlRequest } from "@/lib/graphql";
import { isGrpcProtocol, isStreamProtocol, isWebSocketProtocol, isSseProtocol, SSE_METHODS } from "@/lib/protocol";
import { containsVariables, mergeVariableLayers } from "@/lib/env";
import { collectFolderVariables } from "@/lib/inherit";
import { prepareRequest } from "@/lib/http-client";
import { CODE_SNIPPETS, requestToSnippetAsync, type CodeSnippetId } from "@/lib/code-snippets";
import { resolveRequestForSend } from "@/lib/resolve-request";
import { findMissingSecrets, formatMissingSecrets } from "@/lib/missing-secrets";
import { useT } from "@/hooks/useLocale";
import { methodToneStyle } from "@/lib/method-colors";
import { VariableField } from "@/components/VariableField";
import { createRequest } from "@/lib/helpers";
import { defaultWebSocketSession } from "@/lib/protocol";
import { HTTP_METHODS } from "@/types";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { FolderSelect } from "@/components/FolderSelect";
import { curlToRequestAsync } from "@/lib/curl";
import { useHotkey } from "@tanstack/react-hotkeys";
import { formatModShortcut, PULSE_HOTKEYS } from "@/lib/hotkeys";
import { toast } from "@/lib/toast";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

export function RequestBar() {
  const slice = useAppSelector((state) => {
    const ctx = state.context;
    const tab = selectActiveTab(ctx);
    const activeEnvironment = selectActiveEnvironment(ctx);
    const workspaceEnvironment = selectWorkspaceEnvironment(ctx);
    const activeCollection =
      ctx.persisted.collectionGroups.find(
        (group) => group.id === (tab?.collectionId ?? ctx.persisted.activeCollectionId),
      ) ?? null;
    const variableEnvironment = mergeVariableLayers([
      ctx.persisted.globals,
      activeCollection?.variables,
      collectFolderVariables(activeCollection, tab?.folder),
      activeEnvironment?.variables,
      ctx.persisted.secrets,
    ]);
    return {
      request: tab?.request ?? createRequest(),
      loading: tab?.loading ?? false,
      ws: tab?.ws ?? defaultWebSocketSession(),
      activeCollectionId: ctx.persisted.activeCollectionId,
      collectionGroups: ctx.persisted.collectionGroups,
      activeEnvironment,
      variableEnvironment,
      globals: ctx.persisted.globals,
      workspaceEnvironment,
      tabCollectionId: tab?.collectionId ?? null,
      tabFolder: tab?.folder ?? null,
    };
  }, shallowEqualAppSlice);
  const {
    request,
    loading,
    ws,
    activeCollectionId,
    collectionGroups,
    activeEnvironment,
    variableEnvironment,
    globals,
    tabCollectionId,
    tabFolder,
  } = slice;
  const {
    cancelCurrentRequest,
    updateRequest,
    sendCurrentRequest,
    connectWebSocket,
    disconnectWebSocket,
    saveCurrentToCollection,
    openRequestTab,
    setActiveCollectionId,
  } = useAppActions();

  const t = useT();
  const [saveFolder, setSaveFolder] = useState<string | undefined>();
  const curlImportRef = useRef<HTMLInputElement>(null);

  const isWebSocket = isWebSocketProtocol(request.protocol);
  const isSse = isSseProtocol(request.protocol);
  const isStream = isStreamProtocol(request.protocol);
  const isGrpc = isGrpcProtocol(request.protocol);

  const canSend = useMemo(() => {
    if (!request.url.trim()) return false;
    if (isStream || isGrpc) return false;
    if (request.bodyKind === "graphql") {
      return canSendGraphqlRequest(request);
    }
    return true;
  }, [isGrpc, isStream, request]);

  const canConnect = useMemo(() => {
    if (!request.url.trim()) return false;
    return ws.status === "idle" || ws.status === "closed" || ws.status === "error";
  }, [request.url, ws.status]);

  const missingSecrets = useMemo(
    () => findMissingSecrets(request, variableEnvironment),
    [request, variableEnvironment],
  );

  const resolvedUrl = useMemo(
    () => prepareRequest(request, variableEnvironment).url,
    [request, variableEnvironment],
  );

  const copySnippet = async (id: CodeSnippetId) => {
    const collection =
      collectionGroups.find((group) => group.id === tabCollectionId) ?? null;
    const prepared = resolveRequestForSend({
      request,
      collection,
      folder: tabFolder,
      globals,
      environment: activeEnvironment,
    });
    const snippet = await requestToSnippetAsync(id, prepared.request, prepared.environment);
    await navigator.clipboard.writeText(snippet);
    toast.success("Copied snippet", CODE_SNIPPETS.find((item) => item.id === id)?.label);
  };

  useHotkey(
    PULSE_HOTKEYS.send,
    () => {
      if (isStream) {
        if (canConnect) connectWebSocket();
        return;
      }
      if (canSend) void sendCurrentRequest();
    },
    { meta: { name: "Send request" }, conflictBehavior: "replace" },
  );

  return (
    <div className="request-bar shrink-0">
      <div className="flex items-stretch gap-2.5 px-3 py-2.5">
        <div className="request-url-composite">
          <Select
            value={request.protocol}
            onValueChange={(value) =>
              updateRequest({ protocol: value as typeof request.protocol })
            }
          >
            <SelectTrigger
              data-tour="protocol"
              className="h-9 w-[88px] shrink-0 rounded-none border-0 border-r font-mono text-[10px] font-bold uppercase shadow-none focus:ring-0"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="start">
              <SelectItem value="http">HTTP</SelectItem>
              <SelectItem value="websocket">WS</SelectItem>
              <SelectItem value="sse">SSE</SelectItem>
              <SelectItem value="grpc">gRPC (experimental)</SelectItem>
            </SelectContent>
          </Select>
          {isWebSocket || isGrpc ? null : (
            <Select
              value={
                isSse && !SSE_METHODS.includes(request.method as (typeof SSE_METHODS)[number])
                  ? "GET"
                  : request.method
              }
              onValueChange={(value) =>
                updateRequest({ method: value as typeof request.method })
              }
            >
              <SelectTrigger
                data-method={request.method}
                style={methodToneStyle(request.method)}
                className="method-select-trigger h-9 shrink-0 rounded-none border-0 border-r font-mono text-xs font-bold shadow-none focus:ring-0"
              >
                <span className="method-select-pip" aria-hidden />
                <SelectValue />
              </SelectTrigger>
              <SelectContent className="method-select-content" align="start">
                {(isSse ? SSE_METHODS : HTTP_METHODS).map((method) => (
                  <SelectItem
                    key={method}
                    value={method}
                    data-method={method}
                    style={methodToneStyle(method)}
                    leading={<span className="method-select-pip" aria-hidden />}
                    className="method-select-item focus:bg-transparent focus:text-inherit"
                  >
                    {method}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          <VariableField
            embedded
            environment={variableEnvironment}
            className="min-w-0 flex-1"
            inputClassName="h-9 rounded-none border-0 bg-transparent font-mono text-[13px] shadow-none focus-visible:ring-0"
            focusTarget="url"
            value={request.url}
            onChange={(url) => updateRequest({ url })}
            placeholder={
              isWebSocket
                ? "wss://{{baseUrl}}/ws"
                : request.protocol === "sse"
                  ? "{{baseUrl}}/events"
                  : isGrpc
                  ? "grpc://localhost:50051/pkg.Service/Method"
                  : request.bodyKind === "graphql"
                    ? "{{baseUrl}}/graphql"
                    : "{{baseUrl}}/users"
            }
          />
        </div>

        {isStream ? (
          ws.status === "open" || ws.status === "connecting" ? (
            <Button
              type="button"
              variant="outline"
              className="h-9 shrink-0 px-4"
              disabled={ws.status === "connecting"}
              onClick={() => disconnectWebSocket()}
            >
              {ws.status === "connecting" ? (
                <LoaderCircle className="animate-spin" />
              ) : (
                <Unplug />
              )}
              {ws.status === "connecting" ? "Connecting…" : "Disconnect"}
            </Button>
          ) : (
            <Button
              type="button"
              className="h-9 shrink-0 px-5"
              disabled={!canConnect}
              onClick={() => connectWebSocket()}
            >
              <Plug />
              Connect
            </Button>
          )
        ) : (
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              className="h-9 shrink-0 rounded-xl px-4 shadow-md shadow-primary/20"
              disabled={loading || !canSend}
              title={
                loading
                  ? "Sending…"
                  : isGrpc
                    ? "gRPC calls are not implemented yet (experimental)"
                    : !request.url.trim()
                    ? "Enter a URL to send"
                    : !canSend
                      ? "GraphQL query is required"
                      : `Send request (${formatModShortcut(PULSE_HOTKEYS.send)})`
              }
              onClick={() => void sendCurrentRequest()}
            >
              {loading ? <LoaderCircle className="animate-spin" /> : <Send />}
              {loading ? "Sending…" : "Send"}
              {!loading && (
                <kbd className="request-send-kbd hidden sm:inline">
                  {formatModShortcut(PULSE_HOTKEYS.send)}
                </kbd>
              )}
            </Button>
            {loading && (
              <Button
                type="button"
                variant="outline"
                className="h-9 px-3"
                onClick={cancelCurrentRequest}
              >
                <Square />
              </Button>
            )}
          </div>
        )}
      </div>

      <div className="flex items-center gap-2 border-t border-topbar-border/50 px-3 py-1.5">
        <Input
          className="h-7 min-w-0 flex-1 border-transparent bg-transparent px-2 text-[13px] shadow-none focus-visible:ring-0"
          value={request.name}
          onChange={(event) => updateRequest({ name: event.target.value })}
          placeholder="Name this request"
          onFocus={(event) => {
            if (event.currentTarget.value === "Untitled Request") {
              event.currentTarget.select();
            }
          }}
        />
        <Select
          value={activeCollectionId ?? undefined}
          onValueChange={(value) => setActiveCollectionId(value)}
        >
          <SelectTrigger className="h-7 w-[132px] border-topbar-border/60 bg-background/60 text-xs">
            <SelectValue placeholder="Collection" />
          </SelectTrigger>
          <SelectContent>
            {collectionGroups.map((group) => (
              <SelectItem key={group.id} value={group.id}>
                {group.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <FolderSelect
          collectionId={activeCollectionId}
          collectionGroups={collectionGroups}
          value={saveFolder}
          onChange={setSaveFolder}
          className="h-7 w-[120px] border-topbar-border/60 bg-background/60 text-xs"
        />
        <Button
          type="button"
          variant="secondary"
          size="sm"
          className="h-7"
          onClick={() => saveCurrentToCollection(saveFolder)}
        >
          <Save className="size-3.5" />
          Save
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button type="button" variant="ghost" size="icon" className="size-7 shrink-0">
              <MoreHorizontal className="size-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                <ClipboardCopy className="size-4" />
                Copy as
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                {CODE_SNIPPETS.map((item) => (
                  <DropdownMenuItem key={item.id} onClick={() => void copySnippet(item.id)}>
                    {item.label}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuItem onClick={() => curlImportRef.current?.click()}>
              <Braces className="size-4" />
              Import from cURL
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <input
          ref={curlImportRef}
          type="file"
          accept=".txt,.sh,text/plain"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (!file) return;
            void file.text().then(async (raw) => {
              try {
                openRequestTab(await curlToRequestAsync(raw));
                toast.success("Imported request from cURL");
              } catch (error) {
                toast.error(error instanceof Error ? error.message : "Invalid cURL command");
              }
            });
            event.target.value = "";
          }}
        />
      </div>

      {request.method === "QUERY" && !isStream && (
        <div className="flex items-start gap-2 border-t border-warning/25 bg-warning/8 px-3 py-2 text-[12px] leading-snug text-foreground/90">
          <Info className="mt-0.5 size-3.5 shrink-0 text-warning" />
          <p>
            <span className="font-medium text-foreground">QUERY is not fully supported everywhere yet.</span>{" "}
            <span className="text-muted-foreground">
              RFC 10008 is new — some proxies, WAFs, CDNs, and frameworks may reject or ignore it.
              Prefer GET/POST for production APIs unless you know the stack allows QUERY.
            </span>
          </p>
        </div>
      )}

      {missingSecrets.length > 0 && !isStream && (
        <div
          className="flex items-start gap-2 border-t border-warning/25 bg-warning/8 px-3 py-2 text-[12px] leading-snug"
          role="status"
        >
          <KeyRound className="mt-0.5 size-3.5 shrink-0 text-warning" />
          <p>
            <span className="font-medium text-foreground">{t("secrets.missing.title")}</span>{" "}
            <span className="text-muted-foreground">
              {t("secrets.missing.body", { names: formatMissingSecrets(missingSecrets) })}
            </span>
          </p>
        </div>
      )}

      {(containsVariables(request.url) ||
        request.pathParams.some((item) => item.enabled && item.value.trim())) && (
        <p className="truncate border-t border-topbar-border/50 px-3 py-0.5 font-mono text-[11px] text-topbar-muted">
          <span className="text-topbar-foreground/60">Resolved · </span>
          {resolvedUrl}
        </p>
      )}
    </div>
  );
}

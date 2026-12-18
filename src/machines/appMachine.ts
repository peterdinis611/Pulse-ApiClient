import { assign, raise, setup } from "xstate";
import type {
  ApiRequest,
  CollectionGroup,
  Environment,
  FolderConfig,
  HistoryEntry,
  HttpResponse,
  KeyValue,
  MainView,
  RequestExample,
  RequestTab,
  RequestTabState,
  SavedRequest,
  TestRunResult,
  WebSocketMessage,
} from "@/types";
import {
  addFolderToCollection,
  createCollectionGroup,
  removeFolderFromCollection,
} from "@/lib/collections";
import { applyFolderReorder, relocateSavedRequest } from "@/lib/collection-dnd";
import {
  createHistoryEntry,
  createId,
  createKeyValue,
  createRequest,
  createSavedRequest,
  normalizeRequest,
} from "@/lib/helpers";
import { appendHistoryEntry, clearHistoryStore } from "@/lib/history-client";
import { emitHistoryUpdated } from "@/lib/history-sync";
import { cancelHttpRequest, runPreRequestScript, sendRequest } from "@/lib/http-client";
import { applyEnvironmentMutations } from "@/lib/env";
import type { OverviewFilter } from "@/lib/filters";
import { defaultOverviewFilter } from "@/lib/filters";
import {
  clearUserSession,
  type UserSession,
} from "@/lib/auth";
import {
  buildWindowSession,
  defaultPersistedState,
  importCollectionJson,
  importEnvironmentsJson,
  importBrunoCollectionIntoState,
  importInsomniaCollectionIntoState,
  importPostmanIntoState,
  savePersistedState,
  type PersistedState,
} from "@/lib/storage";
import type { PendingWindowInit } from "@/lib/window-manager";
import { getCurrentWindowLabel } from "@/lib/window-manager";
import {
  loadLayoutPreferences,
  saveLayoutPreferences,
} from "@/lib/layout-preferences";
import { loadThemeMode, saveThemeMode, type ThemeMode } from "@/lib/theme";
import {
  defaultWebSocketSession,
  inferProtocolFromUrl,
  isSseProtocol,
  SSE_DEFAULT_RETRY_MS,
  SSE_MAX_RECONNECT_ATTEMPTS,
} from "@/lib/protocol";
import { snapshotResponseExample } from "@/lib/request-examples";
import { toast } from "@/lib/toast";
import { t } from "@/lib/i18n";
import { syncPathParams } from "@/lib/path-params";
import { resolveRequestForSend } from "@/lib/resolve-request";
import { findMissingSecrets, formatMissingSecrets } from "@/lib/missing-secrets";
import { upsertFolderConfig } from "@/lib/inherit";
import { importPulseCollectionsFromFolder } from "@/lib/pulse-collection";
import { getGitWorkspaceRoot, saveGitRequest } from "@/lib/git-workspace";
import { validateResponseAgainstSchema } from "@/lib/json-schema";
import { parseGraphqlWsFrame } from "@/lib/graphql-ws";
import { wsClose, wsConnect, sseConnect, wsPing, wsSend } from "@/lib/ws-client";

const sseReconnectTimers = new Map<string, ReturnType<typeof setTimeout>>();

function clearSseReconnectTimer(tabId: string) {
  const handle = sseReconnectTimers.get(tabId);
  if (handle != null) {
    clearTimeout(handle);
    sseReconnectTimers.delete(tabId);
  }
}

export function createTabState(
  request = createRequest(),
  extras?: { collectionId?: string | null; folder?: string | null; savedRequestId?: string | null },
): RequestTabState {
  return {
    id: createId("tab"),
    request: normalizeRequest(request),
    collectionId: extras?.collectionId,
    folder: extras?.folder,
    savedRequestId: extras?.savedRequestId,
    response: null,
    error: null,
    loading: false,
    inFlightRequestId: null,
    testResults: null,
    ws: defaultWebSocketSession(),
  };
}

export type AppMachineContext = {
  windowId: string;
  persisted: PersistedState;
  tabs: RequestTabState[];
  activeTabId: string;
  requestTab: RequestTab;
  mainView: MainView;
  sidebarSearch: string;
  consoleOpen: boolean;
  responsePanelOpen: boolean;
  theme: ThemeMode;
  explorerCollapsed: boolean;
  explorerWidth: number;
  user: UserSession | null;
  overviewFilter: OverviewFilter;
};

type SendInput = {
  tabId: string;
  requestId: string;
  request: ApiRequest;
  environment: Environment | null;
};

function patchRequest(request: ApiRequest, patch: Partial<ApiRequest>): ApiRequest {
  const next = { ...request, ...patch };
  if (patch.url !== undefined) {
    const inferred = inferProtocolFromUrl(patch.url);
    if (inferred === "websocket") {
      next.protocol = "websocket";
    } else if (patch.protocol === undefined && request.protocol !== "sse") {
      next.protocol = inferred;
    }
    next.pathParams = syncPathParams(patch.url, patch.pathParams ?? request.pathParams);
  }
  if (next.protocol === "sse" && next.method !== "GET" && next.method !== "POST") {
    next.method = "GET";
  }
  return next;
}

function collectionForTab(context: AppMachineContext, tab: RequestTabState | undefined) {
  const collectionId = tab?.collectionId ?? context.persisted.activeCollectionId;
  if (!collectionId) return null;
  return context.persisted.collectionGroups.find((group) => group.id === collectionId) ?? null;
}

/** Cap stream buffers so busy SSE/WS sessions cannot grow unbounded. */
export const MAX_WS_MESSAGES = 500;

function appendWsMessage(
  tab: RequestTabState,
  message: WebSocketMessage,
): RequestTabState {
  const messages = tab.ws.messages.length >= MAX_WS_MESSAGES
    ? [...tab.ws.messages.slice(-(MAX_WS_MESSAGES - 1)), message]
    : [...tab.ws.messages, message];
  return {
    ...tab,
    ws: {
      ...tab.ws,
      messages,
    },
  };
}

function withSseLastEventId(
  request: ApiRequest,
  lastEventId: string | null | undefined,
): ApiRequest {
  if (!isSseProtocol(request.protocol) || !lastEventId?.trim()) return request;
  const headers = request.headers.filter(
    (item) => !item.key.trim().toLowerCase().startsWith("last-event-id"),
  );
  return {
    ...request,
    headers: [
      ...headers,
      {
        id: createId("hdr"),
        key: "Last-Event-ID",
        value: lastEventId.trim(),
        enabled: true,
      },
    ],
  };
}

function startTabWebSocketConnect(
  self: { send: (event: AppMachineEvent) => void },
  input: {
    tabId: string;
    request: ApiRequest;
    environment: Environment | null;
    lastEventId?: string | null;
  },
) {
  const request = withSseLastEventId(input.request, input.lastEventId);
  const connect = isSseProtocol(request.protocol) ? sseConnect : wsConnect;
  void connect(input.tabId, request, input.environment)
    .then((result) => {
      self.send({
        type: "WS_CONNECT_COMPLETE",
        tabId: input.tabId,
        connectionId: result.connectionId,
        status: result.status,
        headers: result.headers,
        subprotocol: result.subprotocol ?? null,
      });
    })
    .catch((error) => {
      self.send({
        type: "WS_CONNECT_FAILED",
        tabId: input.tabId,
        error: error instanceof Error ? error.message : String(error),
      });
    });
}

function disconnectTabWebSocket(tab: RequestTabState) {
  if (tab.ws.connectionId) {
    void wsClose(tab.ws.connectionId);
  }
}

function normalizeTabState(tab: RequestTabState): RequestTabState {
  return {
    ...tab,
    ws: tab.ws ?? defaultWebSocketSession(),
    request: normalizeRequest(tab.request),
  };
}

function mapTabById(
  context: AppMachineContext,
  tabId: string,
  updater: (tab: RequestTabState) => RequestTabState,
): RequestTabState[] {
  return context.tabs.map((tab) => (tab.id === tabId ? updater(tab) : tab));
}

function startTabRequest(
  self: { send: (event: AppMachineEvent) => void },
  input: SendInput,
) {
  void sendRequest(input.request, input.environment, { requestId: input.requestId })
    .then(async (response) => {
      const historyEntry = createHistoryEntry(input.request, {
        status: response.status,
        elapsedMs: response.elapsedMs,
        sizeBytes: response.sizeBytes,
      });

      const testResults = await validateResponseAgainstSchema(
        response,
        input.request.responseSchema ?? "",
      );

      self.send({
        type: "SEND_COMPLETE",
        tabId: input.tabId,
        requestId: input.requestId,
        response,
        historyEntry,
        testResults,
      });

      void appendHistoryEntry(historyEntry)
        .then(async () => {
          const windowId = await getCurrentWindowLabel().catch(() => undefined);
          await emitHistoryUpdated(windowId);
        })
        .catch((error) => {
          console.warn("Failed to persist history entry:", error);
        });
    })
    .catch((error) => {
      self.send({
        type: "SEND_FAILED",
        tabId: input.tabId,
        requestId: input.requestId,
        error: error instanceof Error ? error.message : String(error),
      });
    });
}

export type AppMachineEvent =
  | { type: "SET_REQUEST_TAB"; tab: RequestTab }
  | { type: "SET_MAIN_VIEW"; view: MainView }
  | { type: "SET_SIDEBAR_SEARCH"; value: string }
  | { type: "SET_CONSOLE_OPEN"; open: boolean }
  | { type: "SET_RESPONSE_PANEL_OPEN"; open: boolean }
  | { type: "UPDATE_REQUEST"; patch: Partial<ApiRequest> }
  | { type: "OPEN_REQUEST_TAB"; request: ApiRequest; collectionId?: string | null; folder?: string | null; savedRequestId?: string | null }
  | { type: "NEW_REQUEST_TAB" }
  | { type: "CLOSE_TAB"; tabId: string }
  | { type: "SET_ACTIVE_TAB"; tabId: string }
  | { type: "SEND" }
  | { type: "SEND_STARTED"; tabId: string; requestId: string }
  | {
      type: "SEND_COMPLETE";
      tabId: string;
      requestId: string;
      response: HttpResponse;
      historyEntry: HistoryEntry;
      testResults: TestRunResult | null;
    }
  | { type: "SEND_FAILED"; tabId: string; requestId: string; error: string }
  | { type: "CANCEL_SEND"; tabId?: string }
  | { type: "WS_CONNECT"; tabId?: string }
  | { type: "WS_SET_AUTO_RECONNECT"; enabled: boolean }
  | { type: "WS_CONNECT_STARTED"; tabId: string }
  | {
      type: "WS_CONNECT_COMPLETE";
      tabId: string;
      connectionId: string;
      status: number;
      headers: HttpResponse["headers"];
      subprotocol?: string | null;
    }
  | { type: "WS_CONNECT_FAILED"; tabId: string; error: string }
  | { type: "WS_DISCONNECT"; tabId?: string }
  | { type: "WS_SEND"; data: string; binary?: boolean }
  | { type: "WS_PING" }
  | {
      type: "WS_MESSAGE_RECEIVED";
      connectionId: string;
      tabId: string;
      data: string;
      binary: boolean;
      timestamp: number;
      event?: string;
      eventId?: string;
      retryMs?: number;
    }
  | {
      type: "WS_CLOSED";
      connectionId: string;
      tabId: string;
      code?: number;
      reason?: string;
    }
  | { type: "WS_ERROR"; connectionId: string; tabId: string; message: string }
  | { type: "SAVE_TO_COLLECTION"; folder?: string }
  | { type: "SAVE_RESPONSE_EXAMPLE"; name?: string }
  | { type: "DELETE_RESPONSE_EXAMPLE"; id: string }
  | { type: "LOAD_RESPONSE_EXAMPLE"; id: string }
  | { type: "UPSERT_ENVIRONMENT_VARIABLE"; key: string; value: string }
  | { type: "LOAD_SAVED_REQUEST"; saved: SavedRequest }
  | { type: "DELETE_SAVED_REQUEST"; id: string }
  | { type: "DUPLICATE_SAVED_REQUEST"; id: string }
  | { type: "IMPORT_COLLECTIONS"; raw: string }
  | { type: "IMPORT_POSTMAN"; raw: string }
  | { type: "IMPORT_BRUNO"; raw: string }
  | { type: "IMPORT_INSOMNIA"; raw: string }
  | {
      type: "IMPORT_OPENAPI";
      collection: CollectionGroup;
      requests: SavedRequest[];
    }
  | { type: "IMPORT_COLLECTIONS_FOLDER"; files: Array<{ name: string; contents: string }> }
  | {
      type: "LOAD_GIT_WORKSPACE";
      collectionGroups: CollectionGroup[];
      collections: SavedRequest[];
      environments: Environment[];
      secrets: KeyValue[];
    }
  | { type: "IMPORT_ENVIRONMENTS"; raw: string }
  | { type: "ADD_COLLECTION_GROUP"; name: string }
  | { type: "DELETE_COLLECTION_GROUP"; id: string }
  | { type: "RENAME_COLLECTION_GROUP"; id: string; name: string }
  | { type: "SET_ACTIVE_COLLECTION"; id: string | null }
  | { type: "ADD_FOLDER"; collectionId: string; folderPath: string }
  | { type: "DELETE_FOLDER"; collectionId: string; folderPath: string }
  | { type: "MOVE_SAVED_REQUEST"; id: string; collectionId: string; folder?: string }
  | {
      type: "RELOCATE_SAVED_REQUEST";
      id: string;
      collectionId: string;
      folder?: string;
      targetId?: string | null;
      position?: "before" | "after";
    }
  | {
      type: "REORDER_FOLDER";
      collectionId: string;
      path: string;
      targetPath: string;
      position: "before" | "after";
    }
  | { type: "SET_ACTIVE_ENVIRONMENT"; id: string | null }
  | { type: "SET_TAB_ENVIRONMENT"; environmentId: string | null }
  | { type: "ADD_ENVIRONMENT" }
  | { type: "UPDATE_ENVIRONMENT"; id: string; patch: Partial<Environment> }
  | { type: "DELETE_ENVIRONMENT"; id: string }
  | {
      type: "UPDATE_ENVIRONMENT_VARIABLE";
      envId: string;
      variableId: string;
      patch: Partial<Environment["variables"][number]>;
    }
  | { type: "ADD_ENVIRONMENT_VARIABLE"; envId: string }
  | { type: "REMOVE_ENVIRONMENT_VARIABLE"; envId: string; variableId: string }
  | { type: "LOAD_HISTORY_ENTRY"; entry: HistoryEntry }
  | { type: "CLEAR_HISTORY" }
  | { type: "SET_THEME"; theme: ThemeMode }
  | { type: "SET_EXPLORER_COLLAPSED"; collapsed: boolean }
  | { type: "TOGGLE_EXPLORER_COLLAPSED" }
  | { type: "SET_EXPLORER_WIDTH"; width: number }
  | { type: "SET_GLOBALS"; variables: KeyValue[] }
  | { type: "PATCH_COLLECTION_GROUP"; id: string; patch: Partial<CollectionGroup> }
  | {
      type: "PATCH_FOLDER_CONFIG";
      collectionId: string;
      path: string;
      patch: Partial<FolderConfig>;
    }
  | { type: "HYDRATE_APP"; persisted: PersistedState; user: UserSession | null; windowId: string; pendingInit?: PendingWindowInit | null }
  | { type: "SYNC_WORKSPACE"; persisted: PersistedState }
  | { type: "RESET_WORKSPACE" }
  | { type: "PERSIST_WINDOW_SESSION" }
  | { type: "SET_OVERVIEW_FILTER"; patch: Partial<OverviewFilter> }
  | { type: "RESET_OVERVIEW_FILTER" }
  | { type: "SIGN_IN"; user: UserSession; persisted: PersistedState }
  | { type: "SIGN_OUT" }
  | { type: "SET_TEST_RESULTS"; results: TestRunResult | null };

function tabsFromPersisted(persisted: PersistedState, windowId: string) {
  const session = persisted.windowSessions[windowId];
  if (session?.tabs.length) {
    return {
      tabs: session.tabs.map(normalizeTabState),
      activeTabId: session.activeTabId,
      mainView: session.mainView,
      requestTab: session.requestTab,
      consoleOpen: session.consoleOpen ?? false,
      responsePanelOpen: session.responsePanelOpen ?? true,
      sidebarSearch: session.sidebarSearch ?? "",
      overviewFilter: session.sidebarSearch
        ? { ...defaultOverviewFilter(), query: session.sidebarSearch }
        : defaultOverviewFilter(),
    };
  }

  const initialTab = createTabState(persisted.lastRequest);
  return {
    tabs: [initialTab],
    activeTabId: initialTab.id,
    mainView: "overview" as MainView,
    requestTab: "params" as RequestTab,
    consoleOpen: false,
    responsePanelOpen: true,
    sidebarSearch: "",
    overviewFilter: defaultOverviewFilter(),
  };
}

function createInitialContext(): AppMachineContext {
  const persisted = defaultPersistedState();
  const initialTab = createTabState(persisted.lastRequest);
  return {
    windowId: "main",
    persisted,
    tabs: [initialTab],
    activeTabId: initialTab.id,
    requestTab: "params",
    mainView: loadLayoutPreferences().homeView,
    sidebarSearch: "",
    consoleOpen: false,
    responsePanelOpen: true,
    theme: loadThemeMode(),
    ...loadLayoutPreferences(),
    user: null,
    overviewFilter: defaultOverviewFilter(),
  };
}

function getActiveTab(context: AppMachineContext): RequestTabState | undefined {
  return context.tabs.find((tab) => tab.id === context.activeTabId) ?? context.tabs[0];
}

function getWorkspaceEnvironment(context: AppMachineContext): Environment | null {
  return (
    context.persisted.environments.find(
      (env) => env.id === context.persisted.activeEnvironmentId,
    ) ??
    context.persisted.environments[0] ??
    null
  );
}

function getTabEnvironment(
  context: AppMachineContext,
  tab?: RequestTabState,
): Environment | null {
  const targetTab = tab ?? getActiveTab(context);
  const envId = targetTab?.environmentId ?? context.persisted.activeEnvironmentId;
  return (
    context.persisted.environments.find((env) => env.id === envId) ??
    context.persisted.environments[0] ??
    null
  );
}

function buildPersistedFromContext(
  context: AppMachineContext,
  patch?: Partial<PersistedState>,
): PersistedState {
  const activeTab = getActiveTab(context);
  const session = buildWindowSession({
    tabs: context.tabs,
    activeTabId: context.activeTabId,
    mainView: context.mainView,
    requestTab: context.requestTab,
    consoleOpen: context.consoleOpen,
    responsePanelOpen: context.responsePanelOpen,
    sidebarSearch: context.sidebarSearch,
  });

  return {
    ...context.persisted,
    ...patch,
    lastRequest: activeTab?.request ?? context.persisted.lastRequest,
    windowSessions: {
      ...context.persisted.windowSessions,
      [context.windowId]: session,
    },
  };
}

function persistLastRequest(context: AppMachineContext, broadcast = false) {
  void savePersistedState(buildPersistedFromContext(context), {
    sourceWindowId: context.windowId,
    broadcast,
    syncGit: false,
  });
  const root = getGitWorkspaceRoot();
  const tab = getActiveTab(context);
  if (!root || !tab?.savedRequestId) return;
  const saved = context.persisted.collections.find((item) => item.id === tab.savedRequestId);
  const group = context.persisted.collectionGroups.find((item) => item.id === saved?.collectionId);
  if (!saved || !group) return;
  void saveGitRequest(root, { ...saved, request: tab.request, name: tab.request.name }, group.name).catch(
    (error) => console.warn("Git request save failed:", error),
  );
}

export async function flushWorkspaceFromContext(context: AppMachineContext): Promise<void> {
  await savePersistedState(buildPersistedFromContext(context), {
    sourceWindowId: context.windowId,
    broadcast: false,
  });
}

function saveSharedWorkspace(context: AppMachineContext, patch: Partial<PersistedState>) {
  void savePersistedState(buildPersistedFromContext(context, patch), {
    sourceWindowId: context.windowId,
    broadcast: true,
    syncGit: true,
  });
}

function mapActiveTab(
  context: AppMachineContext,
  updater: (tab: RequestTabState) => RequestTabState,
): RequestTabState[] {
  return context.tabs.map((tab) => (tab.id === context.activeTabId ? updater(tab) : tab));
}

function persistExamplesOnSavedRequest(
  context: AppMachineContext,
  tab: RequestTabState,
  examples: RequestExample[],
) {
  const tabs = mapActiveTab(context, (current) => ({
    ...current,
    request: { ...current.request, examples },
  }));
  const collections = tab.savedRequestId
    ? context.persisted.collections.map((item) =>
        item.id === tab.savedRequestId
          ? { ...item, request: { ...item.request, examples } }
          : item,
      )
    : context.persisted.collections;
  const persisted = { ...context.persisted, collections };
  saveSharedWorkspace(context, persisted);
  persistLastRequest({ ...context, tabs, persisted });
  return { tabs, persisted };
}

export const appMachine = setup({
  types: {
    context: {} as AppMachineContext,
    events: {} as AppMachineEvent,
  },
  actions: {
    persistLastRequest: ({ context }) => persistLastRequest(context),
    startActiveTabRequest: ({ context, self }) => {
      const tab = getActiveTab(context);
      if (!tab || tab.loading || !tab.request.url.trim()) return;
      if (tab.request.protocol === "websocket" || tab.request.protocol === "sse") return;

      const requestId = createId("http");
      self.send({ type: "SEND_STARTED", tabId: tab.id, requestId });

      void (async () => {
        let environment = getTabEnvironment(context, tab);
        const collection = collectionForTab(context, tab);
        const resolved = () =>
          resolveRequestForSend({
            request: tab.request,
            collection,
            folder: tab.folder,
            globals: context.persisted.globals,
            environment,
            secrets: context.persisted.secrets,
          });

        let prepared = resolved();
        const script = prepared.request.preRequestScript?.trim() ?? "";
        if (script) {
          try {
            const result = await runPreRequestScript(script);
            if (result.mutations.length > 0 && environment) {
              environment = applyEnvironmentMutations(environment, result.mutations);
              self.send({
                type: "UPDATE_ENVIRONMENT",
                id: environment.id,
                patch: { variables: environment.variables },
              });
              prepared = resolved();
            }
          } catch (error) {
            self.send({
              type: "SEND_FAILED",
              tabId: tab.id,
              requestId,
              error:
                error instanceof Error
                  ? `Pre-request script failed: ${error.message}`
                  : "Pre-request script failed",
            });
            return;
          }
        }

        const missingSecrets = findMissingSecrets(prepared.request, prepared.environment);
        if (missingSecrets.length > 0) {
          toast.warning(
            t("secrets.missing.title"),
            t("secrets.missing.sendBody", { names: formatMissingSecrets(missingSecrets) }),
          );
        }

        startTabRequest(self, {
          tabId: tab.id,
          requestId,
          request: prepared.request,
          environment: prepared.environment,
        });
      })();
    },
    startActiveTabWebSocket: ({ context, self, event }) => {
      const tabId =
        event.type === "WS_CONNECT" && event.tabId ? event.tabId : context.activeTabId;
      const tab = context.tabs.find((item) => item.id === tabId) ?? getActiveTab(context);
      if (!tab || tab.ws.status === "connecting" || tab.ws.status === "open") return;
      if (!tab.request.url.trim()) return;
      clearSseReconnectTimer(tab.id);

      const prepared = resolveRequestForSend({
        request: tab.request,
        collection: collectionForTab(context, tab),
        folder: tab.folder,
        globals: context.persisted.globals,
        environment: getTabEnvironment(context, tab),
      });

      self.send({ type: "WS_CONNECT_STARTED", tabId: tab.id });
      startTabWebSocketConnect(self, {
        tabId: tab.id,
        request: prepared.request,
        environment: prepared.environment,
        lastEventId: tab.ws.lastEventId,
      });
    },
  },
}).createMachine({
  id: "app",
  context: createInitialContext,
  initial: "ready",
  states: {
    ready: {
      on: {
        SET_REQUEST_TAB: {
          actions: assign({ requestTab: ({ event }) => event.tab }),
        },
        SET_MAIN_VIEW: {
          actions: assign(({ context, event }) => {
            const enteringRequest =
              event.view === "request" && context.mainView !== "request";
            const leavingRequest =
              event.view !== "request" && context.mainView === "request";

            let explorerCollapsed = context.explorerCollapsed;
            if (enteringRequest) {
              explorerCollapsed = false;
            } else if (leavingRequest || event.view !== "request") {
              explorerCollapsed = true;
            }

            saveLayoutPreferences({
              explorerCollapsed,
              explorerWidth: context.explorerWidth,
            });
            return { mainView: event.view, explorerCollapsed };
          }),
        },
        SET_SIDEBAR_SEARCH: {
          actions: assign({
            sidebarSearch: ({ event }) => event.value,
            overviewFilter: ({ context, event }) => ({
              ...context.overviewFilter,
              query: event.value,
            }),
          }),
        },
        SET_CONSOLE_OPEN: {
          actions: assign(({ context, event }) => {
            const consoleOpen = event.open;
            persistLastRequest({ ...context, consoleOpen });
            return { consoleOpen };
          }),
        },
        SET_RESPONSE_PANEL_OPEN: {
          actions: assign({ responsePanelOpen: ({ event }) => event.open }),
        },
        UPDATE_REQUEST: {
          actions: [
            assign(({ context, event }) => {
              const tabs = mapActiveTab(context, (tab) => ({
                ...tab,
                request: patchRequest(tab.request, event.patch),
              }));
              const tab = tabs.find((item) => item.id === context.activeTabId);
              if (!tab?.savedRequestId) {
                return { tabs };
              }
              const persisted = {
                ...context.persisted,
                collections: context.persisted.collections.map((item) =>
                  item.id === tab.savedRequestId
                    ? { ...item, name: tab.request.name, request: tab.request }
                    : item,
                ),
              };
              return { tabs, persisted };
            }),
            "persistLastRequest",
          ],
        },
        OPEN_REQUEST_TAB: {
          actions: assign(({ context, event }) => {
            const existing = context.tabs.find((tab) => tab.request.id === event.request.id);
            if (existing) {
              persistLastRequest(context);
              return {
                tabs: mapTabById(context, existing.id, (tab) => ({
                  ...tab,
                  collectionId: event.collectionId ?? tab.collectionId,
                  folder: event.folder ?? tab.folder,
                  savedRequestId: event.savedRequestId ?? tab.savedRequestId,
                })),
                activeTabId: existing.id,
                mainView: "request" as const,
              };
            }
            const next = createTabState(structuredClone(event.request), {
              collectionId: event.collectionId,
              folder: event.folder,
              savedRequestId: event.savedRequestId,
            });
            const nextContext = {
              ...context,
              tabs: [...context.tabs, next],
              activeTabId: next.id,
              mainView: "request" as const,
            };
            persistLastRequest(nextContext);
            return {
              tabs: nextContext.tabs,
              activeTabId: next.id,
              mainView: "request" as const,
            };
          }),
        },
        NEW_REQUEST_TAB: {
          actions: assign(({ context }) => {
            const next = createTabState(createRequest(), {
              collectionId: context.persisted.activeCollectionId,
            });
            const nextContext = {
              ...context,
              tabs: [...context.tabs, next],
              activeTabId: next.id,
              mainView: "request" as const,
            };
            persistLastRequest(nextContext);
            return {
              tabs: nextContext.tabs,
              activeTabId: next.id,
              mainView: "request" as const,
            };
          }),
        },
        CLOSE_TAB: {
          actions: [
            ({ context, event }) => {
              const closing = context.tabs.find((tab) => tab.id === event.tabId);
              if (closing) disconnectTabWebSocket(closing);
            },
            assign(({ context, event }) => {
            if (context.tabs.length === 1) {
              const reset = createTabState();
              const nextContext = {
                ...context,
                tabs: [reset],
                activeTabId: reset.id,
                mainView: "overview" as const,
              };
              persistLastRequest(nextContext);
              return {
                tabs: [reset],
                activeTabId: reset.id,
                mainView: "overview" as const,
              };
            }

            const index = context.tabs.findIndex((tab) => tab.id === event.tabId);
            const tabs = context.tabs.filter((tab) => tab.id !== event.tabId);
            const activeTabId =
              event.tabId === context.activeTabId
                ? (tabs[Math.max(0, index - 1)]?.id ?? tabs[0]?.id)
                : context.activeTabId;

            const nextContext = { ...context, tabs, activeTabId };
            persistLastRequest(nextContext);
            return { tabs, activeTabId };
          }),
          ],
        },
        SET_ACTIVE_TAB: {
          actions: [
            assign({
              activeTabId: ({ event }) => event.tabId,
              mainView: "request",
            }),
            "persistLastRequest",
          ],
        },
        SAVE_TO_COLLECTION: {
          actions: [
            assign(({ context, event }) => {
              const activeTab = getActiveTab(context);
              if (!activeTab) return {};

              const collectionId =
                context.persisted.activeCollectionId ?? context.persisted.collectionGroups[0]?.id;
              if (!collectionId) return {};

              const saved = createSavedRequest(
                {
                  ...activeTab.request,
                  name: activeTab.request.name || "Untitled Request",
                },
                { collectionId, folder: event.folder },
              );

              const persisted = {
                ...context.persisted,
                collections: [saved, ...context.persisted.collections],
              };
              saveSharedWorkspace(context, persisted);
              return {
                persisted,
                tabs: mapActiveTab(context, (tab) => ({
                  ...tab,
                  collectionId,
                  folder: event.folder,
                  savedRequestId: saved.id,
                })),
              };
            }),
            ({ context }) => {
              const activeTab = getActiveTab(context);
              if (!activeTab) return;
              const name = activeTab.request.name || "Untitled Request";
              toast.success("Saved to collection", name);
            },
          ],
        },
        SAVE_RESPONSE_EXAMPLE: {
          actions: [
            assign(({ context, event }) => {
              const tab = getActiveTab(context);
              if (!tab?.response) return {};
              const example = snapshotResponseExample(tab.response, event.name);
              const examples = [...(tab.request.examples ?? []), example];
              return persistExamplesOnSavedRequest(context, tab, examples);
            }),
            ({ context }) => {
              const tab = getActiveTab(context);
              if (!tab?.response) {
                toast.error("No response", "Send a request first.");
                return;
              }
              const examples = tab.request.examples;
              const last = examples[examples.length - 1];
              toast.success("Example saved", last?.name ?? "Response snapshot");
            },
          ],
        },
        DELETE_RESPONSE_EXAMPLE: {
          actions: assign(({ context, event }) => {
            const tab = getActiveTab(context);
            if (!tab) return {};
            const examples = (tab.request.examples ?? []).filter((item) => item.id !== event.id);
            return persistExamplesOnSavedRequest(context, tab, examples);
          }),
        },
        LOAD_RESPONSE_EXAMPLE: {
          actions: [
            assign(({ context, event }) => {
              const tab = getActiveTab(context);
              const example = tab?.request.examples.find((item) => item.id === event.id);
              if (!example) return {};
              return {
                tabs: mapActiveTab(context, (current) => ({
                  ...current,
                  response: structuredClone(example.response),
                  error: null,
                  loading: false,
                  testResults: null,
                })),
                mainView: "request" as const,
                responsePanelOpen: true,
              };
            }),
            ({ context, event }) => {
              const tab = getActiveTab(context);
              const example = tab?.request.examples.find((item) => item.id === event.id);
              if (example) toast.success("Loaded example", example.name);
            },
          ],
        },
        UPSERT_ENVIRONMENT_VARIABLE: {
          actions: [
            assign(({ context, event }) => {
              const key = event.key.trim();
              if (!key) return {};
              const environment = getTabEnvironment(context);
              if (!environment || environment.id === "merged") return {};
              const next = applyEnvironmentMutations(environment, [
                { key, value: event.value },
              ]);
              const persisted = {
                ...context.persisted,
                environments: context.persisted.environments.map((env) =>
                  env.id === environment.id ? next : env,
                ),
              };
              saveSharedWorkspace(context, persisted);
              return { persisted };
            }),
            ({ context, event }) => {
              const environment = getTabEnvironment(context);
              if (!environment || environment.id === "merged") {
                toast.error("No environment", "Create or select an environment first.");
                return;
              }
              toast.success(`Set {{${event.key}}}`, `Saved to ${environment.name}`);
            },
          ],
        },
        LOAD_SAVED_REQUEST: {
          actions: raise(({ event }) => ({
            type: "OPEN_REQUEST_TAB" as const,
            request: structuredClone(event.saved.request),
            collectionId: event.saved.collectionId,
            folder: event.saved.folder,
            savedRequestId: event.saved.id,
          })),
        },
        DELETE_SAVED_REQUEST: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collections: context.persisted.collections.filter((item) => item.id !== event.id),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        DUPLICATE_SAVED_REQUEST: {
          actions: assign(({ context, event }) => {
            const source = context.persisted.collections.find((item) => item.id === event.id);
            if (!source) return {};
            const copy = createSavedRequest(structuredClone(source.request), {
              collectionId: source.collectionId,
              folder: source.folder,
              name: `${source.name} Copy`,
            });
            const persisted = {
              ...context.persisted,
              collections: [copy, ...context.persisted.collections],
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_COLLECTIONS: {
          actions: assign(({ context, event }) => {
            const imported = importCollectionJson(event.raw, context.persisted);
            const persisted = {
              ...context.persisted,
              ...imported,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_POSTMAN: {
          actions: assign(({ context, event }) => {
            const persisted = importPostmanIntoState(event.raw, context.persisted);
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_BRUNO: {
          actions: assign(({ context, event }) => {
            const persisted = importBrunoCollectionIntoState(event.raw, context.persisted);
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_INSOMNIA: {
          actions: assign(({ context, event }) => {
            const persisted = importInsomniaCollectionIntoState(event.raw, context.persisted);
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_OPENAPI: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: [...context.persisted.collectionGroups, event.collection],
              collections: [...event.requests, ...context.persisted.collections],
              activeCollectionId: event.collection.id,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        IMPORT_COLLECTIONS_FOLDER: {
          actions: assign(({ context, event }) => {
            const imported = importPulseCollectionsFromFolder(event.files, context.persisted);
            const persisted = { ...context.persisted, ...imported };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        LOAD_GIT_WORKSPACE: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: event.collectionGroups,
              collections: event.collections,
              environments: event.environments.length ? event.environments : context.persisted.environments,
              secrets: event.secrets,
              activeCollectionId: event.collectionGroups[0]?.id ?? context.persisted.activeCollectionId,
              activeEnvironmentId: event.environments[0]?.id ?? context.persisted.activeEnvironmentId,
            };
            void savePersistedState(buildPersistedFromContext(context, persisted), {
              sourceWindowId: context.windowId,
              broadcast: true,
              syncGit: false,
            });
            return { persisted };
          }),
        },
        IMPORT_ENVIRONMENTS: {
          actions: assign(({ context, event }) => {
            const imported = importEnvironmentsJson(event.raw, context.persisted);
            const persisted = { ...context.persisted, ...imported };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        ADD_COLLECTION_GROUP: {
          actions: assign(({ context, event }) => {
            const group = createCollectionGroup(event.name);
            const persisted = {
              ...context.persisted,
              collectionGroups: [...context.persisted.collectionGroups, group],
              activeCollectionId: group.id,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        DELETE_COLLECTION_GROUP: {
          actions: assign(({ context, event }) => {
            const collectionGroups = context.persisted.collectionGroups.filter(
              (group) => group.id !== event.id,
            );
            const fallbackGroups = collectionGroups.length
              ? collectionGroups
              : defaultPersistedState().collectionGroups;
            const fallbackId = fallbackGroups[0]?.id ?? null;
            const persisted = {
              ...context.persisted,
              collectionGroups: fallbackGroups,
              activeCollectionId:
                context.persisted.activeCollectionId === event.id
                  ? fallbackId
                  : context.persisted.activeCollectionId,
              collections: context.persisted.collections.filter(
                (item) => item.collectionId !== event.id,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        RENAME_COLLECTION_GROUP: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: context.persisted.collectionGroups.map((group) =>
                group.id === event.id ? { ...group, name: event.name } : group,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        SET_ACTIVE_COLLECTION: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              activeCollectionId: event.id,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        SET_GLOBALS: {
          actions: assign(({ context, event }) => {
            const persisted = { ...context.persisted, globals: event.variables };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        PATCH_COLLECTION_GROUP: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: context.persisted.collectionGroups.map((group) =>
                group.id === event.id ? { ...group, ...event.patch } : group,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        PATCH_FOLDER_CONFIG: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: context.persisted.collectionGroups.map((group) =>
                group.id === event.collectionId
                  ? upsertFolderConfig(group, event.path, event.patch)
                  : group,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        ADD_FOLDER: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: context.persisted.collectionGroups.map((group) =>
                group.id === event.collectionId
                  ? addFolderToCollection(group, event.folderPath)
                  : group,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        DELETE_FOLDER: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: context.persisted.collectionGroups.map((group) =>
                group.id === event.collectionId
                  ? {
                      ...removeFolderFromCollection(group, event.folderPath),
                      folderConfigs: group.folderConfigs?.filter(
                        (item) =>
                          item.path !== event.folderPath &&
                          !item.path.startsWith(`${event.folderPath}/`),
                      ),
                    }
                  : group,
              ),
              collections: context.persisted.collections.map((item) =>
                item.collectionId === event.collectionId &&
                (item.folder === event.folderPath ||
                  item.folder?.startsWith(`${event.folderPath}/`))
                  ? { ...item, folder: undefined }
                  : item,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        MOVE_SAVED_REQUEST: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collections: context.persisted.collections.map((item) =>
                item.id === event.id
                  ? {
                      ...item,
                      collectionId: event.collectionId,
                      folder: event.folder,
                    }
                  : item,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        RELOCATE_SAVED_REQUEST: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collections: relocateSavedRequest(context.persisted.collections, event.id, {
                collectionId: event.collectionId,
                folder: event.folder,
                targetId: event.targetId,
                position: event.position,
              }),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        REORDER_FOLDER: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              collectionGroups: applyFolderReorder(
                context.persisted.collectionGroups,
                event.collectionId,
                event.path,
                event.targetPath,
                event.position,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        SET_ACTIVE_ENVIRONMENT: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              activeEnvironmentId: event.id,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        SET_TAB_ENVIRONMENT: {
          actions: assign(({ context, event }) => {
            const tabs = mapActiveTab(context, (tab) => ({
              ...tab,
              environmentId: event.environmentId,
            }));
            persistLastRequest({ ...context, tabs });
            return { tabs };
          }),
        },
        ADD_ENVIRONMENT: {
          actions: assign(({ context }) => {
            const env = {
              id: createId("env"),
              name: `Environment ${context.persisted.environments.length + 1}`,
              variables: [createKeyValue({ key: "baseUrl", value: "http://localhost:3000" })],
            };
            const persisted = {
              ...context.persisted,
              environments: [...context.persisted.environments, env],
              activeEnvironmentId: env.id,
            };
            saveSharedWorkspace(context, persisted);
            return { persisted, mainView: "environments" as const };
          }),
        },
        UPDATE_ENVIRONMENT: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              environments: context.persisted.environments.map((env) =>
                env.id === event.id ? { ...env, ...event.patch } : env,
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        DELETE_ENVIRONMENT: {
          actions: assign(({ context, event }) => {
            const nextEnvironments = context.persisted.environments.filter(
              (env) => env.id !== event.id,
            );
            const persisted = {
              ...context.persisted,
              environments: nextEnvironments.length
                ? nextEnvironments
                : defaultPersistedState().environments,
              activeEnvironmentId:
                context.persisted.activeEnvironmentId === event.id
                  ? (nextEnvironments[0]?.id ?? null)
                  : context.persisted.activeEnvironmentId,
            };
            const tabs = context.tabs.map((tab) =>
              tab.environmentId === event.id ? { ...tab, environmentId: null } : tab,
            );
            saveSharedWorkspace(context, persisted);
            persistLastRequest({ ...context, persisted, tabs });
            return { persisted, tabs };
          }),
        },
        UPDATE_ENVIRONMENT_VARIABLE: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              environments: context.persisted.environments.map((env) =>
                env.id !== event.envId
                  ? env
                  : {
                      ...env,
                      variables: env.variables.map((variable) =>
                        variable.id === event.variableId
                          ? { ...variable, ...event.patch }
                          : variable,
                      ),
                    },
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        ADD_ENVIRONMENT_VARIABLE: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              environments: context.persisted.environments.map((env) =>
                env.id !== event.envId
                  ? env
                  : { ...env, variables: [...env.variables, createKeyValue()] },
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        REMOVE_ENVIRONMENT_VARIABLE: {
          actions: assign(({ context, event }) => {
            const persisted = {
              ...context.persisted,
              environments: context.persisted.environments.map((env) =>
                env.id !== event.envId
                  ? env
                  : {
                      ...env,
                      variables: env.variables.filter(
                        (variable) => variable.id !== event.variableId,
                      ),
                    },
              ),
            };
            saveSharedWorkspace(context, persisted);
            return { persisted };
          }),
        },
        LOAD_HISTORY_ENTRY: {
          actions: [
            assign(({ context, event }) => {
              // Apply the history snapshot into the active editor.
              // (OPEN_REQUEST_TAB matches by request.id and would only focus the
              // existing tab without restoring URL/headers from history.)
              const request = normalizeRequest(structuredClone(event.entry.request));
              return {
                tabs: mapActiveTab(context, (tab) => ({
                  ...tab,
                  request,
                  response: null,
                  error: null,
                  loading: false,
                  inFlightRequestId: null,
                  testResults: null,
                  ws: defaultWebSocketSession(),
                })),
                mainView: "request" as const,
                responsePanelOpen: true,
              };
            }),
            "persistLastRequest",
          ],
        },
        CLEAR_HISTORY: {
          actions: () => {
            void clearHistoryStore()
              .then(async () => {
                const windowId = await getCurrentWindowLabel().catch(() => undefined);
                await emitHistoryUpdated(windowId);
              })
              .catch((error) => {
                console.warn("Failed to clear history:", error);
              });
          },
        },
        SET_THEME: {
          actions: assign(({ event }) => {
            saveThemeMode(event.theme);
            return { theme: event.theme };
          }),
        },
        SET_EXPLORER_COLLAPSED: {
          actions: assign(({ context, event }) => {
            saveLayoutPreferences({
              explorerCollapsed: event.collapsed,
              explorerWidth: context.explorerWidth,
            });
            return { explorerCollapsed: event.collapsed };
          }),
        },
        TOGGLE_EXPLORER_COLLAPSED: {
          actions: assign(({ context }) => {
            const explorerCollapsed = !context.explorerCollapsed;
            const mainView =
              !explorerCollapsed && context.mainView !== "request"
                ? ("request" as const)
                : context.mainView;
            saveLayoutPreferences({
              explorerCollapsed,
              explorerWidth: context.explorerWidth,
            });
            return { explorerCollapsed, mainView };
          }),
        },
        SET_EXPLORER_WIDTH: {
          actions: assign(({ context, event }) => {
            saveLayoutPreferences({
              explorerCollapsed: context.explorerCollapsed,
              explorerWidth: event.width,
            });
            return { explorerWidth: event.width };
          }),
        },
        HYDRATE_APP: {
          actions: assign(({ event }) => {
            const windowId = event.windowId;
            const session = event.persisted.windowSessions[windowId];
            const pending = event.pendingInit;

            let tabs: RequestTabState[];
            let activeTabId: string;
            let mainView: MainView;

            if (pending?.initialRequest) {
              const tab = createTabState(structuredClone(pending.initialRequest));
              tabs = [tab];
              activeTabId = tab.id;
              mainView = pending.mainView ?? "request";
            } else if (session?.tabs.length) {
              tabs = session.tabs.map(normalizeTabState);
              activeTabId = session.activeTabId;
              mainView = session.mainView;
            } else {
              const initialTab = createTabState(event.persisted.lastRequest);
              tabs = [initialTab];
              activeTabId = initialTab.id;
              mainView = pending?.mainView ?? "overview";
            }

            const explorerCollapsed = mainView !== "request";

            return {
              windowId,
              persisted: event.persisted,
              tabs,
              activeTabId,
              mainView,
              requestTab: session?.requestTab ?? "params",
              consoleOpen: session?.consoleOpen ?? false,
              responsePanelOpen: session?.responsePanelOpen ?? true,
              sidebarSearch: session?.sidebarSearch ?? "",
              overviewFilter: session?.sidebarSearch
                ? { ...defaultOverviewFilter(), query: session.sidebarSearch }
                : defaultOverviewFilter(),
              user: event.user,
              explorerCollapsed,
            };
          }),
        },
        SYNC_WORKSPACE: {
          actions: assign(({ context, event }) => ({
            persisted: {
              ...event.persisted,
              windowSessions: {
                ...event.persisted.windowSessions,
                [context.windowId]: buildWindowSession({
                  tabs: context.tabs,
                  activeTabId: context.activeTabId,
                  mainView: context.mainView,
                  requestTab: context.requestTab,
                  consoleOpen: context.consoleOpen,
                  responsePanelOpen: context.responsePanelOpen,
                  sidebarSearch: context.sidebarSearch,
                }),
              },
            },
          })),
        },
        RESET_WORKSPACE: {
          actions: [
            assign(() => {
              const persisted = defaultPersistedState();
              const initialTab = createTabState(persisted.lastRequest);
              return {
                persisted,
                tabs: [initialTab],
                activeTabId: initialTab.id,
                mainView: "overview" as MainView,
                requestTab: "params" as RequestTab,
                consoleOpen: false,
                responsePanelOpen: true,
                sidebarSearch: "",
                overviewFilter: defaultOverviewFilter(),
                user: null,
              };
            }),
            () => {
              void clearUserSession();
            },
          ],
        },
        PERSIST_WINDOW_SESSION: {
          actions: ({ context }) => {
            persistLastRequest(context, false);
          },
        },
        SET_OVERVIEW_FILTER: {
          actions: assign({
            overviewFilter: ({ context, event }) => ({
              ...context.overviewFilter,
              ...event.patch,
            }),
          }),
        },
        RESET_OVERVIEW_FILTER: {
          actions: assign({ overviewFilter: defaultOverviewFilter }),
        },
        SIGN_IN: {
          actions: [
            assign(({ context, event }) => ({
              user: event.user,
              persisted: event.persisted,
              ...tabsFromPersisted(event.persisted, context.windowId),
            })),
            ({ event }) => {
              toast.success(`Welcome, ${event.user.name}`);
            },
          ],
        },
        SIGN_OUT: {
          actions: [
            assign(() => {
              const persisted = defaultPersistedState();
              const initialTab = createTabState(persisted.lastRequest);
              return {
                user: null,
                persisted,
                tabs: [initialTab],
                activeTabId: initialTab.id,
                mainView: "overview" as MainView,
                requestTab: "params" as RequestTab,
                consoleOpen: false,
                responsePanelOpen: true,
                sidebarSearch: "",
                overviewFilter: defaultOverviewFilter(),
              };
            }),
            () => {
              toast.info("Signed out");
            },
          ],
        },
        SET_TEST_RESULTS: {
          actions: assign(({ context, event }) => ({
            tabs: mapActiveTab(context, (tab) => ({
              ...tab,
              testResults: event.results,
            })),
          })),
        },
        WS_CONNECT: {
          actions: "startActiveTabWebSocket",
        },
        WS_SET_AUTO_RECONNECT: {
          actions: assign(({ context, event }) => ({
            tabs: mapActiveTab(context, (tab) => ({
              ...tab,
              ws: {
                ...tab.ws,
                autoReconnect: event.enabled,
              },
            })),
          })),
        },
        WS_CONNECT_STARTED: {
          actions: assign(({ context, event }) => ({
            tabs: mapTabById(context, event.tabId, (tab) => {
              const reconnecting = (tab.ws.reconnectAttempts ?? 0) > 0 || Boolean(tab.ws.lastEventId);
              return {
                ...tab,
                ws: {
                  ...defaultWebSocketSession(),
                  status: "connecting",
                  messages: reconnecting ? tab.ws.messages : [],
                  lastEventId: tab.ws.lastEventId ?? null,
                  lastRetryMs: tab.ws.lastRetryMs ?? null,
                  autoReconnect: tab.ws.autoReconnect ?? true,
                  reconnectAttempts: tab.ws.reconnectAttempts ?? 0,
                  userClosed: false,
                },
              };
            }),
          })),
        },
        WS_CONNECT_COMPLETE: {
          actions: [
            assign(({ context, event }) => ({
              tabs: mapTabById(context, event.tabId, (tab) => ({
                ...tab,
                ws: {
                  ...tab.ws,
                  connectionId: event.connectionId,
                  status: "open",
                  handshakeStatus: event.status,
                  handshakeHeaders: event.headers,
                  subprotocol: event.subprotocol ?? null,
                  error: null,
                  userClosed: false,
                  reconnectAttempts: 0,
                  graphqlAcked: false,
                  graphqlSubscriptionIds: [],
                },
              })),
            })),
            ({ context, event }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              const label = isSseProtocol(tab?.request.protocol ?? "http")
                ? "SSE connected"
                : tab?.request.bodyKind === "graphql"
                  ? "GraphQL WS connected"
                  : "WebSocket connected";
              const detail = event.subprotocol
                ? `Protocol: ${event.subprotocol}`
                : "Connection established";
              toast.success(label, detail);
            },
          ],
        },
        WS_CONNECT_FAILED: {
          actions: [
            assign(({ context, event }) => ({
              tabs: mapTabById(context, event.tabId, (tab) => ({
                ...tab,
                ws: {
                  ...defaultWebSocketSession(),
                  status: "error",
                  error: event.error,
                  messages: tab.ws.messages,
                  lastEventId: tab.ws.lastEventId ?? null,
                  lastRetryMs: tab.ws.lastRetryMs ?? null,
                  autoReconnect: tab.ws.autoReconnect ?? true,
                  reconnectAttempts: tab.ws.reconnectAttempts ?? 0,
                },
              })),
            })),
            ({ context, event }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              const label = isSseProtocol(tab?.request.protocol ?? "http")
                ? "SSE connection failed"
                : "WebSocket connection failed";
              toast.error(label, event.error);
            },
          ],
        },
        WS_DISCONNECT: {
          actions: [
            ({ context, event }) => {
              const tabId = event.tabId ?? context.activeTabId;
              clearSseReconnectTimer(tabId);
              const tab = context.tabs.find((item) => item.id === tabId);
              if (tab) disconnectTabWebSocket(tab);
            },
            assign(({ context, event }) => {
              const tabId = event.tabId ?? context.activeTabId;
              return {
                tabs: mapTabById(context, tabId, (tab) => ({
                  ...tab,
                  ws: {
                    ...tab.ws,
                    connectionId: null,
                    status: "closed",
                    userClosed: true,
                    reconnectAttempts: 0,
                  },
                })),
              };
            }),
            ({ context, event }) => {
              const tabId = event.tabId ?? context.activeTabId;
              const tab = context.tabs.find((item) => item.id === tabId);
              toast.info(
                isSseProtocol(tab?.request.protocol ?? "http")
                  ? "SSE disconnected"
                  : "WebSocket disconnected",
              );
            },
          ],
        },
        WS_SEND: {
          actions: assign(({ context, event }) => {
            const tab = getActiveTab(context);
            if (!tab?.ws.connectionId || tab.ws.status !== "open") return {};
            void wsSend(tab.ws.connectionId, event.data, event.binary ?? false);
            const frame = event.binary ? null : parseGraphqlWsFrame(event.data);
            return {
              tabs: mapActiveTab(context, (current) => {
                let next = appendWsMessage(current, {
                  id: createId("ws"),
                  direction: "outgoing",
                  data: event.data,
                  binary: event.binary ?? false,
                  timestamp: Date.now(),
                  event: frame?.type,
                  eventId: frame?.id,
                });
                if (!frame) return next;
                let ids = next.ws.graphqlSubscriptionIds ?? [];
                if (frame.type === "subscribe" && frame.id && !ids.includes(frame.id)) {
                  ids = [...ids, frame.id];
                }
                if (frame.type === "complete" && frame.id) {
                  ids = ids.filter((id) => id !== frame.id);
                }
                return {
                  ...next,
                  ws: {
                    ...next.ws,
                    graphqlSubscriptionIds: ids,
                  },
                };
              }),
            };
          }),
        },
        WS_PING: {
          actions: ({ context }) => {
            const tab = getActiveTab(context);
            if (!tab?.ws.connectionId || tab.ws.status !== "open") return;
            void wsPing(tab.ws.connectionId);
          },
        },
        WS_MESSAGE_RECEIVED: {
          actions: assign(({ context, event }) => ({
            tabs: context.tabs.map((tab) => {
              if (tab.id !== event.tabId || tab.ws.connectionId !== event.connectionId) {
                return tab;
              }
              const frame =
                event.event || event.binary
                  ? null
                  : parseGraphqlWsFrame(event.data);
              const frameType = event.event ?? frame?.type;
              const frameId = event.eventId ?? frame?.id;
              const next = appendWsMessage(tab, {
                id: createId("ws"),
                direction: "incoming",
                data: event.data,
                binary: event.binary,
                timestamp: event.timestamp,
                event: frameType,
                eventId: frameId,
                retryMs: event.retryMs,
              });

              let graphqlAcked = next.ws.graphqlAcked ?? false;
              let ids = next.ws.graphqlSubscriptionIds ?? [];
              if (frameType === "connection_ack") {
                graphqlAcked = true;
              }
              if (frameType === "complete" && frameId) {
                ids = ids.filter((id) => id !== frameId);
              }

              return {
                ...next,
                ws: {
                  ...next.ws,
                  lastEventId: event.eventId ?? next.ws.lastEventId,
                  lastRetryMs: event.retryMs ?? next.ws.lastRetryMs,
                  graphqlAcked,
                  graphqlSubscriptionIds: ids,
                },
              };
            }),
          })),
        },
        WS_CLOSED: {
          actions: [
            assign(({ context, event }) => ({
              tabs: context.tabs.map((tab) => {
                if (tab.id !== event.tabId || tab.ws.connectionId !== event.connectionId) {
                  return tab;
                }
                const shouldReconnect =
                  isSseProtocol(tab.request.protocol) &&
                  !tab.ws.userClosed &&
                  tab.ws.autoReconnect !== false;
                const attempts = shouldReconnect ? (tab.ws.reconnectAttempts ?? 0) + 1 : 0;
                return {
                  ...tab,
                  ws: {
                    ...tab.ws,
                    connectionId: null,
                    status: "closed",
                    closeCode: event.code,
                    closeReason: event.reason,
                    reconnectAttempts: attempts,
                  },
                };
              }),
            })),
            ({ context, event, self }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              if (!tab || !isSseProtocol(tab.request.protocol)) return;
              if (tab.ws.userClosed || tab.ws.autoReconnect === false) return;
              const attempts = tab.ws.reconnectAttempts ?? 0;
              if (attempts > SSE_MAX_RECONNECT_ATTEMPTS) {
                toast.error(
                  "SSE reconnect stopped",
                  `Exceeded ${SSE_MAX_RECONNECT_ATTEMPTS} attempts`,
                );
                return;
              }
              const delay =
                tab.ws.lastRetryMs && tab.ws.lastRetryMs > 0
                  ? tab.ws.lastRetryMs
                  : SSE_DEFAULT_RETRY_MS;
              clearSseReconnectTimer(tab.id);
              const handle = setTimeout(() => {
                sseReconnectTimers.delete(tab.id);
                self.send({ type: "WS_CONNECT", tabId: tab.id });
              }, delay);
              sseReconnectTimers.set(tab.id, handle);
              toast.info("SSE reconnecting", `Retry in ${delay}ms (attempt ${attempts})`);
            },
          ],
        },
        WS_ERROR: {
          actions: [
            assign(({ context, event }) => ({
              tabs: context.tabs.map((tab) => {
                if (tab.id !== event.tabId || tab.ws.connectionId !== event.connectionId) {
                  return tab;
                }
                return {
                  ...tab,
                  ws: {
                    ...tab.ws,
                    connectionId: null,
                    status: "error",
                    error: event.message,
                  },
                };
              }),
            })),
            ({ context, event }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              const label = isSseProtocol(tab?.request.protocol ?? "http")
                ? "SSE error"
                : "WebSocket error";
              toast.error(label, event.message);
            },
          ],
        },
        SEND: {
          actions: "startActiveTabRequest",
        },
        SEND_STARTED: {
          actions: assign(({ context, event }) => ({
            tabs: mapTabById(context, event.tabId, (tab) => ({
              ...tab,
              loading: true,
              error: null,
              testResults: null,
              inFlightRequestId: event.requestId,
            })),
          })),
        },
        SEND_COMPLETE: {
          actions: [
            assign(({ context, event }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              if (!tab || tab.inFlightRequestId !== event.requestId) {
                return {};
              }

              return {
                tabs: mapTabById(context, event.tabId, (current) => ({
                  ...current,
                  loading: false,
                  inFlightRequestId: null,
                  response: event.response,
                  error: null,
                  testResults: event.testResults,
                })),
              };
            }),
            ({ context }) => {
              persistLastRequest(context);
            },
          ],
        },
        SEND_FAILED: {
          actions: [
            assign(({ context, event }) => {
              const tab = context.tabs.find((item) => item.id === event.tabId);
              if (!tab || tab.inFlightRequestId !== event.requestId) {
                return {};
              }

              return {
                tabs: mapTabById(context, event.tabId, (current) => ({
                  ...current,
                  loading: false,
                  inFlightRequestId: null,
                  response: null,
                  error: event.error,
                  testResults: null,
                })),
              };
            }),
          ],
        },
        CANCEL_SEND: {
          actions: [
            ({ context, event }) => {
              const tabId = event.tabId ?? context.activeTabId;
              const tab = context.tabs.find((item) => item.id === tabId);
              if (tab?.inFlightRequestId) {
                void cancelHttpRequest(tab.inFlightRequestId);
                toast.info("Request cancelled");
              }
            },
          ],
        },
      },
    },
  },
});

export function selectActiveTab(context: AppMachineContext): RequestTabState | undefined {
  return getActiveTab(context);
}

export function selectWorkspaceEnvironment(context: AppMachineContext): Environment | null {
  return getWorkspaceEnvironment(context);
}

export function selectActiveEnvironment(context: AppMachineContext): Environment | null {
  return getTabEnvironment(context);
}

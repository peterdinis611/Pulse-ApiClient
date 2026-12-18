export type HttpMethod =
  | "GET"
  | "POST"
  | "PUT"
  | "PATCH"
  | "DELETE"
  | "HEAD"
  | "OPTIONS"
  | "QUERY";

export type BodyKind = "none" | "json" | "raw" | "form" | "multipart" | "graphql";
export type AuthType = "none" | "inherit" | "bearer" | "basic" | "apiKey" | "oauth2";
export type OAuth2GrantType = "client_credentials" | "authorization_code" | "device_code";
export type ApiKeyLocation = "header" | "query";
export type MultipartFieldType = "text" | "file";
export type SidebarTab = "collections" | "history" | "environments";
export type MainView =
  | "overview"
  | "request"
  | "environments"
  | "settings"
  | "docs"
  | "mcp"
  | "agent";

export type RequestProtocol = "http" | "websocket" | "sse" | "grpc";

export type WebSocketStatus = "idle" | "connecting" | "open" | "closing" | "closed" | "error";

export type WebSocketMessage = {
  id: string;
  direction: "incoming" | "outgoing";
  data: string;
  binary: boolean;
  timestamp: number;
  /** SSE `event:` field (named event type). */
  event?: string;
  /** SSE `id:` field (Last-Event-ID resume). */
  eventId?: string;
  /** SSE `retry:` field in milliseconds. */
  retryMs?: number;
};

export type WebSocketSession = {
  connectionId: string | null;
  status: WebSocketStatus;
  messages: WebSocketMessage[];
  handshakeStatus?: number;
  handshakeHeaders?: Array<{ key: string; value: string }>;
  /** Negotiated Sec-WebSocket-Protocol (e.g. graphql-transport-ws). */
  subprotocol?: string | null;
  closeCode?: number;
  closeReason?: string;
  error?: string | null;
  /** Last SSE event id — sent as Last-Event-ID on reconnect. */
  lastEventId?: string | null;
  /** Last SSE retry hint from the stream (ms). */
  lastRetryMs?: number | null;
  /** SSE: automatically reconnect using Last-Event-ID after the stream ends. */
  autoReconnect?: boolean;
  /** Internal: user clicked Disconnect — skip auto-reconnect once. */
  userClosed?: boolean;
  /** SSE auto-reconnect attempts since the last successful connect. */
  reconnectAttempts?: number;
  /** GraphQL-WS: true after connection_ack. */
  graphqlAcked?: boolean;
  /** GraphQL-WS: active subscription ids. */
  graphqlSubscriptionIds?: string[];
};

export type RequestTabState = {
  id: string;
  request: ApiRequest;
  /** When set, this tab uses the environment instead of the workspace default. */
  environmentId?: string | null;
  /** Collection this tab inherits from (auth, scripts, variables). */
  collectionId?: string | null;
  /** Folder path within the collection, if any. */
  folder?: string | null;
  /** Saved collection item this tab was opened from, if any. */
  savedRequestId?: string | null;
  response: HttpResponse | null;
  error: string | null;
  loading: boolean;
  inFlightRequestId: string | null;
  testResults: TestRunResult | null;
  ws: WebSocketSession;
};

export type KeyValue = {
  id: string;
  key: string;
  value: string;
  enabled: boolean;
  /** Mask the current value in the UI. */
  secret?: boolean;
  /** Snapshot used by Reset — Postman-style initial vs current. */
  initialValue?: string;
};

export type MultipartField = {
  id: string;
  key: string;
  value: string;
  enabled: boolean;
  fieldType: MultipartFieldType;
  fileName?: string;
  mimeType?: string;
};

export type AuthConfig = {
  authType: AuthType;
  bearerToken: string;
  basicUsername: string;
  basicPassword: string;
  apiKeyKey: string;
  apiKeyValue: string;
  apiKeyIn: ApiKeyLocation;
  oauthGrantType: OAuth2GrantType;
  oauthTokenUrl: string;
  oauthAuthorizeUrl: string;
  oauthClientId: string;
  oauthClientSecret: string;
  oauthScope: string;
  oauthRedirectUri: string;
  oauthRefreshToken: string;
  oauthCodeVerifier: string;
  oauthAuthCode: string;
};

export type ApiRequest = {
  id: string;
  name: string;
  protocol: RequestProtocol;
  method: HttpMethod;
  url: string;
  headers: KeyValue[];
  query: KeyValue[];
  bodyKind: BodyKind;
  body: string;
  graphqlQuery: string;
  graphqlVariables: string;
  graphqlOperationName: string;
  form: KeyValue[];
  multipart: MultipartField[];
  pathParams: KeyValue[];
  auth: AuthConfig;
  tests: string;
  preRequestScript: string;
  /** Saved response snapshots for this request (“how it should look”). */
  examples: RequestExample[];
  /** Optional JSON Schema used to validate the last response body. */
  responseSchema?: string;
};

export type ExampleMatchers = {
  query?: Array<{ key: string; value: string }>;
  headers?: Array<{ key: string; value: string }>;
  bodyIncludes?: string;
};

export type RequestExample = {
  id: string;
  name: string;
  savedAt: string;
  response: HttpResponse;
  /** Optional mock-server matchers (beta). */
  matchers?: ExampleMatchers;
};

export type HttpResponse = {
  status: number;
  statusText: string;
  headers: Array<{ key: string; value: string }>;
  body: string;
  /** `"utf8"` (default) or `"base64"` for binary/media bodies. */
  bodyEncoding?: "utf8" | "base64" | string | null;
  elapsedMs: number;
  sizeBytes: number;
  contentType?: string | null;
  fromCache?: boolean;
  cacheAgeMs?: number | null;
  requestId?: string | null;
  /** DNS lookup for this request, if the resolver ran. */
  dnsMs?: number | null;
  /** TCP + TLS + wait until first byte, after DNS. */
  tlsMs?: number | null;
  /** Time until response headers. */
  ttfbMs?: number | null;
  /** Time to read the body after headers. */
  downloadMs?: number | null;
  /** Wall-clock total (headers + body). */
  totalMs?: number | null;
};

export type HttpEngineStats = {
  activeRequests: number;
  maxConcurrent: number;
  cacheEntries: number;
  cacheMemoryEntries: number;
  cacheDiskEntries: number;
  cacheHits: number;
  totalCompleted: number;
  totalFailed: number;
  defaultTimeoutMs: number;
};

export type HttpSettings = {
  httpMaxConcurrent: number;
  httpTimeoutMs: number;
  httpCacheEnabled: boolean;
  httpCacheTtlSec: number;
  httpCacheDiskEnabled: boolean;
  httpSslVerify: boolean;
  httpProxy: string | null;
  httpFollowRedirects: boolean;
  httpMaxRedirects: number;
  httpUserAgent: string | null;
  httpSendCookies: boolean;
  httpStoreCookies: boolean;
  httpConnectTimeoutMs: number;
  httpDefaultOrigin: string | null;
  httpDefaultReferer: string | null;
  httpClientCertPath?: string | null;
  httpClientKeyPath?: string | null;
  httpCaCertPath?: string | null;
};

export type AppSettings = HttpSettings & {
  theme: string;
  customThemeCssPath?: string | null;
  locale?: string | null;
  customLanguageJsonPath?: string | null;
  collectionsFolderPath?: string | null;
};

export type FolderConfig = {
  path: string;
  auth?: AuthConfig;
  variables?: KeyValue[];
  preRequestScript?: string;
  tests?: string;
};

export type CollectionGroup = {
  id: string;
  name: string;
  source: "pulse" | "postman" | "bruno" | "insomnia";
  folders: string[];
  auth?: AuthConfig;
  variables?: KeyValue[];
  preRequestScript?: string;
  tests?: string;
  folderConfigs?: FolderConfig[];
};

export type SavedRequest = {
  id: string;
  name: string;
  collectionId: string;
  folder?: string;
  request: ApiRequest;
  filePath?: string;
};

export type Environment = {
  id: string;
  name: string;
  variables: KeyValue[];
};

export type HistoryEntry = {
  id: string;
  sentAt: string;
  request: ApiRequest;
  response?: Pick<HttpResponse, "status" | "elapsedMs" | "sizeBytes">;
  source?: "desktop" | "agent" | "cli";
};

export type RequestTab =
  | "params"
  | "headers"
  | "body"
  | "auth"
  | "pre-request"
  | "tests"
  | "code"
  | "examples";

export type TestCaseResult = {
  name: string;
  passed: boolean;
  message?: string | null;
};

export type TestRunResult = {
  passed: number;
  failed: number;
  total: number;
  results: TestCaseResult[];
};

export const HTTP_METHODS: HttpMethod[] = [
  "GET",
  "POST",
  "PUT",
  "PATCH",
  "DELETE",
  "HEAD",
  "OPTIONS",
  "QUERY",
];

export const BODY_KINDS: { id: BodyKind; label: string }[] = [
  { id: "none", label: "None" },
  { id: "json", label: "JSON" },
  { id: "graphql", label: "GraphQL" },
  { id: "raw", label: "Raw" },
  { id: "form", label: "Form URL Encoded" },
  { id: "multipart", label: "Form Data" },
];

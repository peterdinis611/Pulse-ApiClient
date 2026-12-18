import type { RequestProtocol } from "@/types";

export function inferProtocolFromUrl(url: string): RequestProtocol {
  const normalized = url.trim().toLowerCase();
  if (normalized.startsWith("ws://") || normalized.startsWith("wss://")) {
    return "websocket";
  }
  return "http";
}

export function isWebSocketProtocol(protocol: RequestProtocol): boolean {
  return protocol === "websocket";
}

export function isSseProtocol(protocol: RequestProtocol): boolean {
  return protocol === "sse";
}

/** Experimental: UI foundation only; no protobuf reflection or invocation yet. */
export function isGrpcProtocol(protocol: RequestProtocol): boolean {
  return protocol === "grpc";
}

export type GrpcTarget = { host: string; service: string; method: string };

/** Mirrors `pulse_core::grpc::parse_grpc_target` (`grpc://host:port/pkg.Service/Method`). */
export function parseGrpcTarget(url: string): GrpcTarget {
  const trimmed = url.trim();
  const schemeAt = trimmed.indexOf("://");
  const withoutScheme = schemeAt >= 0 ? trimmed.slice(schemeAt + 3) : trimmed;
  const withoutQuery = withoutScheme.split(/[?#]/)[0] ?? "";
  const slash = withoutQuery.indexOf("/");
  const host = slash >= 0 ? withoutQuery.slice(0, slash) : withoutQuery;
  const path = slash >= 0 ? withoutQuery.slice(slash + 1) : "";
  const [service = "", method = ""] = path.split("/").filter(Boolean);
  return { host, service, method };
}

export function buildGrpcUrl(host: string, service: string, method: string): string {
  let url = `grpc://${host.trim()}`;
  const svc = service.trim();
  const mtd = method.trim();
  if (svc) {
    url += `/${svc}`;
    if (mtd) url += `/${mtd}`;
  }
  return url;
}

export function isStreamProtocol(protocol: RequestProtocol): boolean {
  return protocol === "websocket" || protocol === "sse";
}

export function defaultWebSocketSession() {
  return {
    connectionId: null,
    status: "idle" as const,
    messages: [],
    error: null,
    lastEventId: null as string | null,
    lastRetryMs: null as number | null,
    autoReconnect: true,
    userClosed: false,
    reconnectAttempts: 0,
    subprotocol: null as string | null,
    graphqlAcked: false,
    graphqlSubscriptionIds: [] as string[],
  };
}

/** Default wait when the stream ends without a `retry:` field. */
export const SSE_DEFAULT_RETRY_MS = 3000;
export const SSE_MAX_RECONNECT_ATTEMPTS = 25;

/** Methods commonly used for SSE (GET stream, POST for AI/chat streams). */
export const SSE_METHODS = ["GET", "POST"] as const;

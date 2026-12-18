import { describe, expect, it } from "vitest";
import {
  defaultWebSocketSession,
  inferProtocolFromUrl,
  buildGrpcUrl,
  isGrpcProtocol,
  isSseProtocol,
  isStreamProtocol,
  parseGrpcTarget,
  isWebSocketProtocol,
  SSE_DEFAULT_RETRY_MS,
  SSE_MAX_RECONNECT_ATTEMPTS,
  SSE_METHODS,
} from "@/lib/protocol";

describe("protocol helpers", () => {
  it("infers websocket from ws/wss urls", () => {
    expect(inferProtocolFromUrl("wss://example.com/graphql")).toBe("websocket");
    expect(inferProtocolFromUrl("ws://localhost:4000")).toBe("websocket");
    expect(inferProtocolFromUrl("https://api.example.com")).toBe("http");
  });

  it("classifies stream protocols", () => {
    expect(isWebSocketProtocol("websocket")).toBe(true);
    expect(isSseProtocol("sse")).toBe(true);
    expect(isStreamProtocol("sse")).toBe(true);
    expect(isStreamProtocol("websocket")).toBe(true);
    expect(isStreamProtocol("http")).toBe(false);
  });

  it("classifies experimental gRPC without treating it as a stream protocol", () => {
    expect(isGrpcProtocol("grpc")).toBe(true);
    expect(isGrpcProtocol("http")).toBe(false);
    expect(isStreamProtocol("grpc")).toBe(false);
    expect(isWebSocketProtocol("grpc")).toBe(false);
  });

  it("parses and rebuilds gRPC targets", () => {
    expect(parseGrpcTarget("grpc://localhost:50051/helloworld.Greeter/SayHello")).toEqual({
      host: "localhost:50051",
      service: "helloworld.Greeter",
      method: "SayHello",
    });
    expect(parseGrpcTarget("host:443")).toEqual({ host: "host:443", service: "", method: "" });
    expect(buildGrpcUrl("localhost:50051", "a.B", "C")).toBe("grpc://localhost:50051/a.B/C");
    expect(buildGrpcUrl("localhost:50051", "", "C")).toBe("grpc://localhost:50051");
  });

  it("defaults websocket session for SSE resume fields", () => {
    const session = defaultWebSocketSession();
    expect(session.autoReconnect).toBe(true);
    expect(session.lastEventId).toBeNull();
    expect(session.lastRetryMs).toBeNull();
    expect(session.reconnectAttempts).toBe(0);
    expect(session.graphqlSubscriptionIds).toEqual([]);
  });

  it("exposes SSE reconnect defaults", () => {
    expect(SSE_DEFAULT_RETRY_MS).toBe(3000);
    expect(SSE_MAX_RECONNECT_ATTEMPTS).toBeGreaterThan(0);
    expect(SSE_METHODS).toContain("GET");
    expect(SSE_METHODS).toContain("POST");
  });
});

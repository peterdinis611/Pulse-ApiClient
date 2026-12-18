import { describe, expect, it } from "vitest";
import type { CollectionRunResult } from "@/lib/collection-runner";
import { createRequest, createSavedRequest } from "@/lib/helpers";
import { junitFilename, toJunitPayload } from "@/lib/junit-export";

describe("junit-export", () => {
  it("slims steps for pulse-core and builds a stable filename", () => {
    const saved = createSavedRequest(createRequest({ name: "List users" }), { name: "List users" });
    const result = {
      collectionId: "c1",
      collectionName: "My API",
      passed: 0,
      failed: 1,
      totalTests: 1,
      iterations: 1,
      steps: [
        {
          saved,
          error: "boom",
          response: { status: 500, elapsedMs: 42, body: "x".repeat(1000), headers: [] },
        },
      ],
    } as unknown as CollectionRunResult;

    const payload = toJunitPayload(result);
    expect(payload.steps[0]).toEqual({
      saved: { name: "List users" },
      response: { status: 500, elapsedMs: 42 },
      error: "boom",
      testResults: null,
    });
    expect(junitFilename(result, new Date("2026-12-18T10:00:00Z"))).toBe(
      "my-api-2026-12-18.junit.xml",
    );
  });
});

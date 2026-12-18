import { describe, expect, it } from "vitest";
import { inspectCollectionImport } from "@/lib/collection-io";
import { countHarRequests, isHarArchive } from "@/lib/har-import";

const har = JSON.stringify({
  log: {
    version: "1.2",
    entries: [
      { request: { method: "GET", url: "https://api.test/users" } },
      { request: { method: "POST", url: "https://api.test/users" } },
      { request: { method: "GET", url: "chrome-extension://x" } },
    ],
  },
});

describe("har-import", () => {
  it("detects HAR archives only", () => {
    expect(isHarArchive(har)).toBe(true);
    expect(isHarArchive("{}")).toBe(false);
    expect(isHarArchive("not json")).toBe(false);
    expect(isHarArchive(JSON.stringify({ log: {} }))).toBe(false);
  });

  it("counts importable http(s) entries", () => {
    expect(countHarRequests(har)).toBe(2);
  });

  it("is recognised by collection import inspection", () => {
    const inspection = inspectCollectionImport(har);
    expect(inspection.format).toBe("har");
    expect(inspection.requestCount).toBe(2);
    expect(inspection.collectionCount).toBe(1);
  });
});

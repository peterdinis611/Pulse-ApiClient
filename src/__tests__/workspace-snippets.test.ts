import { describe, expect, it } from "vitest";
import {
  insertSnippetIntoScript,
  snippetsForScope,
  type WorkspaceSnippet,
} from "@/lib/workspace-snippets";

const snippet = (id: string, scope: WorkspaceSnippet["scope"]): WorkspaceSnippet => ({
  id,
  name: id,
  scope,
  origin: "shared",
  content: "pulse.environment.set('a','1');\n",
});

describe("workspace-snippets", () => {
  it("filters by tab scope and keeps unscoped snippets", () => {
    const all = [snippet("a", "pre-request"), snippet("b", "tests"), snippet("c", "any")];
    expect(snippetsForScope(all, "tests").map((item) => item.id)).toEqual(["b", "c"]);
    expect(snippetsForScope(all, "pre-request").map((item) => item.id)).toEqual(["a", "c"]);
  });

  it("appends with a provenance comment", () => {
    const item = snippet("snippets/auth.pre.js", "pre-request");
    expect(insertSnippetIntoScript("", item)).toBe(
      "// snippet: snippets/auth.pre.js\npulse.environment.set('a','1');\n",
    );
    expect(insertSnippetIntoScript("x();\n", item)).toBe(
      "x();\n\n// snippet: snippets/auth.pre.js\npulse.environment.set('a','1');\n",
    );
  });
});

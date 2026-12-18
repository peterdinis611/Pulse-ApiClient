import { describe, expect, it } from "vitest";
import { createEnvironment, createKeyValue, createRequest } from "@/lib/helpers";
import {
  collectSecretRefs,
  findMissingSecrets,
  formatMissingSecrets,
} from "@/lib/missing-secrets";

describe("missing-secrets", () => {
  it("collects unique secret refs across url, headers, body and auth", () => {
    const request = createRequest({
      url: "https://api.test/{{secret.region}}",
      headers: [
        createKeyValue({ key: "Authorization", value: "Bearer {{secret.api_token}}" }),
        createKeyValue({ key: "X-Off", value: "{{secret.disabled}}", enabled: false }),
      ],
      body: '{"k":"{{ secret.api_token }}"}',
      auth: { ...createRequest().auth, authType: "basic", basicPassword: "{{secret.db.pass}}" },
    });
    expect(collectSecretRefs(request)).toEqual(["region", "api_token", "db.pass"]);
  });

  it("ignores plain variables", () => {
    const request = createRequest({ url: "{{baseUrl}}/users" });
    expect(collectSecretRefs(request)).toEqual([]);
  });

  it("reports secrets missing from env, extra layers, or with blank values", () => {
    const request = createRequest({
      url: "{{baseUrl}}",
      headers: [createKeyValue({ key: "A", value: "{{secret.a}} {{secret.b}} {{secret.c}}" })],
    });
    const env = createEnvironment("t");
    env.variables = [createKeyValue({ key: "secret.a", value: "1" }), createKeyValue({ key: "b", value: "  " })];
    const missing = findMissingSecrets(request, env, [createKeyValue({ key: "c", value: "x" })]);
    expect(missing).toEqual(["b"]);
    expect(formatMissingSecrets(missing)).toBe("{{secret.b}}");
  });
});

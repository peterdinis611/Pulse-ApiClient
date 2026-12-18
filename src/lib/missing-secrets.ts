import type { ApiRequest, Environment, KeyValue } from "@/types";

const SECRET_REF = /\{\{\s*secret\.([a-zA-Z0-9_.-]+)\s*\}\}/g;

function enabledRows(rows: KeyValue[] | undefined): KeyValue[] {
  return (rows ?? []).filter((row) => row.enabled !== false);
}

/** Every string field of a request that can carry `{{secret.*}}` at send time. */
export function requestTemplateStrings(request: ApiRequest): string[] {
  const out: string[] = [request.url, request.body ?? "", request.graphqlQuery ?? "", request.graphqlVariables ?? ""];
  for (const rows of [request.headers, request.query, request.pathParams, request.form]) {
    for (const row of enabledRows(rows)) out.push(row.key, row.value);
  }
  for (const field of request.multipart ?? []) {
    if (field.enabled === false) continue;
    out.push(field.key, field.fieldType === "file" ? "" : field.value);
  }
  const auth = request.auth;
  if (auth) {
    out.push(
      auth.bearerToken,
      auth.basicUsername,
      auth.basicPassword,
      auth.apiKeyKey,
      auth.apiKeyValue,
      auth.oauthTokenUrl,
      auth.oauthClientId,
      auth.oauthClientSecret,
      auth.oauthScope,
    );
  }
  return out.filter((text): text is string => typeof text === "string" && text.includes("{{"));
}

/** Unique secret names (without the `secret.` prefix) referenced by a request, in first-seen order. */
export function collectSecretRefs(request: ApiRequest): string[] {
  const seen = new Set<string>();
  for (const text of requestTemplateStrings(request)) {
    for (const match of text.matchAll(SECRET_REF)) seen.add(match[1]!);
  }
  return [...seen];
}

/** Secret is known when an enabled variable named `secret.NAME` or `NAME` has a non-empty value (same lookup as send-time substitution). */
export function isSecretKnown(name: string, variables: KeyValue[]): boolean {
  return variables.some((item) => {
    if (!item.enabled) return false;
    const key = item.key.trim();
    return (key === `secret.${name}` || key === name) && item.value.trim() !== "";
  });
}

export function findMissingSecrets(
  request: ApiRequest,
  environment: Environment | null | undefined,
  ...extraLayers: Array<KeyValue[] | undefined>
): string[] {
  const refs = collectSecretRefs(request);
  if (refs.length === 0) return [];
  const variables = [...(environment?.variables ?? []), ...extraLayers.flatMap((layer) => layer ?? [])];
  return refs.filter((name) => !isSecretKnown(name, variables));
}

export function formatMissingSecrets(names: string[]): string {
  return names.map((name) => `{{secret.${name}}}`).join(", ");
}

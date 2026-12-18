//! MCP tool schemas (`tools/list`).
use serde_json::{json, Value};

pub(crate) fn tools() -> Value {
    json!([
        {
            "name": "pulse_interpolate",
            "description": "Expand Pulse {{variables}} using env + workspace secrets",
            "inputSchema": {
                "type": "object",
                "required": ["template"],
                "properties": {
                    "template": { "type": "string" },
                    "env": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "pulse_workspace_list",
            "description": "List collections and requests in PULSE_WORKSPACE",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_workspace_read",
            "description": "Read a saved request from the Git workspace by id, name, or filePath",
            "inputSchema": { "type": "object", "required": ["id"], "properties": { "id": { "type": "string" } } }
        },
        {
            "name": "pulse_workspace_write",
            "description": "Write a saved request YAML into the Git workspace",
            "inputSchema": {
                "type": "object",
                "required": ["saved", "groupName"],
                "properties": { "saved": { "type": "object" }, "groupName": { "type": "string" } }
            }
        },
        {
            "name": "pulse_workspace_send",
            "description": "Send a saved YAML request by id. Mutating methods need confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" },
                    "envName": { "type": "string" },
                    "env": { "type": "object", "additionalProperties": { "type": "string" } },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_workspace_envs",
            "description": "List environments in PULSE_WORKSPACE",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_workspace_history",
            "description": "Read agent history.jsonl from PULSE_WORKSPACE/.pulse/",
            "inputSchema": {
                "type": "object",
                "properties": { "limit": { "type": "integer", "default": 20 } }
            }
        },
        {
            "name": "pulse_workspace_pending",
            "description": "List mutating MCP calls waiting in .pulse/pending",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_workspace_search",
            "description": "Search YAML requests by id, name, method, or URL",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" } }
            }
        },
        {
            "name": "pulse_workspace_delete",
            "description": "Delete a YAML request. Requires confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": { "id": { "type": "string" }, "confirm": { "type": "boolean" } }
            }
        },
        {
            "name": "pulse_workspace_status",
            "description": "Summarize PULSE_WORKSPACE counts, secret key names, and git branch/dirty state",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_git_status",
            "description": "Git porcelain status for PULSE_WORKSPACE (branch, dirty, ahead/behind, files)",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_git_add",
            "description": "Stage paths under PULSE_WORKSPACE (git add). Requires confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["paths"],
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" } },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_git_commit",
            "description": "Commit staged changes in PULSE_WORKSPACE. Requires confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["message"],
                "properties": {
                    "message": { "type": "string" },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_git_diff_stat",
            "description": "git diff --stat HEAD for PULSE_WORKSPACE (falls back to status --short)",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_memory_list",
            "description": "List agent memory facts (workspace and/or local scope)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scope": { "type": "string", "enum": ["workspace", "local"], "description": "Omit for both scopes" }
                }
            }
        },
        {
            "name": "pulse_memory_get",
            "description": "Get one memory fact by key",
            "inputSchema": {
                "type": "object",
                "required": ["key"],
                "properties": {
                    "key": { "type": "string" },
                    "scope": { "type": "string", "enum": ["workspace", "local"] }
                }
            }
        },
        {
            "name": "pulse_memory_search",
            "description": "Search memory facts by substring across key/value/tags",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": { "query": { "type": "string" } }
            }
        },
        {
            "name": "pulse_memory_upsert",
            "description": "Create or update a memory fact. Requires confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["key", "value"],
                "properties": {
                    "key": { "type": "string" },
                    "value": { "type": "string" },
                    "scope": { "type": "string", "enum": ["workspace", "local"], "default": "workspace" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "note": { "type": "string" },
                    "expiresAt": { "type": "string", "description": "ISO-8601 expiry" },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_memory_delete",
            "description": "Delete a memory fact by key. Requires confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["key"],
                "properties": {
                    "key": { "type": "string" },
                    "scope": { "type": "string", "enum": ["workspace", "local"] },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_rag_search",
            "description": "Hybrid search over the workspace RAG index (history, memory, requests)",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "default": 8 },
                    "markdown": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "pulse_rag_reindex",
            "description": "Rebuild the RAG index from history + memory + saved requests",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_rag_related",
            "description": "Find RAG docs related to a seed string (method URL, name, etc.)",
            "inputSchema": {
                "type": "object",
                "required": ["seed"],
                "properties": {
                    "seed": { "type": "string" },
                    "limit": { "type": "integer", "default": 6 }
                }
            }
        },
        {
            "name": "pulse_workspace_init",
            "description": "Create pulse.yaml + collections/ + environments/ under PULSE_WORKSPACE (or workspace path)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspace": { "type": "string" },
                    "name": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_workspace_migrate",
            "description": "Migrate Pulse JSON dumps under the workspace into YAML",
            "inputSchema": {
                "type": "object",
                "properties": { "workspace": { "type": "string" } }
            }
        },
        {
            "name": "pulse_contract",
            "description": "Check YAML workspace contracts, or pass schema+body / previous+current for schema/breaking diffs",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "schema": { "type": "object" },
                    "body": {},
                    "previous": {},
                    "current": {}
                }
            }
        },
        {
            "name": "pulse_schema",
            "description": "Validate a JSON body against a (subset) JSON Schema",
            "inputSchema": {
                "type": "object",
                "required": ["body", "schema"],
                "properties": {
                    "body": {},
                    "schema": { "type": "object" }
                }
            }
        },
        {
            "name": "pulse_diff",
            "description": "Unified line diff between two JSON values",
            "inputSchema": {
                "type": "object",
                "required": ["left", "right"],
                "properties": {
                    "left": {},
                    "right": {}
                }
            }
        },
        {
            "name": "pulse_curl",
            "description": "Parse a cURL command into a Pulse request. Pass send=true to execute it.",
            "inputSchema": {
                "type": "object",
                "required": ["command"],
                "properties": {
                    "command": { "type": "string" },
                    "send": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "pulse_sse",
            "description": "Parse SSE text offline, or collect events from a URL (event/id/retry/data)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "SSE document to parse offline" },
                    "url": { "type": "string" },
                    "method": { "type": "string", "default": "GET" },
                    "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                    "body": { "type": "string" },
                    "maxEvents": { "type": "integer", "default": 50 },
                    "timeoutMs": { "type": "integer", "default": 30000 },
                    "lastEventId": { "type": "string" },
                    "event": { "type": "string", "description": "Only keep events with this event: name" }
                }
            }
        },
        {
            "name": "pulse_graphql_ws",
            "description": "Build or parse graphql-ws / graphql-transport-ws frames",
            "inputSchema": {
                "type": "object",
                "required": ["kind"],
                "properties": {
                    "kind": {
                        "type": "string",
                        "enum": [
                            "protocols",
                            "connection_init",
                            "subscribe",
                            "start",
                            "complete",
                            "stop",
                            "ping",
                            "pong",
                            "parse"
                        ]
                    },
                    "id": { "type": "string" },
                    "query": { "type": "string" },
                    "variables": {},
                    "operationName": { "type": "string" },
                    "payload": { "type": "object" },
                    "auth": { "type": "object" },
                    "text": { "type": "string" },
                    "bearerToken": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_graphql",
            "description": "GraphQL helpers: send/introspect over HTTP, or offline body/summarize/format/operations",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {
                        "type": "string",
                        "enum": ["send", "body", "summarize", "examples", "format", "operations", "validate", "errors", "introspection_query"],
                        "description": "Default send when url is set; offline helpers otherwise"
                    },
                    "url": { "type": "string" },
                    "query": { "type": "string" },
                    "graphqlQuery": { "type": "string" },
                    "variables": {},
                    "graphqlVariables": {},
                    "operationName": { "type": "string" },
                    "bearerToken": { "type": "string" },
                    "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                    "confirm": { "type": "boolean" },
                    "introspect": { "type": "boolean" },
                    "body": { "type": "string", "description": "Response/introspection JSON for summarize/format" },
                    "document": { "type": "string", "description": "GraphQL document for operations" }
                }
            }
        },
        {
            "name": "pulse_send",
            "description": "Send one HTTP request. Mutating methods need confirm=true.",
            "inputSchema": {
                "type": "object",
                "required": ["url"],
                "properties": {
                    "method": { "type": "string" },
                    "url": { "type": "string" },
                    "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                    "query": { "type": "object", "additionalProperties": { "type": "string" } },
                    "body": { "type": "string" },
                    "bodyKind": { "type": "string" },
                    "bearerToken": { "type": "string" },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_run_tests",
            "description": "Run a Pulse/Postman test script against a saved response (boa JS engine)",
            "inputSchema": {
                "type": "object",
                "required": ["script"],
                "properties": {
                    "script": { "type": "string" },
                    "response": { "type": "object" },
                    "body": { "type": "string" },
                    "status": { "type": "integer" }
                }
            }
        },
        {
            "name": "pulse_pre_request",
            "description": "Run a pre-request script and return environment mutations",
            "inputSchema": {
                "type": "object",
                "required": ["script"],
                "properties": {
                    "script": { "type": "string" },
                    "env": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "pulse_run_collection",
            "description": "Run a collection from PULSE_WORKSPACE (or a full CollectionRunInput). Mutating requests need confirm=true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "collectionId": { "type": "string" },
                    "folderPath": { "type": "string" },
                    "envName": { "type": "string" },
                    "input": { "type": "object" },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_openapi_list",
            "description": "List OpenAPI 3 operations (method, path, summary, url, example body, response schema)",
            "inputSchema": {
                "type": "object",
                "required": ["spec"],
                "properties": {
                    "spec": { "description": "OpenAPI document as a JSON object or string" }
                }
            }
        },
        {
            "name": "pulse_mock_start",
            "description": "Start the local mock (default 127.0.0.1:4010, optional port) from workspace examples or explicit routes. Each MockRoute may include matchQuery, matchHeaders, and matchBodyIncludes matchers.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "delayMs": { "type": "integer", "default": 0 },
                    "port": { "type": "integer", "description": "Optional bind port (default 4010; 0 = ephemeral)" },
                    "routes": {
                        "type": "array",
                        "description": "Optional MockRoute[]: method, path, status, body, contentType, headers, exampleName, matchQuery[{key,value}], matchHeaders[{key,value}], matchBodyIncludes"
                    }
                }
            }
        },
        {
            "name": "pulse_mock_stop",
            "description": "Stop the local mock server started by pulse_mock_start",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_agent",
            "description": "Local intent router (no LLM). Offline-safe: help, curl/sse, workspace status/history, memory, RAG, GraphQL summarize, OpenAPI import/list, show env, export curl, check contract, response diff, start mock (phrases match desktop Agent).",
            "inputSchema": {
                "type": "object",
                "required": ["input"],
                "properties": {
                    "input": { "type": "string", "description": "Natural utterance, pasted curl/SSE, memory, or RAG command" },
                    "body": { "type": "string", "description": "GraphQL introspection/response JSON for summarize" },
                    "document": { "type": "string", "description": "OpenAPI JSON for import/list intents" },
                    "diffLeft": { "type": "string", "description": "Left body for response_diff" },
                    "diffRight": { "type": "string", "description": "Right body for response_diff" },
                    "payload": { "description": "HttpRequestPayload object or JSON string for export curl" },
                    "workspace": { "type": "string", "description": "Override PULSE_WORKSPACE" },
                    "historyLimit": { "type": "integer", "default": 15 }
                }
            }
        },
        {
            "name": "pulse_format_curl",
            "description": "Format an HttpRequestPayload as a cURL command",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": { "description": "HttpRequestPayload object" },
                    "payload": { "description": "Alias for request" }
                }
            }
        },
        {
            "name": "pulse_snippet",
            "description": "Generate a code snippet (curl/fetch/httpie/python/axios/okhttp/reqwest/swift/all) from a request payload",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": { "description": "HttpRequestPayload object" },
                    "payload": { "description": "Alias for request" },
                    "format": { "type": "string", "default": "curl" }
                }
            }
        },
        {
            "name": "pulse_openapi_convert",
            "description": "Convert an OpenAPI/Swagger document into a Pulse collection dump",
            "inputSchema": {
                "type": "object",
                "required": ["spec"],
                "properties": {
                    "spec": { "description": "OpenAPI document as a JSON object or string" }
                }
            }
        },
        {
            "name": "pulse_openapi_export",
            "description": "Export Pulse collection dump JSON as an OpenAPI 3 document",
            "inputSchema": {
                "type": "object",
                "required": ["payload"],
                "properties": {
                    "payload": { "description": "Pulse collectionGroups/collections dump" }
                }
            }
        },
        {
            "name": "pulse_path_params",
            "description": "Apply :id / {id} path params to a URL",
            "inputSchema": {
                "type": "object",
                "required": ["url"],
                "properties": {
                    "url": { "type": "string" },
                    "params": {
                        "type": "array",
                        "description": "EnvVariable-like objects: {key,value,enabled?}",
                        "items": { "type": "object" }
                    }
                }
            }
        },
        {
            "name": "pulse_prepare",
            "description": "Interpolate a Pulse ApiRequest with env vars and return prepared request + HttpRequestPayload",
            "inputSchema": {
                "type": "object",
                "required": ["request"],
                "properties": {
                    "request": { "description": "ApiRequestDto JSON object" },
                    "env": {
                        "type": "array",
                        "description": "EnvVariable[] for substitution",
                        "items": { "type": "object" }
                    }
                }
            }
        },
        {
            "name": "pulse_json_path",
            "description": "Read a dotted/bracket JSON path from a JSON value",
            "inputSchema": {
                "type": "object",
                "required": ["value", "path"],
                "properties": {
                    "value": { "description": "JSON value or stringified JSON" },
                    "path": { "type": "string", "description": "e.g. data.items[0].id" }
                }
            }
        },
        {
            "name": "pulse_pretty",
            "description": "Pretty-print JSON when possible (pulse-core pretty_any)",
            "inputSchema": {
                "type": "object",
                "required": ["raw"],
                "properties": { "raw": { "type": "string" } }
            }
        },
        {
            "name": "pulse_unified_lines",
            "description": "Unified line diff rows (same/add/del) for two text bodies",
            "inputSchema": {
                "type": "object",
                "required": ["left", "right"],
                "properties": {
                    "left": { "type": "string" },
                    "right": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_rag_prune",
            "description": "Prune old 4xx docs from the workspace RAG index",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "olderThanDays": { "type": "integer", "default": 30 },
                    "maxDocs": { "type": "integer", "default": 5000 }
                }
            }
        },
        {
            "name": "pulse_format_unified",
            "description": "Format a unified diff string from two text bodies (context lines)",
            "inputSchema": {
                "type": "object",
                "required": ["left", "right"],
                "properties": {
                    "left": { "type": "string" },
                    "right": { "type": "string" },
                    "context": { "type": "integer", "default": 3 }
                }
            }
        },
        {
            "name": "pulse_validate_schema",
            "description": "Validate a JSON instance against a JSON Schema",
            "inputSchema": {
                "type": "object",
                "required": ["schema"],
                "properties": {
                    "body": {},
                    "instance": {},
                    "schema": {}
                }
            }
        },
        {
            "name": "pulse_json_assert",
            "description": "Run Pulse JSON assertion suite against a response body/status",
            "inputSchema": {
                "type": "object",
                "required": ["assertions"],
                "properties": {
                    "assertions": { "description": "JSON array of assertion objects" },
                    "response": {},
                    "body": { "type": "string" },
                    "status": { "type": "integer" }
                }
            }
        },
        {
            "name": "pulse_diff_report",
            "description": "Structured JSON diff report (added/removed/changed counts + rows)",
            "inputSchema": {
                "type": "object",
                "required": ["a", "b"],
                "properties": {
                    "a": {},
                    "b": {},
                    "left": {},
                    "right": {}
                }
            }
        },
        {
            "name": "pulse_diff_paths",
            "description": "List JSON path-level changes between two objects",
            "inputSchema": {
                "type": "object",
                "required": ["a", "b"],
                "properties": {
                    "a": {},
                    "b": {},
                    "left": {},
                    "right": {}
                }
            }
        },
        {
            "name": "pulse_sse_summarize",
            "description": "Summarize a pasted SSE document (event counts, latest id/retry)",
            "inputSchema": {
                "type": "object",
                "required": ["text"],
                "properties": { "text": { "type": "string" } }
            }
        },
        {
            "name": "pulse_graphql_examples",
            "description": "Build example GraphQL operations from an introspection body",
            "inputSchema": {
                "type": "object",
                "required": ["body"],
                "properties": {
                    "body": { "type": "string", "description": "Introspection JSON" },
                    "limit": { "type": "integer", "default": 8 }
                }
            }
        },
        {
            "name": "pulse_memory_prune",
            "description": "Delete expired workspace/local memory facts",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_redact",
            "description": "Redact workspace secrets (and optional secrets map) from a JSON value",
            "inputSchema": {
                "type": "object",
                "required": ["value"],
                "properties": {
                    "value": {},
                    "json": {},
                    "secrets": { "type": "object" }
                }
            }
        },
        {
            "name": "pulse_ws_close_label",
            "description": "Human label for a WebSocket close code",
            "inputSchema": {
                "type": "object",
                "properties": { "code": { "type": "integer", "default": 1000 } }
            }
        },
        {
            "name": "pulse_pending_write",
            "description": "Write a pending mutation payload under .pulse/pending (confirm=true)",
            "inputSchema": {
                "type": "object",
                "required": ["confirm"],
                "properties": {
                    "id": { "type": "string", "default": "mutation" },
                    "payload": {},
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_graphql_validate",
            "description": "Validate a GraphQL query + variables without sending",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "query": { "type": "string" },
                    "variables": {},
                    "operationName": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_graphql_errors",
            "description": "Count GraphQL errors in a response body",
            "inputSchema": {
                "type": "object",
                "required": ["body"],
                "properties": { "body": { "type": "string" } }
            }
        },
        {
            "name": "pulse_diff_raw",
            "description": "Line/JSON raw diff report for two text bodies",
            "inputSchema": {
                "type": "object",
                "required": ["left", "right"],
                "properties": {
                    "left": { "type": "string" },
                    "right": { "type": "string" },
                    "report": { "type": "boolean", "description": "true = structured report", "default": true }
                }
            }
        },
        {
            "name": "pulse_rag_upsert",
            "description": "Upsert one or more RAG documents into the workspace index",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "doc": { "type": "object", "description": "Single {id,kind,text,meta?}" },
                    "docs": { "type": "array", "items": { "type": "object" } },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_rag_remove",
            "description": "Remove RAG documents by id (confirm=true)",
            "inputSchema": {
                "type": "object",
                "required": ["ids", "confirm"],
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_rag_context",
            "description": "Search RAG and return a markdown context block for LLM prompts",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "default": 6 }
                }
            }
        },
        {
            "name": "pulse_memory_markdown",
            "description": "Format workspace memory facts as markdown",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scope": { "type": "string" },
                    "title": { "type": "string", "default": "Memory" }
                }
            }
        },
        {
            "name": "pulse_workspace_save",
            "description": "Save a full GitWorkspacePayload dump (confirm=true)",
            "inputSchema": {
                "type": "object",
                "required": ["payload", "confirm"],
                "properties": {
                    "payload": {},
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_workspace_export_openapi",
            "description": "Export the loaded PULSE_WORKSPACE as OpenAPI 3.0",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "collectionId": { "type": "string", "description": "Optional collection filter" }
                }
            }
        },
        {
            "name": "pulse_history_append",
            "description": "Append an entry to .pulse/history.jsonl (confirm=true)",
            "inputSchema": {
                "type": "object",
                "required": ["entry", "confirm"],
                "properties": {
                    "entry": {},
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_request_yaml",
            "description": "Serialize a saved request (or workspace id) to YAML text",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "request": {}
                }
            }
        },
        {
            "name": "pulse_is_mutating",
            "description": "Return whether an HTTP method is mutating",
            "inputSchema": {
                "type": "object",
                "required": ["method"],
                "properties": { "method": { "type": "string" } }
            }
        },
        {
            "name": "pulse_inherit",
            "description": "Apply collection/folder inheritance to a request (auth + scripts)",
            "inputSchema": {
                "type": "object",
                "required": ["request"],
                "properties": {
                    "request": {},
                    "collectionId": { "type": "string" },
                    "collection": {},
                    "folder": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_merge_vars",
            "description": "Merge EnvVariable layers (later wins) and optional key=value mutations",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "layers": { "type": "array", "items": { "type": "array" } },
                    "mutations": {
                        "type": "object",
                        "additionalProperties": { "type": "string" }
                    }
                }
            }
        },
        {
            "name": "pulse_secrets_keys",
            "description": "List secret keys from workspace .env / secrets (values not returned)",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pulse_parse_remember",
            "description": "Parse `key=value` remember phrasing into a pair",
            "inputSchema": {
                "type": "object",
                "required": ["raw"],
                "properties": { "raw": { "type": "string" } }
            }
        },

        {
            "name": "pulse_bench",
            "description": "Repeat a collection run and compare p95 against baseline/budget",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "collectionId": { "type": "string" },
                    "envName": { "type": "string" },
                    "repeats": { "type": "integer", "default": 5 },
                    "factor": { "type": "number", "default": 1.2 },
                    "p95Budget": { "type": "number" },
                    "baseline": {},
                    "confirm": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_har",
            "description": "Import a HAR file into a Pulse dump (or export=true for reverse)",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" },
                    "export": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_import_collection",
            "description": "Import Postman/Bruno/Insomnia collection into a Pulse dump",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "format": { "type": "string", "enum": ["auto", "postman", "bruno", "insomnia"] },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_export_collection",
            "description": "Export a Pulse dump to postman|bruno|insomnia",
            "inputSchema": {
                "type": "object",
                "required": ["format"],
                "properties": {
                    "format": { "type": "string", "enum": ["postman", "bruno", "insomnia"] },
                    "collection": {},
                    "path": { "type": "string" },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_write_collection",
            "description": "Write a Pulse dump JSON to PULSE_OUT / .pulse/out",
            "inputSchema": {
                "type": "object",
                "required": ["collection"],
                "properties": {
                    "collection": {},
                    "name": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_openapi",
            "description": "Convert an OpenAPI/Swagger file into a Pulse dump",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_export_openapi",
            "description": "Export a Pulse dump / file as OpenAPI 3.0 (alias of pulse_openapi_export)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "collection": {},
                    "payload": {},
                    "path": { "type": "string" },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_workspace_import_openapi",
            "description": "Import OpenAPI ops into PULSE_WORKSPACE as YAML requests",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "collection": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_junit",
            "description": "Write JUnit XML from last run or a result object",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "result": {},
                    "suiteName": { "type": "string" },
                    "name": { "type": "string" },
                    "inline": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_history_analytics",
            "description": "Latency / fail-rate summary over a history entry array (Overview parity)",
            "inputSchema": {
                "type": "object",
                "required": ["entries"],
                "properties": {
                    "entries": {
                        "description": "History array, or JSON string / { history: [...] }",
                        "type": ["array", "string", "object"]
                    },
                    "history": { "type": "array" },
                    "topN": { "type": "integer" },
                    "markdown": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_grpc",
            "description": "Experimental gRPC helpers: describe URL, status name, or parse trailers",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "description": "describe | status | trailers"
                    },
                    "url": { "type": "string" },
                    "code": { "type": "integer" },
                    "raw": { "type": "string", "description": "Trailer text for action=trailers" }
                }
            }
        },
        {
            "name": "pulse_last_run",
            "description": "Return the last collection run (summary by default, full=true for raw)",
            "inputSchema": {
                "type": "object",
                "properties": { "full": { "type": "boolean" } }
            }
        },
        {
            "name": "pulse_validate_run",
            "description": "Validate last-run steps against responseSchema (or body+schema)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "result": {},
                    "body": {},
                    "schema": {}
                }
            }
        },
        {
            "name": "pulse_filter_sse",
            "description": "Parse SSE text and optionally filter by event name",
            "inputSchema": {
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string" },
                    "event": { "type": "string" }
                }
            }
        },
        {
            "name": "pulse_route_agent",
            "description": "Route agent input to an intent without executing it",
            "inputSchema": {
                "type": "object",
                "required": ["input"],
                "properties": { "input": { "type": "string" } }
            }
        },
        {
            "name": "pulse_pretty_sorted",
            "description": "Pretty-print JSON with sorted object keys",
            "inputSchema": {
                "type": "object",
                "required": ["raw"],
                "properties": { "raw": { "type": "string" } }
            }
        },
        {
            "name": "pulse_logs",
            "description": "Read or clear the pulse-log ring buffer; optionally set level (trace|debug|info|warn|error|off)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer" },
                    "level": { "type": "string" },
                    "clear": { "type": "boolean" }
                }
            }
        },
        {
            "name": "pulse_help",
            "description": "List Pulse MCP tools, prompts, and workspace resources",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}


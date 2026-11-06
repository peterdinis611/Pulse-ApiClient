//! MCP prompt templates (parity with Python `mcp_prompts`).
use serde_json::{json, Value};

#[derive(Clone, Copy)]
struct PromptArg {
    name: &'static str,
    description: &'static str,
    required: bool,
}

struct PromptDef {
    name: &'static str,
    description: &'static str,
    arguments: &'static [PromptArg],
}

pub(crate) fn list_prompts() -> Vec<Value> {
    PROMPTS
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "description": p.description,
                "arguments": p.arguments.iter().map(|a| json!({
                    "name": a.name,
                    "description": a.description,
                    "required": a.required,
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(crate) fn get_prompt(name: &str, arguments: &Value) -> Result<Value, String> {
    let prompt = PROMPTS
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("Unknown prompt: {name}"))?;
    let messages = render_prompt(name, arguments)?;
    Ok(json!({
        "description": prompt.description,
        "messages": messages
    }))
}

fn arg(arguments: &Value, key: &str) -> String {
    arguments
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn user_text(text: impl Into<String>) -> Value {
    json!({
        "role": "user",
        "content": { "type": "text", "text": text.into() }
    })
}

fn render_prompt(name: &str, arguments: &Value) -> Result<Vec<Value>, String> {
    Ok(match name {
        "workspace_status" => vec![user_text(
            "Call pulse_workspace_status. If needed, also read pulse://workspace/pending and pulse://workspace/git.",
        )],
        "run_collection" => {
            let cid = arg(arguments, "collectionId");
            let env = arg(arguments, "envName");
            let mut s = String::from("Call pulse_run_collection. ");
            if !cid.is_empty() {
                s.push_str(&format!("collectionId=`{cid}`. "));
            }
            if !env.is_empty() {
                s.push_str(&format!("envName=`{env}`. "));
            }
            s.push_str("Mutating methods need confirm=true.");
            vec![user_text(s)]
        }
        "send_request" => {
            let id = arg(arguments, "id");
            let text = if id.is_empty() {
                "If id is unknown, pulse_workspace_search first. Then pulse_workspace_send. Mutating methods need confirm=true.".into()
            } else {
                format!("Call pulse_workspace_send with id=`{id}`. Mutating methods need confirm=true.")
            };
            vec![user_text(text)]
        }
        "contract_check" => vec![user_text(
            "Call pulse_contract. Report ok and each error. If ok=true, say so in one sentence.",
        )],
        "git_review" => vec![user_text(
            "1. Call pulse_git_diff_stat and pulse_git_status.\n2. Summarize changed files.\n3. Only if the user agrees: pulse_git_add then pulse_git_commit with confirm=true.",
        )],
        "memory_search" => {
            let q = arg(arguments, "query");
            let q = if q.is_empty() { "…".into() } else { q };
            vec![user_text(format!(
                "Call pulse_memory_search with query=`{q}`. Print key=value for each hit."
            ))]
        }
        "rag_search" => {
            let q = arg(arguments, "query");
            let q = if q.is_empty() { "…".into() } else { q };
            vec![user_text(format!(
                "Call pulse_rag_search with query=`{q}`, markdown=true. If the index is missing, call pulse_rag_reindex first. Do not dump the whole index."
            ))]
        }
        "curl_import" => {
            let cmd = arg(arguments, "command");
            let send = arguments.get("send") == Some(&json!(true)) || arg(arguments, "send") == "true";
            let mut s = String::from("Call pulse_curl with command. ");
            if !cmd.is_empty() {
                s.push_str(&format!("command=`{cmd}`. "));
            }
            s.push_str(&format!("send={send}."));
            vec![user_text(s)]
        }
        "graphql_introspect" => {
            let url = arg(arguments, "url");
            let mut s = String::from(
                "Call pulse_graphql with kind=introspect. Summarize query/mutation types; optionally kind=examples.",
            );
            if !url.is_empty() {
                s.push_str(&format!(" url=`{url}`."));
            }
            vec![user_text(s)]
        }
        "compare_bodies" => {
            let a = arg(arguments, "a");
            let b = arg(arguments, "b");
            vec![user_text(format!(
                "Call pulse_diff or pulse_diff_report with the two bodies. a=`{}` b=`{}`",
                if a.is_empty() { "…" } else { &a },
                if b.is_empty() { "…" } else { &b },
            ))]
        }
        "agent_help" => vec![user_text(
            "Call pulse_agent with input=`help` and list enabled offline intents.",
        )],
        "validate_schema" => {
            let body = arg(arguments, "body");
            let schema = arg(arguments, "schema");
            vec![user_text(format!(
                "Call pulse_validate_schema with the instance body and JSON Schema. body=`{}` schema=`{}`",
                if body.is_empty() { "…" } else { &body },
                if schema.is_empty() { "…" } else { &schema },
            ))]
        }
        "export_workspace_openapi" => {
            let cid = arg(arguments, "collectionId");
            let mut s = String::from("Call pulse_workspace_export_openapi.");
            if !cid.is_empty() {
                s.push_str(&format!(" collectionId=`{cid}`."));
            }
            vec![user_text(s)]
        }
        "rag_context" => {
            let q = arg(arguments, "query");
            let q = if q.is_empty() { "…".into() } else { q };
            vec![user_text(format!(
                "Call pulse_rag_context with query=`{q}` and return the markdown block as-is."
            ))]
        }
        "bench_collection" => {
            let cid = arg(arguments, "collectionId");
            let mut s = String::from(
                "Call pulse_bench (repeats=5). Mutating methods need confirm=true. Summarize p95 and errors.",
            );
            if !cid.is_empty() {
                s.push_str(&format!(" collectionId=`{cid}`."));
            }
            vec![user_text(s)]
        }
        "har_import" => {
            let path = arg(arguments, "path");
            vec![user_text(format!(
                "Call pulse_har with path=`{}` then summarize request count.",
                if path.is_empty() { "…" } else { &path }
            ))]
        }
        "contract_after_run" => vec![user_text(
            "1. Call pulse_run_collection (confirm if mutating).\n2. Call pulse_validate_run.\n3. Call pulse_contract.\nReport failures briefly.",
        )],
        _ => return Err(format!("Unknown prompt: {name}")),
    })
}

static PROMPTS: &[PromptDef] = &[
    PromptDef {
        name: "workspace_status",
        description: "Summarize Git workspace status, pending mutations, and history.",
        arguments: &[],
    },
    PromptDef {
        name: "run_collection",
        description: "Run a Pulse collection from the workspace and explain failures.",
        arguments: &[
            PromptArg {
                name: "collectionId",
                description: "Collection id or name",
                required: false,
            },
            PromptArg {
                name: "envName",
                description: "Environment id or name",
                required: false,
            },
        ],
    },
    PromptDef {
        name: "send_request",
        description: "Send a saved workspace request (confirm required for mutating methods).",
        arguments: &[PromptArg {
            name: "id",
            description: "Request id, name, or filePath",
            required: false,
        }],
    },
    PromptDef {
        name: "contract_check",
        description: "Run pulse_contract on the current workspace.",
        arguments: &[],
    },
    PromptDef {
        name: "git_review",
        description: "Review git status/diff and optionally stage+commit with confirm.",
        arguments: &[],
    },
    PromptDef {
        name: "memory_search",
        description: "Search structured workspace memory facts.",
        arguments: &[PromptArg {
            name: "query",
            description: "Search query",
            required: true,
        }],
    },
    PromptDef {
        name: "rag_search",
        description: "Search the local RAG index over history and facts.",
        arguments: &[PromptArg {
            name: "query",
            description: "Search query",
            required: true,
        }],
    },
    PromptDef {
        name: "curl_import",
        description: "Import a cURL command into Pulse (optionally send).",
        arguments: &[
            PromptArg {
                name: "command",
                description: "Full cURL command",
                required: true,
            },
            PromptArg {
                name: "send",
                description: "true to send immediately",
                required: false,
            },
        ],
    },
    PromptDef {
        name: "graphql_introspect",
        description: "Introspect a GraphQL endpoint and summarize the schema.",
        arguments: &[PromptArg {
            name: "url",
            description: "GraphQL HTTP URL",
            required: true,
        }],
    },
    PromptDef {
        name: "compare_bodies",
        description: "Diff two JSON response bodies.",
        arguments: &[
            PromptArg {
                name: "a",
                description: "First body",
                required: true,
            },
            PromptArg {
                name: "b",
                description: "Second body",
                required: true,
            },
        ],
    },
    PromptDef {
        name: "agent_help",
        description: "List offline pulse_agent intents.",
        arguments: &[],
    },
    PromptDef {
        name: "validate_schema",
        description: "Validate a JSON body against a JSON Schema via pulse_validate_schema.",
        arguments: &[
            PromptArg {
                name: "body",
                description: "JSON instance",
                required: true,
            },
            PromptArg {
                name: "schema",
                description: "JSON Schema",
                required: true,
            },
        ],
    },
    PromptDef {
        name: "export_workspace_openapi",
        description: "Export the current PULSE_WORKSPACE as OpenAPI via pulse_workspace_export_openapi.",
        arguments: &[PromptArg {
            name: "collectionId",
            description: "Optional collection id or name",
            required: false,
        }],
    },
    PromptDef {
        name: "rag_context",
        description: "Build an LLM context block from the local RAG index.",
        arguments: &[PromptArg {
            name: "query",
            description: "Search query",
            required: true,
        }],
    },
    PromptDef {
        name: "bench_collection",
        description: "Benchmark a workspace collection and summarize p95.",
        arguments: &[PromptArg {
            name: "collectionId",
            description: "Collection id or name",
            required: false,
        }],
    },
    PromptDef {
        name: "har_import",
        description: "Import a HAR file into a Pulse dump.",
        arguments: &[PromptArg {
            name: "path",
            description: "Path to .har file",
            required: true,
        }],
    },
    PromptDef {
        name: "contract_after_run",
        description: "Run collection, validate schemas, then workspace contract.",
        arguments: &[],
    },
];

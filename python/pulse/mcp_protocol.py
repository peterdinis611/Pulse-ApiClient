"""MCP stdio protocol for Pulse (JSON-RPC, newline-delimited). No extra pip deps."""

from __future__ import annotations

import json
import os
from contextvars import ContextVar
from pathlib import Path
from typing import Any, Callable

from .agent import run_agent
from .bench import compare_bench, run_bench
from .curl import curl_to_payload, payload_to_curl
from .diff import compare as diff_compare
from .envfile import load_data_rows
from .export import to_run_input
from .graphql import (
    INTROSPECTION_QUERY,
    build_body as build_graphql_body,
    format_response as format_graphql_response,
    list_operations as list_graphql_operations,
    summarize_schema,
)
from .har import har_to_pulse
from .junit import to_junit
from .mcp_prompts import get_prompt, list_prompts
from .mcp_resources import (
    list_resource_templates,
    list_resources,
    load_last_run,
    read_resource,
    save_last_run,
    write_collection_file,
    write_out_json,
    write_out_text,
)
from .git_cmd import git_add as git_add_paths
from .git_cmd import git_commit as git_commit_message
from .git_cmd import git_diff_stat as git_diff_stat_root
from .git_cmd import git_status as git_status_root
from .memory import (
    delete_fact as memory_delete_fact,
    get_fact as memory_get_fact,
    list_facts as memory_list_facts,
    search_facts as memory_search_facts,
    upsert_fact as memory_upsert_fact,
)
from .bruno import export_bruno, import_bruno, is_bruno_collection
from .insomnia import export_insomnia, import_insomnia, is_insomnia_export
from .openapi import convert as convert_openapi
from .openapi import export_spec, load_spec
from .postman import export_postman, import_postman, is_postman_collection
from .rag import (
    format_rag_hits_markdown,
    prune_rag_index,
    rebuild_rag_index,
    related_context as rag_related_context,
    search_rag,
)
from .report import summarize_run
from .schema import validate_json
from .snippet import SNIPPET_FORMATS
from .workspace import (
    append_history as append_agent_history,
    check_workspace_files,
    delete_request as delete_workspace_request,
    import_openapi_requests,
    interpolate_value,
    is_mutating_method,
    list_environments,
    list_pending,
    list_requests as list_workspace_requests,
    load_dotenv_secrets,
    merge_variables,
    read_history,
    read_request as read_workspace_request,
    request_to_http_payload,
    search_requests,
    workspace_as_payload,
    workspace_root,
    workspace_status,
    write_pending,
    write_request as write_workspace_request,
)

PROTOCOL_VERSION = "2024-11-05"
SERVER_NAME = "pulse"
SERVER_VERSION = "2.6.0"

PYTHON_ROOT = Path(__file__).resolve().parent.parent
REPO_ROOT = PYTHON_ROOT.parent

Notify = Callable[[dict], None]
_notify: ContextVar[Notify | None] = ContextVar("pulse_mcp_notify", default=None)
_progress_token: ContextVar[object | None] = ContextVar("pulse_mcp_progress_token", default=None)


def _text(text: str, *, error: bool = False) -> dict:
    payload: dict[str, Any] = {"content": [{"type": "text", "text": text}]}
    if error:
        payload["isError"] = True
    return payload


def _json(value: object, *, error: bool = False) -> dict:
    return _text(json.dumps(value, indent=2), error=error)


def _mcp_path(path: Path) -> str:
    """Repo-relative paths in MCP JSON stay POSIX on Windows."""
    return path.as_posix()


def _headers(value: object) -> list[dict]:
    if not value:
        return []
    if isinstance(value, dict):
        return [{"key": str(k), "value": str(v), "enabled": True} for k, v in value.items()]
    if isinstance(value, list):
        return value
    raise ValueError("headers must be an object or a list of {key,value}")


def _env_map(env: object | None) -> dict[str, str]:
    if not env:
        return {}
    if isinstance(env, str):
        loaded = json.loads(env)
    else:
        loaded = env
    if not isinstance(loaded, dict):
        raise ValueError("env must be a JSON object")
    return {str(k): v if isinstance(v, str) else json.dumps(v) for k, v in loaded.items()}


def _native():
    from .native import load_native

    return load_native()


def _native_optional():
    try:
        import pulse_native
    except ImportError:
        return None
    return pulse_native


def _require_workspace() -> tuple[Path | None, dict | None]:
    root = workspace_root()
    if root is None:
        return None, _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    return root, None


def emit_step(event: dict) -> None:
    notify = _notify.get()
    if notify is None:
        return
    index = int(event.get("index") or 0)
    total = int(event.get("total") or 0)
    name = str(event.get("name") or "")
    status = str(event.get("status") or "")
    ms = event.get("ms")
    message = name
    if status:
        message = f"{name} {status}".strip()
    if ms is not None and ms != "":
        message = f"{message} {ms}ms".strip()
    token = _progress_token.get()
    if token is not None:
        progress: dict[str, Any] = {
            "progressToken": token,
            "progress": index,
            "message": message,
        }
        if total:
            progress["total"] = total
        notify({"jsonrpc": "2.0", "method": "notifications/progress", "params": progress})
    notify(
        {
            "jsonrpc": "2.0",
            "method": "notifications/pulse/step",
            "params": {
                "name": name,
                "status": status,
                "ms": ms,
                "index": index,
                "total": total,
                "error": event.get("error"),
                "failed": event.get("failed") or 0,
            },
        }
    )


def _on_native_progress(event_json: str) -> None:
    try:
        emit_step(json.loads(event_json))
    except Exception:
        return


def _run_collection_json(run_input: dict) -> dict:
    native = _native()
    payload = json.dumps(run_input)
    try:
        raw = native.run_collection_json(payload, _on_native_progress)
    except TypeError:
        raw = native.run_collection_json(payload)
    return json.loads(raw)


def _run_input_from_args(arguments: dict) -> tuple[dict | None, dict | None]:
    path = Path(arguments.get("path") or "")
    if not path.is_file():
        path = REPO_ROOT / path
    if not path.is_file():
        return None, _text(f"No such collection file: {arguments.get('path')}", error=True)
    payload = json.loads(path.read_text())
    env = _env_map(arguments.get("env"))
    data_path = arguments.get("dataPath")
    data_rows = None
    if data_path:
        data_file = Path(data_path)
        if not data_file.is_file():
            data_file = REPO_ROOT / data_path
        data_rows = load_data_rows(data_file)
    return (
        to_run_input(
            payload,
            env=env or None,
            collection_id=arguments.get("collectionId"),
            data_rows=data_rows,
        ),
        None,
    )


def tool_interpolate(arguments: dict) -> dict:
    template = arguments.get("template") or ""
    env = _env_map(arguments.get("env"))
    return _text(_native().interpolate(str(template), json.dumps(env)))


def _auth_from_args(arguments: dict) -> dict:
    if isinstance(arguments.get("auth"), dict):
        return arguments["auth"]
    if arguments.get("bearerToken"):
        return {"authType": "bearer", "bearerToken": arguments["bearerToken"]}
    if arguments.get("basicUsername") is not None or arguments.get("basicPassword"):
        return {
            "authType": "basic",
            "basicUsername": arguments.get("basicUsername") or "",
            "basicPassword": arguments.get("basicPassword") or "",
        }
    return {"authType": arguments.get("authType") or "none"}


def _http_payload(arguments: dict) -> dict:
    graphql_query = arguments.get("graphqlQuery")
    introspect = bool(arguments.get("introspect"))
    body = arguments.get("body") or ""
    body_kind = arguments.get("bodyKind")
    method = str(arguments.get("method") or "").upper()
    if introspect or graphql_query:
        query = INTROSPECTION_QUERY if introspect else str(graphql_query)
        body = build_graphql_body(query, arguments.get("graphqlVariables"), arguments.get("graphqlOperationName"))
        body_kind = "graphql"
        method = method or "POST"
    payload = {
        "method": method or "GET",
        "url": str(arguments.get("url") or ""),
        "headers": _headers(arguments.get("headers")),
        "query": _headers(arguments.get("query")),
        "bodyKind": body_kind or ("json" if body else "none"),
        "body": body,
        "form": arguments.get("form") or [],
        "multipart": arguments.get("multipart") or [],
        "auth": _auth_from_args(arguments),
    }
    return payload


def tool_send(arguments: dict) -> dict:
    url = str(arguments.get("url") or "")
    if not url:
        return _text("url is required", error=True)
    method = str(arguments.get("method") or "GET")
    if is_mutating_method(method) and arguments.get("confirm") is not True:
        root = workspace_root()
        if root is not None:
            write_pending(root, {"method": method, "url": url, "source": "agent"})
        return _text(
            "Mutating method requires confirm=true. Wrote .pulse/pending for desktop approval.",
            error=True,
        )
    payload = _http_payload(arguments)
    root = workspace_root()
    if root is not None:
        secrets = load_dotenv_secrets(root)
        native = _native()
        payload["url"] = native.interpolate(payload["url"], json.dumps(secrets))
    raw = _native().send_once_json(json.dumps(payload))
    if root is not None:
        try:
            response = json.loads(raw)
        except json.JSONDecodeError:
            response = {}
        append_agent_history(
            root,
            {
                "id": f"hist_agent_{os_id()}",
                "sentAt": _now(),
                "source": "agent",
                "request": {"method": method, "url": url},
                "response": {
                    "status": response.get("status") if isinstance(response, dict) else None,
                    "elapsedMs": response.get("elapsedMs") if isinstance(response, dict) else None,
                    "sizeBytes": response.get("sizeBytes") if isinstance(response, dict) else None,
                },
            },
        )
    return _text(raw)


def tool_run_collection(arguments: dict) -> dict:
    run_input, error = _run_input_from_args(arguments)
    if error:
        return error
    methods = [
        ((item.get("request") or {}).get("method") or "GET")
        for item in (run_input or {}).get("requests") or []
    ]
    if any(is_mutating_method(str(method)) for method in methods) and arguments.get("confirm") is not True:
        root = workspace_root()
        if root is not None:
            write_pending(root, {"kind": "collection", "path": arguments.get("path"), "source": "agent"})
        return _text(
            "Collection run includes mutating methods. Pass confirm=true after desktop approval.",
            error=True,
        )
    result = _run_collection_json(run_input or {})
    save_last_run(result)
    summary = arguments.get("summary")
    if summary is None or summary is True:
        return _json(summarize_run(result))
    return _json(result)


def tool_bench(arguments: dict) -> dict:
    run_input, error = _run_input_from_args(arguments)
    if error:
        return error
    repeats = int(arguments.get("repeats") or 5)
    factor = float(arguments.get("factor") or 1.2)
    budget = arguments.get("p95Budget")
    if budget is None:
        budget = arguments.get("budgetP95")
    p95_budget = float(budget) if budget is not None else None
    baseline_arg = arguments.get("baseline")
    baseline: dict = {}
    if isinstance(baseline_arg, dict):
        baseline = baseline_arg
    elif baseline_arg:
        baseline_path = Path(str(baseline_arg))
        if not baseline_path.is_file():
            baseline_path = REPO_ROOT / str(baseline_arg)
        if not baseline_path.is_file():
            return _text(f"No such baseline file: {baseline_arg}", error=True)
        loaded = json.loads(baseline_path.read_text())
        if not isinstance(loaded, dict):
            return _text("baseline must be a JSON object", error=True)
        baseline = loaded

    payload = run_input or {}

    def once() -> dict:
        return _run_collection_json(payload)

    def on_repeat(index: int, total: int, summary: dict) -> None:
        emit_step(
            {
                "index": index,
                "total": total,
                "name": f"bench {index}/{total}",
                "status": "fail" if (summary.get("failed") or summary.get("httpErrors")) else "ok",
                "ms": (summary.get("timing") or {}).get("p95Ms"),
                "failed": summary.get("failed") or 0,
            }
        )

    report = run_bench(once, repeats, on_repeat=on_repeat)
    errors = compare_bench(report, baseline, p95_budget=p95_budget, factor=factor)
    body = {**report, "ok": not errors, "errors": errors}
    return _json(body, error=bool(errors))


def tool_run_tests(arguments: dict) -> dict:
    script = arguments.get("script") or ""
    response = arguments.get("response")
    if isinstance(response, str):
        response = json.loads(response)
    return _text(_native().run_tests(str(script), json.dumps(response)))


def _written(payload: dict, name: str | None) -> dict:
    path = write_collection_file(payload, name)
    groups = payload.get("collectionGroups") or []
    return _json(
        {
            "path": _mcp_path(path),
            "name": (groups[0] or {}).get("name") if groups else Path(path).stem,
            "requests": len(payload.get("collections") or []),
        }
    )


def tool_openapi(arguments: dict) -> dict:
    path = Path(arguments.get("path") or "")
    if not path.is_file():
        path = REPO_ROOT / path
    if not path.is_file():
        return _text(f"No such OpenAPI file: {arguments.get('path')}", error=True)
    payload = convert_openapi(load_spec(path))
    if arguments.get("inline"):
        return _json(payload)
    return _written(payload, arguments.get("name") or path.stem)


def tool_har(arguments: dict) -> dict:
    path = Path(arguments.get("path") or "")
    if not path.is_file():
        path = REPO_ROOT / path
    if not path.is_file():
        return _text(f"No such HAR file: {arguments.get('path')}", error=True)
    payload = har_to_pulse(json.loads(path.read_text()))
    if arguments.get("inline"):
        return _json(payload)
    return _written(payload, arguments.get("name") or path.stem)


def _resolve_collection_path(arguments: dict) -> Path | None:
    path = Path(arguments.get("path") or "")
    if not path.is_file():
        path = REPO_ROOT / path
    return path if path.is_file() else None


def tool_import_collection(arguments: dict) -> dict:
    path = _resolve_collection_path(arguments)
    if path is None:
        return _text(f"No such collection file: {arguments.get('path')}", error=True)
    raw = path.read_text()
    fmt = str(arguments.get("format") or "auto")
    if fmt == "auto":
        if is_postman_collection(raw):
            fmt = "postman"
        elif is_bruno_collection(raw):
            fmt = "bruno"
        elif is_insomnia_export(raw):
            fmt = "insomnia"
        else:
            return _text("Could not detect format; pass format=postman|bruno|insomnia", error=True)
    try:
        if fmt == "postman":
            payload = import_postman(raw)
        elif fmt == "bruno":
            payload = import_bruno(raw)
        elif fmt == "insomnia":
            payload = import_insomnia(raw)
        else:
            return _text(f"Unsupported format: {fmt}", error=True)
    except Exception as error:  # noqa: BLE001 — surface parse errors to MCP
        return _text(str(error), error=True)
    if arguments.get("inline"):
        return _json(payload)
    return _written(payload, arguments.get("name") or f"{path.stem}-{fmt}")


def tool_export_collection(arguments: dict) -> dict:
    fmt = str(arguments.get("format") or "")
    if fmt not in {"postman", "bruno", "insomnia"}:
        return _text("format must be postman|bruno|insomnia", error=True)
    payload = arguments.get("collection")
    if isinstance(payload, str):
        payload = json.loads(payload)
    if not isinstance(payload, dict):
        path = _resolve_collection_path(arguments)
        if path is None:
            return _text(f"No such collection file: {arguments.get('path')}", error=True)
        payload = json.loads(path.read_text())
    groups = payload.get("collectionGroups") or []
    requests = payload.get("collections") or []
    if not groups:
        return _text("Pulse dump needs collectionGroups", error=True)
    group = groups[0]
    scoped = [
        item
        for item in requests
        if not item.get("collectionId") or item.get("collectionId") == group.get("id")
    ]
    if fmt == "postman":
        text = export_postman(group, scoped)
    elif fmt == "bruno":
        text = export_bruno(group, scoped)
    else:
        text = export_insomnia(group, scoped)
    if arguments.get("inline"):
        return _text(text)
    written = write_out_text(
        text,
        str(arguments.get("name") or f"{group.get('name') or 'collection'}-{fmt}"),
        ".json",
    )
    return _json({"path": _mcp_path(written), "format": fmt, "requests": len(scoped)})


def tool_write_collection(arguments: dict) -> dict:
    payload = arguments.get("collection")
    if isinstance(payload, str):
        payload = json.loads(payload)
    if not isinstance(payload, dict):
        return _text("collection must be a Pulse export JSON object", error=True)
    return _written(payload, arguments.get("name"))


def tool_pre_request(arguments: dict) -> dict:
    script = arguments.get("script") or ""
    env = _env_map(arguments.get("env"))
    return _text(_native().run_pre_request(str(script), json.dumps(env)))


def tool_schema(arguments: dict) -> dict:
    body = arguments.get("body")
    schema = arguments.get("schema")
    if isinstance(body, str):
        body = json.loads(body)
    if isinstance(schema, str):
        schema = json.loads(schema)
    errors = validate_json(body, schema)
    if errors:
        return _text("\n".join(errors), error=True)
    return _text("ok")


def tool_diff(arguments: dict) -> dict:
    left = arguments.get("a")
    right = arguments.get("b")
    if left is None:
        left = arguments.get("left")
    if right is None:
        right = arguments.get("right")
    if left is None or right is None:
        return _text("a and b are required", error=True)
    return _json(diff_compare(left, right))


def tool_export_openapi(arguments: dict) -> dict:
    payload = arguments.get("collection")
    if isinstance(payload, str):
        payload = json.loads(payload)
    if not isinstance(payload, dict):
        path = Path(arguments.get("path") or "")
        if not path.is_file():
            path = REPO_ROOT / path
        if not path.is_file():
            return _text(f"No such collection file: {arguments.get('path')}", error=True)
        payload = json.loads(path.read_text())
    spec = export_spec(payload)
    if arguments.get("inline"):
        return _json(spec)
    title = (spec.get("info") or {}).get("title") or "openapi"
    written = write_out_json(spec, arguments.get("name") or title)
    return _json({"path": _mcp_path(written), "title": title, "paths": len(spec.get("paths") or {})})


def tool_graphql(arguments: dict) -> dict:
    kind = str(arguments.get("kind") or "").strip().lower()
    if not kind:
        if arguments.get("url"):
            kind = "send"
        elif arguments.get("body") is not None:
            kind = "summarize"
        elif arguments.get("document") is not None:
            kind = "operations"
        else:
            kind = "body"

    if kind == "introspection_query":
        return _text(INTROSPECTION_QUERY)
    if kind == "body":
        query = arguments.get("query") or arguments.get("graphqlQuery") or ""
        variables = arguments.get("variables")
        if variables is None:
            variables = arguments.get("graphqlVariables")
        operation = arguments.get("operationName") or arguments.get("graphqlOperationName")
        try:
            return _text(build_graphql_body(str(query), variables, operation))
        except (ValueError, json.JSONDecodeError) as error:
            return _text(str(error), error=True)
    if kind == "summarize":
        body = arguments.get("body")
        if body is None:
            return _text("body is required for summarize", error=True)
        summary = summarize_schema(body if isinstance(body, (str, dict)) else json.dumps(body))
        if summary is None:
            return _text("No GraphQL __schema found in body", error=True)
        return _json(summary)
    if kind == "format":
        body = arguments.get("body")
        if body is None:
            return _text("body is required for format", error=True)
        raw = body if isinstance(body, str) else json.dumps(body)
        return _text(format_graphql_response(raw))
    if kind == "operations":
        document = str(arguments.get("document") or arguments.get("query") or "")
        if not document.strip():
            return _text("document (or query) is required", error=True)
        return _json(list_graphql_operations(document))
    if kind != "send":
        return _text(f"Unknown pulse_graphql kind: {kind}", error=True)

    url = str(arguments.get("url") or "")
    if not url:
        return _text("url is required", error=True)
    if not arguments.get("introspect") and not arguments.get("graphqlQuery") and not arguments.get("query"):
        return _text("graphqlQuery (or introspect=true) is required", error=True)
    payload_args = dict(arguments)
    if arguments.get("query") and not arguments.get("graphqlQuery"):
        payload_args["graphqlQuery"] = arguments["query"]
    if arguments.get("variables") is not None and arguments.get("graphqlVariables") is None:
        payload_args["graphqlVariables"] = arguments["variables"]
    raw = _native().send_once_json(json.dumps(_http_payload(payload_args)))
    try:
        response = json.loads(raw)
    except json.JSONDecodeError:
        return _text(raw)
    body = response.get("body") if isinstance(response, dict) else raw
    result: dict[str, Any] = {"http": response}
    if isinstance(body, str) and body.strip()[:1] in "{[":
        try:
            parsed = json.loads(body)
            result["graphql"] = parsed
            if arguments.get("introspect"):
                summary = summarize_schema(parsed)
                if summary:
                    result["schema"] = summary
        except json.JSONDecodeError:
            pass
    return _json(result)


def tool_curl(arguments: dict) -> dict:
    command = arguments.get("command") or arguments.get("curl") or ""
    if not str(command).strip():
        return _text("command is required", error=True)
    payload = curl_to_payload(str(command))
    if arguments.get("send"):
        return _text(_native().send_once_json(json.dumps(payload)))
    return _json(payload)


def tool_format_curl(arguments: dict) -> dict:
    """Pulse HTTP payload JSON → cURL (Python formatter; native when available)."""
    raw = arguments.get("request") or arguments.get("payload")
    if raw is None:
        return _text("request is required (Pulse HTTP payload object or JSON string)", error=True)
    if isinstance(raw, str):
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError as error:
            return _text(str(error), error=True)
    elif isinstance(raw, dict):
        payload = raw
    else:
        return _text("request must be an object or JSON string", error=True)
    native = _native_optional()
    if native is not None and hasattr(native, "format_curl_json"):
        try:
            return _text(native.format_curl_json(json.dumps(payload)))
        except Exception:
            pass
    return _text(payload_to_curl(payload))


def tool_agent(arguments: dict) -> dict:
    utterance = arguments.get("input") or arguments.get("utterance") or ""
    body = arguments.get("body")
    workspace = arguments.get("workspace")
    document = arguments.get("document")
    diff_left = arguments.get("diffLeft") or arguments.get("diff_left")
    diff_right = arguments.get("diffRight") or arguments.get("diff_right")
    http_payload = arguments.get("payload") or arguments.get("request")
    history_limit = arguments.get("historyLimit") or arguments.get("history_limit") or 15
    try:
        limit = int(history_limit)
    except (TypeError, ValueError):
        limit = 15
    try:
        result = run_agent(
            str(utterance),
            workspace=str(workspace) if workspace else None,
            body=str(body) if body is not None else None,
            history_limit=limit,
            source="mcp-agent",
            record_history=True,
            document=str(document) if document is not None else None,
            diff_left=str(diff_left) if diff_left is not None else None,
            diff_right=str(diff_right) if diff_right is not None else None,
            http_payload=http_payload if isinstance(http_payload, (dict, str)) else None,
        )
    except Exception as error:  # noqa: BLE001 — surface to agent
        return _text(str(error), error=True)
    return _json(result)


def tool_rag_prune(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    older = arguments.get("olderThanDays") or arguments.get("older_than_days") or 30
    max_docs = arguments.get("maxDocs") or arguments.get("max_docs") or 5000
    try:
        count = prune_rag_index(root, int(older), int(max_docs))
    except Exception as err:  # noqa: BLE001
        return _text(str(err), error=True)
    return _json({"documents": count})


def tool_path_params(arguments: dict) -> dict:
    url = str(arguments.get("url") or "")
    if not url:
        return _text("url is required", error=True)
    params = arguments.get("params") or []
    try:
        import pulse_native

        if hasattr(pulse_native, "apply_path_params_json"):
            return _text(pulse_native.apply_path_params_json(url, json.dumps(params)))
    except ImportError:
        pass
    # Soft fallback: leave tokens when native missing.
    return _text(url)


def tool_prepare(arguments: dict) -> dict:
    request = arguments.get("request")
    if isinstance(request, str):
        try:
            request = json.loads(request)
        except json.JSONDecodeError:
            return _text("request must be a JSON object", error=True)
    if not isinstance(request, dict):
        return _text("request is required", error=True)
    env = arguments.get("env") or []
    try:
        import pulse_native

        if hasattr(pulse_native, "prepare_request_json"):
            return _json(
                json.loads(pulse_native.prepare_request_json(json.dumps(request), json.dumps(env)))
            )
    except ImportError:
        pass
    return _text("prepare_request_json requires pulse_native — bun run pulse:cli:install", error=True)


def tool_json_path(arguments: dict) -> dict:
    value = arguments.get("value")
    path = str(arguments.get("path") or "")
    if value is None or not path:
        return _text("value and path are required", error=True)
    if isinstance(value, str):
        try:
            value = json.loads(value)
        except json.JSONDecodeError:
            pass
    try:
        import pulse_native

        if hasattr(pulse_native, "read_json_path_json"):
            return _json(json.loads(pulse_native.read_json_path_json(json.dumps(value), path)))
    except ImportError:
        pass
    return _text("read_json_path_json requires pulse_native — bun run pulse:cli:install", error=True)


def tool_pretty(arguments: dict) -> dict:
    raw = str(arguments.get("raw") or "")
    if not raw:
        return _text("raw is required", error=True)
    try:
        import pulse_native

        if hasattr(pulse_native, "pretty_any_json"):
            return _text(pulse_native.pretty_any_json(raw))
    except ImportError:
        pass
    try:
        return _text(json.dumps(json.loads(raw), indent=2))
    except json.JSONDecodeError:
        return _text(raw)


def tool_unified_lines(arguments: dict) -> dict:
    left = str(arguments.get("left") or "")
    right = str(arguments.get("right") or "")
    try:
        import pulse_native

        if hasattr(pulse_native, "unified_lines_json"):
            return _json(json.loads(pulse_native.unified_lines_json(left, right)))
    except ImportError:
        pass
    return _text("unified_lines_json requires pulse_native — bun run pulse:cli:install", error=True)


def tool_validate_schema(arguments: dict) -> dict:
    instance = arguments.get("body") if arguments.get("body") is not None else arguments.get("instance")
    schema = arguments.get("schema")
    if instance is None or schema is None:
        return _text("body/instance and schema are required", error=True)
    try:
        import pulse_native

        if hasattr(pulse_native, "validate_json_schema_json"):
            errors = json.loads(
                pulse_native.validate_json_schema_json(
                    json.dumps(instance) if not isinstance(instance, str) else instance,
                    json.dumps(schema) if not isinstance(schema, str) else schema,
                )
            )
            ok = len(errors) == 0
            return _json({"ok": ok, "errors": errors}, error=not ok)
    except ImportError:
        pass
    return _text("validate_json_schema_json requires pulse_native — bun run pulse:cli:install", error=True)


def tool_sse_summarize(arguments: dict) -> dict:
    text_doc = str(arguments.get("text") or "")
    if not text_doc:
        return _text("text is required", error=True)
    try:
        import pulse_native

        if hasattr(pulse_native, "summarize_sse_json"):
            return _json(json.loads(pulse_native.summarize_sse_json(text_doc)))
    except ImportError:
        pass
    return _text("summarize_sse_json requires pulse_native — bun run pulse:cli:install", error=True)


def tool_graphql_examples(arguments: dict) -> dict:
    body = arguments.get("body")
    if body is None:
        return _text("body is required (introspection JSON)", error=True)
    limit = arguments.get("limit")
    try:
        import pulse_native

        if hasattr(pulse_native, "graphql_example_queries_json"):
            raw = pulse_native.graphql_example_queries_json(
                body if isinstance(body, str) else json.dumps(body),
                int(limit) if limit is not None else None,
            )
            return _json({"examples": json.loads(raw)})
    except ImportError:
        pass
    return _text(
        "graphql_example_queries_json requires pulse_native — bun run pulse:cli:install",
        error=True,
    )


def tool_snippet(arguments: dict) -> dict:
    payload = arguments.get("request")
    if isinstance(payload, str):
        payload = json.loads(payload)
    if not isinstance(payload, dict):
        if not arguments.get("url"):
            return _text("url or request is required", error=True)
        payload = _http_payload(arguments)
    fmt = str(arguments.get("format") or "curl").lower()
    snippets = {name: builder(payload) for name, builder in SNIPPET_FORMATS.items()}
    if fmt in snippets:
        return _text(snippets[fmt])
    return _json(snippets)


def tool_last_run(arguments: dict) -> dict:
    result = load_last_run()
    if result is None:
        return _text("No last run yet. Call pulse_run_collection first.", error=True)
    if arguments.get("full"):
        return _json(result)
    return _json(summarize_run(result))


def tool_validate_run(arguments: dict) -> dict:
    body = arguments.get("body")
    schema = arguments.get("schema")
    if body is not None and schema is not None:
        return tool_schema(arguments)

    result = arguments.get("result")
    if isinstance(result, str):
        result = json.loads(result)
    if not isinstance(result, dict):
        result = load_last_run()
    if not isinstance(result, dict):
        return _text("No last run and no result provided", error=True)

    schemas_by_name: dict[str, dict] = {}
    if arguments.get("path"):
        run_input, error = _run_input_from_args({"path": arguments["path"]})
        if error:
            return error
        for saved in (run_input or {}).get("requests") or []:
            request = saved.get("request") or {}
            name = saved.get("name") or request.get("name")
            raw = (request.get("responseSchema") or "").strip()
            if name and raw:
                schemas_by_name[str(name)] = json.loads(raw)

    reports = []
    skipped = 0
    for step in result.get("steps") or []:
        saved = step.get("saved") or {}
        name = saved.get("name")
        schema_obj = schemas_by_name.get(name) if name else None
        if schema_obj is None:
            raw = ((saved.get("request") or {}).get("responseSchema") or "").strip()
            if raw:
                schema_obj = json.loads(raw)
        if not schema_obj:
            skipped += 1
            continue
        response = step.get("response") or {}
        body_text = response.get("body")
        try:
            instance = json.loads(body_text) if isinstance(body_text, str) else body_text
        except json.JSONDecodeError:
            reports.append({"name": name, "ok": False, "errors": ["body is not JSON"]})
            continue
        errors = validate_json(instance, schema_obj)
        reports.append({"name": name, "ok": not errors, "errors": errors})
    failed = [item for item in reports if not item["ok"]]
    return _json(
        {"ok": not failed, "checked": len(reports), "skipped": skipped, "results": reports},
        error=bool(failed),
    )


def os_id() -> str:
    import time

    return str(int(time.time() * 1000))


def _now() -> str:
    from datetime import datetime, timezone

    return datetime.now(timezone.utc).isoformat()


def tool_workspace_list(_arguments: dict) -> dict:
    root = workspace_root()
    if root is None:
        return _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    try:
        return _json(list_workspace_requests(root))
    except Exception as error:
        return _text(str(error), error=True)


def tool_workspace_read(arguments: dict) -> dict:
    root = workspace_root()
    if root is None:
        return _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    item = read_workspace_request(root, str(arguments.get("id") or ""))
    if item is None:
        return _text("Request not found", error=True)
    return _json(item)


def tool_workspace_write(arguments: dict) -> dict:
    root = workspace_root()
    if root is None:
        return _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    saved = arguments.get("saved")
    if isinstance(saved, str):
        saved = json.loads(saved)
    if not isinstance(saved, dict):
        return _text("saved must be a request object", error=True)
    try:
        path = write_workspace_request(root, saved, str(arguments.get("groupName") or "collection"))
    except Exception as error:
        return _text(str(error), error=True)
    return _text(_mcp_path(path))


def tool_workspace_send(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    ident = str(arguments.get("id") or "")
    if not ident:
        return _text("id is required", error=True)
    item = read_workspace_request(root, ident)
    if item is None:
        return _text(f"Request not found: {ident}", error=True)
    method = str(item.get("method") or "GET")
    url = str(item.get("url") or "")
    if is_mutating_method(method) and arguments.get("confirm") is not True:
        write_pending(root, {"id": ident, "method": method, "url": url, "source": "agent"})
        return _text(
            "Mutating method requires confirm=true. Wrote .pulse/pending for desktop approval.",
            error=True,
        )
    extra = arguments.get("env") if isinstance(arguments.get("env"), dict) else {}
    variables = merge_variables(
        root,
        group_name=str(item.get("groupName") or ""),
        env_name=str(arguments.get("envName") or "") or None,
        extra=extra,
    )
    interpolated = interpolate_value(item.get("request") or {}, variables)
    payload = request_to_http_payload(interpolated if isinstance(interpolated, dict) else {})
    raw = _native().send_once_json(json.dumps(payload))
    try:
        response = json.loads(raw)
    except json.JSONDecodeError:
        response = {}
    append_agent_history(
        root,
        {
            "id": f"hist_agent_{os_id()}",
            "sentAt": _now(),
            "source": "agent",
            "request": {"id": ident, "method": payload.get("method"), "url": payload.get("url")},
            "response": {
                "status": response.get("status") if isinstance(response, dict) else None,
                "elapsedMs": response.get("elapsedMs") if isinstance(response, dict) else None,
                "sizeBytes": response.get("sizeBytes") if isinstance(response, dict) else None,
            },
        },
    )
    return _text(raw)


def tool_workspace_envs(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    return _json(list_environments(root))


def tool_workspace_history(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    try:
        limit = int(arguments.get("limit") or 20)
    except (TypeError, ValueError):
        limit = 20
    return _json(read_history(root, limit=limit))


def tool_workspace_pending(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    return _json(list_pending(root))


def tool_workspace_search(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    return _json(search_requests(root, str(arguments.get("query") or "")))


def tool_workspace_delete(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    ident = str(arguments.get("id") or "")
    if not ident:
        return _text("id is required", error=True)
    if arguments.get("confirm") is not True:
        return _text("Deleting a YAML request requires confirm=true", error=True)
    try:
        path = delete_workspace_request(root, ident)
    except FileNotFoundError as error:
        return _text(str(error), error=True)
    return _json({"deleted": path.relative_to(root).as_posix()})


def tool_workspace_status(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    status = workspace_status(root)
    try:
        status["git"] = git_status_root(root)
    except Exception:
        status["git"] = None
    try:
        status["memoryFacts"] = len(memory_list_facts(root))
    except Exception:
        status["memoryFacts"] = 0
    return _json(status)


def tool_git_status(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    try:
        return _json(git_status_root(root))
    except Exception as exc:
        return _text(str(exc), error=True)


def tool_git_add(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    if arguments.get("confirm") is not True:
        return _text("git add requires confirm=true", error=True)
    paths = [str(p) for p in (arguments.get("paths") or []) if p]
    if not paths:
        return _text("paths is required", error=True)
    try:
        git_add_paths(root, paths)
    except Exception as exc:
        return _text(str(exc), error=True)
    return _text("ok")


def tool_git_commit(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    if arguments.get("confirm") is not True:
        return _text("git commit requires confirm=true", error=True)
    message = str(arguments.get("message") or "").strip()
    try:
        out = git_commit_message(root, message)
    except Exception as exc:
        return _text(str(exc), error=True)
    return _text(out or "ok")


def tool_git_diff_stat(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    try:
        return _text(git_diff_stat_root(root))
    except Exception as exc:
        return _text(str(exc), error=True)


def tool_memory_list(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    scope = str(arguments.get("scope") or "").strip() or None
    if scope and scope not in {"workspace", "local"}:
        return _text("scope must be workspace or local", error=True)
    return _json(memory_list_facts(root, scope))


def tool_memory_get(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    key = str(arguments.get("key") or "")
    if not key:
        return _text("key is required", error=True)
    scope = str(arguments.get("scope") or "").strip() or None
    fact = memory_get_fact(root, key, scope)
    if fact is None:
        return _text("Fact not found", error=True)
    return _json(fact)


def tool_memory_search(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    query = str(arguments.get("query") or "")
    if not query:
        return _text("query is required", error=True)
    return _json(memory_search_facts(root, query))


def tool_memory_upsert(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    if arguments.get("confirm") is not True:
        return _text("memory upsert requires confirm=true", error=True)
    key = str(arguments.get("key") or "")
    value = str(arguments.get("value") or "")
    scope = str(arguments.get("scope") or "workspace")
    tags = [str(t) for t in (arguments.get("tags") or []) if t]
    note = arguments.get("note")
    try:
        fact = memory_upsert_fact(
            root,
            key=key,
            value=value,
            scope=scope,
            source="mcp",
            tags=tags,
            note=str(note) if note else None,
        )
    except ValueError as exc:
        return _text(str(exc), error=True)
    return _json(fact)


def tool_memory_delete(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    if arguments.get("confirm") is not True:
        return _text("memory delete requires confirm=true", error=True)
    key = str(arguments.get("key") or "")
    if not key:
        return _text("key is required", error=True)
    scope = str(arguments.get("scope") or "").strip() or None
    if memory_delete_fact(root, key, scope):
        return _text("ok")
    return _text("Fact not found", error=True)


def tool_rag_search(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    query = str(arguments.get("query") or "")
    if not query:
        return _text("query is required", error=True)
    limit = int(arguments.get("limit") or 8)
    hits = search_rag(root, query, limit)
    if arguments.get("markdown") is False:
        return _json(hits)
    return _text(format_rag_hits_markdown(hits, query))


def tool_rag_reindex(_arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    count = rebuild_rag_index(root)
    return _json({"documents": count})


def tool_rag_related(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    seed = str(arguments.get("seed") or "")
    if not seed:
        return _text("seed is required", error=True)
    limit = int(arguments.get("limit") or 6)
    return _json(rag_related_context(root, seed, limit))


def tool_workspace_import_openapi(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    path = Path(arguments.get("path") or "")
    if not path.is_file():
        path = REPO_ROOT / path
    if not path.is_file():
        return _text(f"No such OpenAPI file: {arguments.get('path')}", error=True)
    payload = convert_openapi(load_spec(path))
    result = import_openapi_requests(root, payload, str(arguments.get("collection") or "") or None)
    return _json(result)


def tool_workspace_export_openapi(arguments: dict) -> dict:
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    spec = export_spec(workspace_as_payload(root))
    if arguments.get("inline"):
        return _json(spec)
    written = write_out_json(spec, str(arguments.get("name") or "workspace-openapi"))
    return _json({"path": _mcp_path(written), "paths": len(spec.get("paths") or {})})


def tool_contract(arguments: dict) -> dict:
    if arguments.get("schema") is not None and arguments.get("body") is not None:
        from pulse.contract import compare_to_schema

        body = arguments.get("body")
        schema = arguments.get("schema")
        if isinstance(schema, str):
            schema = json.loads(schema)
        report = compare_to_schema(body if isinstance(body, str) else json.dumps(body), schema)
        return _json(report)
    if arguments.get("previous") is not None and arguments.get("current") is not None:
        from pulse.contract import breaking_diff

        return _json(breaking_diff(arguments["previous"], arguments["current"]))
    root, error = _require_workspace()
    if error or root is None:
        return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
    native = _native_optional()
    if native is not None and hasattr(native, "check_workspace_json"):
        raw = native.check_workspace_json(str(root))
        try:
            return _json(json.loads(raw))
        except json.JSONDecodeError:
            return _text(raw)
    return _json(check_workspace_files(root))


def tool_sse(arguments: dict) -> dict:
    from pulse.sse import collect, parse_text

    if arguments.get("text") is not None:
        return _json(parse_text(str(arguments.get("text") or "")))
    url = str(arguments.get("url") or "").strip()
    if not url:
        return _text("Provide url or text", error=True)
    headers = arguments.get("headers") if isinstance(arguments.get("headers"), dict) else None
    try:
        events = collect(
            url,
            method=str(arguments.get("method") or "GET"),
            headers={str(k): str(v) for k, v in (headers or {}).items()},
            body=str(arguments["body"]) if arguments.get("body") is not None else None,
            max_events=int(arguments.get("maxEvents") or 50),
            timeout_s=float(arguments.get("timeoutMs") or 30000) / 1000.0,
            last_event_id=str(arguments["lastEventId"]) if arguments.get("lastEventId") else None,
            event=str(arguments["event"]) if arguments.get("event") else None,
        )
    except Exception as error:  # noqa: BLE001
        return _text(str(error), error=True)
    return _json(events)


def tool_graphql_ws(arguments: dict) -> dict:
    from pulse import graphql_ws as gws

    kind = str(arguments.get("kind") or arguments.get("action") or "").strip()
    if kind == "protocols":
        return _text(gws.protocols())
    if kind == "connection_init" or kind == "init":
        payload = arguments.get("payload")
        auth = arguments.get("auth")
        return _text(
            gws.connection_init(
                payload=payload if isinstance(payload, dict) else None,
                auth=auth if isinstance(auth, dict) else None,
            )
        )
    if kind in {"subscribe", "start"}:
        query = str(arguments.get("query") or "").strip()
        if not query:
            return _text("subscribe requires query", error=True)
        builder = gws.start if kind == "start" else gws.subscribe
        return _text(
            builder(
                str(arguments.get("id") or "1"),
                query,
                variables=arguments.get("variables"),
                operation_name=str(arguments["operationName"]) if arguments.get("operationName") else None,
            )
        )
    if kind == "complete":
        return _text(gws.complete(str(arguments.get("id") or "1")))
    if kind == "stop":
        return _text(gws.stop(str(arguments.get("id") or "1")))
    if kind == "ping":
        return _text(gws.ping(arguments.get("payload")))
    if kind == "pong":
        return _text(gws.pong(arguments.get("payload")))
    if kind == "parse":
        return _json(gws.parse_frame(str(arguments.get("text") or "")))
    return _text(
        "kind must be protocols|connection_init|subscribe|start|complete|stop|ping|pong|parse",
        error=True,
    )


def tool_workspace_init(arguments: dict) -> dict:
    from pulse.workspace import init_workspace

    root, error = _require_workspace()
    if error or root is None:
        # Allow creating a new path when workspace is passed explicitly.
        raw = str(arguments.get("workspace") or os.environ.get("PULSE_WORKSPACE") or "").strip()
        if not raw:
            return error or _text("PULSE_WORKSPACE is not set or is not a directory", error=True)
        root = Path(raw).expanduser().resolve()
    name = str(arguments.get("name") or root.name or "Pulse")
    path = init_workspace(root, name)
    return _json({"path": _mcp_path(path)})


def tool_junit(arguments: dict) -> dict:
    result = arguments.get("result")
    if isinstance(result, str):
        result = json.loads(result)
    if not isinstance(result, dict):
        result = load_last_run()
    if not isinstance(result, dict):
        return _text("No last run and no result provided", error=True)
    xml = to_junit(result, str(arguments.get("suiteName") or "") or None)
    if arguments.get("inline"):
        return _text(xml)
    written = write_out_text(xml, str(arguments.get("name") or "junit"), ".xml")
    failures = xml.count("<failure")
    return _json({"path": _mcp_path(written), "failures": failures})


def tool_history_analytics(arguments: dict) -> dict:
    from pulse.history_analytics import format_markdown, summarize_history

    raw = arguments.get("entries", arguments.get("history"))
    if isinstance(raw, str):
        raw = json.loads(raw)
    if isinstance(raw, dict) and isinstance(raw.get("history"), list):
        entries = raw["history"]
    elif isinstance(raw, list):
        entries = raw
    else:
        return _text("entries must be a history JSON array", error=True)
    top_n = int(arguments.get("topN") or arguments.get("top") or 3)
    if arguments.get("markdown"):
        return _text(format_markdown(entries, top_n))
    return _json(summarize_history(entries, top_n))


def tool_grpc(arguments: dict) -> dict:
    from pulse import grpc_util

    action = str(arguments.get("action") or "describe")
    if action == "describe":
        url = str(arguments.get("url") or "")
        if not url:
            return _text("url is required", error=True)
        return _json(grpc_util.describe(url))
    if action == "status":
        code = int(arguments.get("code") or 0)
        return _json({"code": code, "name": grpc_util.status_name(code), "ok": code == 0})
    if action == "trailers":
        return _json(grpc_util.parse_trailers(str(arguments.get("raw") or "")))
    return _text(f"Unknown grpc action: {action}", error=True)


def tool_logs(arguments: dict) -> dict:
    from pulse import log as pulse_log

    if arguments.get("clear"):
        pulse_log.clear()
        return _text("cleared")
    if level := arguments.get("level"):
        try:
            pulse_log.set_level(str(level))
        except SystemExit as error:
            return _text(str(error), error=True)
    limit = arguments.get("limit")
    return _json(
        {
            "level": pulse_log.current_level(),
            "entries": pulse_log.recent(int(limit) if limit is not None else 100),
        }
    )


def tool_mock_start(arguments: dict) -> dict:
    native = _native()
    if not hasattr(native, "mock_start_json"):
        return _text(
            "pulse_native is outdated (missing mock_start_json). Rebuild with: bun run pulse:cli:install",
            error=True,
        )
    delay_ms = int(arguments.get("delayMs") or 0)
    routes = arguments.get("routes")
    routes_json = json.dumps(routes) if routes is not None else None
    workspace = str(arguments.get("workspace") or os.environ.get("PULSE_WORKSPACE") or "").strip() or None
    try:
        handle = native.mock_start_json(routes_json, delay_ms, workspace)
    except Exception as error:  # noqa: BLE001 — surface engine errors to the agent
        return _text(str(error), error=True)
    return _json(json.loads(handle) if isinstance(handle, str) else handle)


def tool_mock_stop(_arguments: dict) -> dict:
    native = _native()
    if not hasattr(native, "mock_stop"):
        return _text(
            "pulse_native is outdated (missing mock_stop). Rebuild with: bun run pulse:cli:install",
            error=True,
        )
    try:
        native.mock_stop()
    except Exception as error:  # noqa: BLE001
        return _text(str(error), error=True)
    return _text("ok")


def tool_help(_arguments: dict) -> dict:
    return _json(
        {
            "tools": [{"name": item["name"], "description": item["description"]} for item in TOOL_DEFS],
            "prompts": [{"name": item["name"], "description": item["description"]} for item in list_prompts()],
            "resources": [item["uri"] for item in list_resources()],
            "resourceTemplates": [item["uriTemplate"] for item in list_resource_templates()],
        }
    )


TOOLS: dict[str, Callable[[dict], dict]] = {
    "pulse_interpolate": tool_interpolate,
    "pulse_send": tool_send,
    "pulse_run_collection": tool_run_collection,
    "pulse_bench": tool_bench,
    "pulse_run_tests": tool_run_tests,
    "pulse_openapi": tool_openapi,
    "pulse_har": tool_har,
    "pulse_import_collection": tool_import_collection,
    "pulse_export_collection": tool_export_collection,
    "pulse_write_collection": tool_write_collection,
    "pulse_pre_request": tool_pre_request,
    "pulse_schema": tool_schema,
    "pulse_diff": tool_diff,
    "pulse_export_openapi": tool_export_openapi,
    "pulse_openapi_export": tool_export_openapi,
    "pulse_graphql": tool_graphql,
    "pulse_curl": tool_curl,
    "pulse_format_curl": tool_format_curl,
    "pulse_snippet": tool_snippet,
    "pulse_last_run": tool_last_run,
    "pulse_validate_run": tool_validate_run,
    "pulse_workspace_list": tool_workspace_list,
    "pulse_workspace_read": tool_workspace_read,
    "pulse_workspace_write": tool_workspace_write,
    "pulse_workspace_send": tool_workspace_send,
    "pulse_workspace_envs": tool_workspace_envs,
    "pulse_workspace_history": tool_workspace_history,
    "pulse_workspace_pending": tool_workspace_pending,
    "pulse_workspace_search": tool_workspace_search,
    "pulse_workspace_delete": tool_workspace_delete,
    "pulse_workspace_status": tool_workspace_status,
    "pulse_workspace_import_openapi": tool_workspace_import_openapi,
    "pulse_workspace_export_openapi": tool_workspace_export_openapi,
    "pulse_contract": tool_contract,
    "pulse_sse": tool_sse,
    "pulse_graphql_ws": tool_graphql_ws,
    "pulse_workspace_init": tool_workspace_init,
    "pulse_junit": tool_junit,
    "pulse_history_analytics": tool_history_analytics,
    "pulse_grpc": tool_grpc,
    "pulse_logs": tool_logs,
    "pulse_mock_start": tool_mock_start,
    "pulse_mock_stop": tool_mock_stop,
    "pulse_agent": tool_agent,
    "pulse_git_status": tool_git_status,
    "pulse_git_add": tool_git_add,
    "pulse_git_commit": tool_git_commit,
    "pulse_git_diff_stat": tool_git_diff_stat,
    "pulse_memory_list": tool_memory_list,
    "pulse_memory_get": tool_memory_get,
    "pulse_memory_search": tool_memory_search,
    "pulse_memory_upsert": tool_memory_upsert,
    "pulse_memory_delete": tool_memory_delete,
    "pulse_rag_search": tool_rag_search,
    "pulse_rag_reindex": tool_rag_reindex,
    "pulse_rag_related": tool_rag_related,
    "pulse_rag_prune": tool_rag_prune,
    "pulse_path_params": tool_path_params,
    "pulse_prepare": tool_prepare,
    "pulse_json_path": tool_json_path,
    "pulse_pretty": tool_pretty,
    "pulse_unified_lines": tool_unified_lines,
    "pulse_validate_schema": tool_validate_schema,
    "pulse_sse_summarize": tool_sse_summarize,
    "pulse_graphql_examples": tool_graphql_examples,
    "pulse_help": tool_help,
}

TOOL_DEFS = [
    {
        "name": "pulse_interpolate",
        "description": "Expand Pulse {{variables}} using the Rust interpolator.",
        "inputSchema": {
            "type": "object",
            "required": ["template"],
            "properties": {
                "template": {"type": "string"},
                "env": {"type": "object", "additionalProperties": {"type": "string"}},
            },
        },
    },
    {
        "name": "pulse_send",
        "description": "Send one HTTP request through the Pulse Rust engine (not the browser).",
        "inputSchema": {
            "type": "object",
            "required": ["url"],
            "properties": {
                "method": {"type": "string", "default": "GET"},
                "url": {"type": "string"},
                "headers": {"type": "object", "additionalProperties": {"type": "string"}},
                "query": {"type": "object", "additionalProperties": {"type": "string"}},
                "body": {"type": "string"},
                "bodyKind": {"type": "string", "enum": ["none", "json", "raw", "form", "graphql"]},
                "bearerToken": {"type": "string"},
                "basicUsername": {"type": "string"},
                "basicPassword": {"type": "string"},
                "graphqlQuery": {"type": "string"},
                "graphqlVariables": {"description": "JSON object or string"},
                "graphqlOperationName": {"type": "string"},
                "confirm": {
                    "type": "boolean",
                    "description": "Required true for POST/PUT/PATCH/DELETE",
                },
            },
        },
    },
    {
        "name": "pulse_run_collection",
        "description": "Run a Pulse collection export or CollectionRunInput JSON file.",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string", "description": "Path to collection JSON, relative to the repo root"},
                "env": {"type": "object", "additionalProperties": {"type": "string"}},
                "dataPath": {"type": "string", "description": "Optional CSV/JSON iteration file"},
                "collectionId": {"type": "string"},
                "summary": {"type": "boolean", "default": True},
                "confirm": {
                    "type": "boolean",
                    "description": "Required true when the collection includes POST/PUT/PATCH/DELETE",
                },
            },
        },
    },
    {
        "name": "pulse_bench",
        "description": "Repeat a collection run and check p95 against a budget or baseline (did it get slower?).",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string", "description": "Path to collection JSON, relative to the repo root"},
                "env": {"type": "object", "additionalProperties": {"type": "string"}},
                "dataPath": {"type": "string"},
                "collectionId": {"type": "string"},
                "repeats": {"type": "integer", "default": 5, "minimum": 1},
                "p95Budget": {"type": "number", "description": "Fail if p95 ms exceeds this budget"},
                "baseline": {
                    "description": "Path to a previous bench JSON, or the JSON object itself",
                },
                "factor": {"type": "number", "default": 1.2, "description": "Allowed p95 multiplier vs baseline when p95Budget is omitted"},
            },
        },
    },
    {
        "name": "pulse_run_tests",
        "description": "Run a Pulse/Postman test script against a saved response JSON.",
        "inputSchema": {
            "type": "object",
            "required": ["script", "response"],
            "properties": {
                "script": {"type": "string"},
                "response": {"type": "object"},
            },
        },
    },
    {
        "name": "pulse_openapi",
        "description": "Convert OpenAPI 3 into a Pulse collection file (python/examples/.out/).",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string"},
                "name": {"type": "string", "description": "Output filename stem under python/examples/.out/"},
                "inline": {"type": "boolean", "description": "Return the collection JSON instead of writing a file"},
            },
        },
    },
    {
        "name": "pulse_har",
        "description": "Convert a HAR capture into a Pulse collection file (python/examples/.out/).",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string"},
                "name": {"type": "string"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_import_collection",
        "description": "Import Postman / Bruno / Insomnia collection JSON into a Pulse dump (collectionGroups + collections).",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string"},
                "format": {
                    "type": "string",
                    "enum": ["auto", "postman", "bruno", "insomnia"],
                    "default": "auto",
                },
                "name": {"type": "string"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_export_collection",
        "description": "Export a Pulse dump to Postman / Bruno / Insomnia JSON.",
        "inputSchema": {
            "type": "object",
            "required": ["format"],
            "properties": {
                "format": {"type": "string", "enum": ["postman", "bruno", "insomnia"]},
                "path": {"type": "string", "description": "Pulse dump JSON path"},
                "collection": {"type": "object", "description": "Inline Pulse dump"},
                "name": {"type": "string"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_write_collection",
        "description": "Write a Pulse collection JSON to python/examples/.out/ and return the path.",
        "inputSchema": {
            "type": "object",
            "required": ["collection"],
            "properties": {
                "collection": {"type": "object"},
                "name": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_pre_request",
        "description": "Run a Pulse pre-request script and return environment mutations.",
        "inputSchema": {
            "type": "object",
            "required": ["script"],
            "properties": {
                "script": {"type": "string"},
                "env": {"type": "object", "additionalProperties": {"type": "string"}},
            },
        },
    },
    {
        "name": "pulse_schema",
        "description": "Validate JSON against a subset JSON Schema (type, required, properties, items, enum, const).",
        "inputSchema": {
            "type": "object",
            "required": ["body", "schema"],
            "properties": {
                "body": {"type": "object"},
                "schema": {"type": "object"},
            },
        },
    },
    {
        "name": "pulse_diff",
        "description": "Compare two JSON strings or objects. Returns equal/added/removed and a unified line diff.",
        "inputSchema": {
            "type": "object",
            "required": ["a", "b"],
            "properties": {
                "a": {"description": "Left JSON (string or object)"},
                "b": {"description": "Right JSON (string or object)"},
            },
        },
    },
    {
        "name": "pulse_export_openapi",
        "description": "Export a Pulse collection (workspace or v1 file) to OpenAPI 3.0. Writes python/examples/.out/ unless inline.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Path to a Pulse collection JSON"},
                "collection": {"type": "object", "description": "Inline Pulse collection instead of path"},
                "name": {"type": "string"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_graphql",
        "description": "GraphQL helpers: send/introspect over HTTP, or offline body/summarize/format/operations (Rust engine).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "kind": {
                    "type": "string",
                    "enum": ["send", "body", "summarize", "format", "operations", "introspection_query"],
                },
                "url": {"type": "string"},
                "graphqlQuery": {"type": "string"},
                "query": {"type": "string", "description": "Alias for graphqlQuery"},
                "graphqlVariables": {"description": "JSON object or string"},
                "variables": {"description": "Alias for graphqlVariables"},
                "graphqlOperationName": {"type": "string"},
                "operationName": {"type": "string"},
                "introspect": {"type": "boolean"},
                "headers": {"type": "object", "additionalProperties": {"type": "string"}},
                "bearerToken": {"type": "string"},
                "body": {"description": "Response/introspection JSON for summarize/format"},
                "document": {"type": "string", "description": "GraphQL document for operations"},
            },
        },
    },
    {
        "name": "pulse_curl",
        "description": "Parse a cURL command into a Pulse request. Pass send=true to execute it.",
        "inputSchema": {
            "type": "object",
            "required": ["command"],
            "properties": {
                "command": {"type": "string"},
                "send": {"type": "boolean", "default": False},
            },
        },
    },
    {
        "name": "pulse_format_curl",
        "description": "Format a Pulse HTTP payload as a cURL command (inverse of pulse_curl).",
        "inputSchema": {
            "type": "object",
            "required": ["request"],
            "properties": {
                "request": {
                    "description": "Pulse HTTP payload object or JSON string (method, url, headers, body, …)"
                },
            },
        },
    },
    {
        "name": "pulse_snippet",
        "description": "Generate a curl, fetch, HTTPie, Python requests, or axios snippet from method/url/headers/body (or a Pulse request object).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "format": {
                    "type": "string",
                    "enum": ["curl", "fetch", "httpie", "python", "axios", "all"],
                    "default": "curl",
                },
                "method": {"type": "string"},
                "url": {"type": "string"},
                "headers": {"type": "object", "additionalProperties": {"type": "string"}},
                "body": {"type": "string"},
                "bodyKind": {"type": "string"},
                "bearerToken": {"type": "string"},
                "request": {"type": "object"},
            },
        },
    },
    {
        "name": "pulse_last_run",
        "description": "Return a summary of the most recent collection run (same data as pulse://last-run).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "full": {"type": "boolean", "description": "Return the raw run JSON instead of the summary"},
            },
        },
    },
    {
        "name": "pulse_validate_run",
        "description": "Validate last-run (or given) response bodies against responseSchema on collection requests. Or pass body+schema like pulse_schema.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Collection JSON with responseSchema on requests"},
                "result": {"type": "object", "description": "Run result instead of last-run"},
                "body": {},
                "schema": {"type": "object"},
            },
        },
    },
    {
        "name": "pulse_workspace_list",
        "description": "List YAML requests in PULSE_WORKSPACE (Git folder).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_workspace_read",
        "description": "Read one YAML request from PULSE_WORKSPACE by id or relative path.",
        "inputSchema": {
            "type": "object",
            "required": ["id"],
            "properties": {"id": {"type": "string"}},
        },
    },
    {
        "name": "pulse_workspace_write",
        "description": "Write a saved request as *.pulse.yaml into PULSE_WORKSPACE.",
        "inputSchema": {
            "type": "object",
            "required": ["saved", "groupName"],
            "properties": {
                "saved": {"type": "object"},
                "groupName": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_workspace_send",
        "description": "Send a saved YAML request from PULSE_WORKSPACE by id, name, or filePath. Interpolates collection vars, envName, and {{secret.*}}.",
        "inputSchema": {
            "type": "object",
            "required": ["id"],
            "properties": {
                "id": {"type": "string"},
                "envName": {"type": "string", "description": "Environment YAML name or id"},
                "env": {"type": "object", "additionalProperties": {"type": "string"}},
                "confirm": {
                    "type": "boolean",
                    "description": "Required true for POST/PUT/PATCH/DELETE",
                },
            },
        },
    },
    {
        "name": "pulse_workspace_envs",
        "description": "List environment YAML files in PULSE_WORKSPACE (secret values are not in YAML).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_workspace_history",
        "description": "Read agent history.jsonl from PULSE_WORKSPACE/.pulse/.",
        "inputSchema": {
            "type": "object",
            "properties": {"limit": {"type": "integer", "default": 20, "minimum": 0}},
        },
    },
    {
        "name": "pulse_workspace_pending",
        "description": "List mutating MCP calls waiting in .pulse/pending until confirm=true.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_workspace_search",
        "description": "Search YAML requests in PULSE_WORKSPACE by id, name, method, URL, or path.",
        "inputSchema": {
            "type": "object",
            "properties": {"query": {"type": "string"}},
        },
    },
    {
        "name": "pulse_workspace_delete",
        "description": "Delete a YAML request file from PULSE_WORKSPACE. Requires confirm=true.",
        "inputSchema": {
            "type": "object",
            "required": ["id"],
            "properties": {
                "id": {"type": "string"},
                "confirm": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_workspace_status",
        "description": "Summarize PULSE_WORKSPACE: name, request count, environments, pending, history, secret key names.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_workspace_import_openapi",
        "description": "Convert OpenAPI 3 into *.pulse.yaml files under PULSE_WORKSPACE/collections/.",
        "inputSchema": {
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {"type": "string"},
                "collection": {"type": "string", "description": "Collection folder name (defaults to OpenAPI title)"},
            },
        },
    },
    {
        "name": "pulse_workspace_export_openapi",
        "description": "Export PULSE_WORKSPACE YAML requests as OpenAPI 3.0.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_contract",
        "description": "Check PULSE_WORKSPACE contracts, or pass schema+body / previous+current for schema/breaking diffs.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "schema": {"type": "object"},
                "body": {},
                "previous": {},
                "current": {},
            },
        },
    },
    {
        "name": "pulse_sse",
        "description": "Parse SSE text or collect events from a URL (Accept: text/event-stream).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "url": {"type": "string"},
                "text": {"type": "string", "description": "Offline SSE document to parse"},
                "method": {"type": "string", "default": "GET"},
                "headers": {"type": "object", "additionalProperties": {"type": "string"}},
                "body": {"type": "string"},
                "maxEvents": {"type": "integer", "default": 50},
                "timeoutMs": {"type": "integer", "default": 30000},
                "lastEventId": {"type": "string"},
                "event": {"type": "string", "description": "Only keep events with this event: name"},
            },
        },
    },
    {
        "name": "pulse_graphql_ws",
        "description": "Build or parse graphql-ws / graphql-transport-ws frames (connection_init, subscribe/start, complete/stop, ping/pong).",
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
                        "parse",
                    ],
                },
                "id": {"type": "string"},
                "query": {"type": "string"},
                "variables": {},
                "operationName": {"type": "string"},
                "payload": {"type": "object"},
                "auth": {"type": "object"},
                "text": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_workspace_init",
        "description": "Create pulse.yaml + collections/ + environments/ under PULSE_WORKSPACE (or workspace path).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "workspace": {"type": "string"},
                "name": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_junit",
        "description": "Turn the last collection run (or a given result) into JUnit XML under python/examples/.out/.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "result": {"type": "object"},
                "suiteName": {"type": "string"},
                "name": {"type": "string", "description": "Output filename stem"},
                "inline": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_history_analytics",
        "description": "Latency / fail-rate summary over a history entry array (Overview parity).",
        "inputSchema": {
            "type": "object",
            "required": ["entries"],
            "properties": {
                "entries": {
                    "description": "History array, JSON string, or { history: [...] }",
                },
                "history": {"type": "array"},
                "topN": {"type": "integer"},
                "markdown": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_grpc",
        "description": "Experimental gRPC helpers: describe URL, status name, or parse trailers.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "description": "describe | status | trailers",
                },
                "url": {"type": "string"},
                "code": {"type": "integer"},
                "raw": {"type": "string", "description": "Trailer text for action=trailers"},
            },
        },
    },
    {
        "name": "pulse_logs",
        "description": "Read or clear the pulse-log ring buffer; optionally set level.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "limit": {"type": "integer"},
                "level": {"type": "string"},
                "clear": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_mock_start",
        "description": "Start the local mock on 127.0.0.1:4010 from PULSE_WORKSPACE examples or explicit routes. Routes may include matchQuery, matchHeaders, matchBodyIncludes.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "delayMs": {"type": "integer", "default": 0},
                "routes": {
                    "type": "array",
                    "description": "Optional MockRoute[] with optional matchQuery/matchHeaders/matchBodyIncludes",
                },
                "workspace": {"type": "string", "description": "Override PULSE_WORKSPACE"},
            },
        },
    },
    {
        "name": "pulse_mock_stop",
        "description": "Stop the local mock server started by pulse_mock_start.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_agent",
        "description": "Local intent router (no LLM). Offline-safe: help, curl/sse, workspace status/history, memory, RAG, GraphQL summarize, OpenAPI import/list, show env, export curl, check contract, response diff, start mock (phrases match desktop Agent).",
        "inputSchema": {
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": {
                    "type": "string",
                    "description": "Natural utterance, pasted curl/SSE, memory command, or RAG (search history <q>, reindex rag)",
                },
                "body": {"type": "string", "description": "GraphQL introspection/response JSON for summarize"},
                "document": {"type": "string", "description": "OpenAPI JSON for import/list intents"},
                "diffLeft": {"type": "string", "description": "Left body for response_diff"},
                "diffRight": {"type": "string", "description": "Right body for response_diff"},
                "payload": {"description": "HttpRequestPayload object or JSON string for export curl"},
                "workspace": {"type": "string", "description": "Override PULSE_WORKSPACE"},
                "historyLimit": {"type": "integer", "default": 15},
            },
        },
    },
    {
        "name": "pulse_path_params",
        "description": "Apply :id / {id} path params to a URL (pulse-core apply_path_params).",
        "inputSchema": {
            "type": "object",
            "required": ["url"],
            "properties": {
                "url": {"type": "string"},
                "params": {"type": "array", "items": {"type": "object"}},
            },
        },
    },
    {
        "name": "pulse_prepare",
        "description": "Interpolate ApiRequest with env vars → prepared request + HttpRequestPayload.",
        "inputSchema": {
            "type": "object",
            "required": ["request"],
            "properties": {
                "request": {"description": "ApiRequestDto JSON object"},
                "env": {"type": "array", "items": {"type": "object"}},
            },
        },
    },
    {
        "name": "pulse_json_path",
        "description": "Read a dotted/bracket JSON path from a value (pulse-core).",
        "inputSchema": {
            "type": "object",
            "required": ["value", "path"],
            "properties": {
                "value": {},
                "path": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_pretty",
        "description": "Pretty-print JSON when possible (pretty_any).",
        "inputSchema": {
            "type": "object",
            "required": ["raw"],
            "properties": {"raw": {"type": "string"}},
        },
    },
    {
        "name": "pulse_unified_lines",
        "description": "Unified line diff rows for two text bodies.",
        "inputSchema": {
            "type": "object",
            "required": ["left", "right"],
            "properties": {
                "left": {"type": "string"},
                "right": {"type": "string"},
            },
        },
    },
    {
        "name": "pulse_rag_prune",
        "description": "Prune old 4xx docs from the workspace RAG index.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "olderThanDays": {"type": "integer", "default": 30},
                "maxDocs": {"type": "integer", "default": 5000},
            },
        },
    },
    {
        "name": "pulse_git_status",
        "description": "Git porcelain status for PULSE_WORKSPACE (branch, dirty, ahead/behind, files).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_git_add",
        "description": "Stage paths under PULSE_WORKSPACE (git add). Requires confirm=true.",
        "inputSchema": {
            "type": "object",
            "required": ["paths"],
            "properties": {
                "paths": {"type": "array", "items": {"type": "string"}},
                "confirm": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_git_commit",
        "description": "Commit staged changes in PULSE_WORKSPACE. Requires confirm=true.",
        "inputSchema": {
            "type": "object",
            "required": ["message"],
            "properties": {
                "message": {"type": "string"},
                "confirm": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_git_diff_stat",
        "description": "git diff --stat HEAD for PULSE_WORKSPACE (falls back to status --short).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_memory_list",
        "description": "List agent memory facts (workspace and/or local scope).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "scope": {"type": "string", "enum": ["workspace", "local"]},
            },
        },
    },
    {
        "name": "pulse_memory_get",
        "description": "Get one memory fact by key.",
        "inputSchema": {
            "type": "object",
            "required": ["key"],
            "properties": {
                "key": {"type": "string"},
                "scope": {"type": "string", "enum": ["workspace", "local"]},
            },
        },
    },
    {
        "name": "pulse_memory_search",
        "description": "Search memory facts by substring across key/value/tags.",
        "inputSchema": {
            "type": "object",
            "required": ["query"],
            "properties": {"query": {"type": "string"}},
        },
    },
    {
        "name": "pulse_memory_upsert",
        "description": "Create or update a memory fact. Requires confirm=true.",
        "inputSchema": {
            "type": "object",
            "required": ["key", "value"],
            "properties": {
                "key": {"type": "string"},
                "value": {"type": "string"},
                "scope": {"type": "string", "enum": ["workspace", "local"], "default": "workspace"},
                "tags": {"type": "array", "items": {"type": "string"}},
                "note": {"type": "string"},
                "confirm": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_memory_delete",
        "description": "Delete a memory fact by key. Requires confirm=true.",
        "inputSchema": {
            "type": "object",
            "required": ["key"],
            "properties": {
                "key": {"type": "string"},
                "scope": {"type": "string", "enum": ["workspace", "local"]},
                "confirm": {"type": "boolean"},
            },
        },
    },
    {
        "name": "pulse_rag_search",
        "description": "Hybrid search over the workspace RAG index (history, memory, requests).",
        "inputSchema": {
            "type": "object",
            "required": ["query"],
            "properties": {
                "query": {"type": "string"},
                "limit": {"type": "integer", "default": 8},
                "markdown": {"type": "boolean", "default": True},
            },
        },
    },
    {
        "name": "pulse_rag_reindex",
        "description": "Rebuild the RAG index from history + memory.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "pulse_rag_related",
        "description": "Find RAG docs related to a seed string (method URL, name, etc.).",
        "inputSchema": {
            "type": "object",
            "required": ["seed"],
            "properties": {
                "seed": {"type": "string"},
                "limit": {"type": "integer", "default": 6},
            },
        },
    },
    {
        "name": "pulse_validate_schema",
        "description": "Validate a JSON instance against a JSON Schema (pulse_native).",
        "inputSchema": {
            "type": "object",
            "required": ["schema"],
            "properties": {"body": {}, "instance": {}, "schema": {}},
        },
    },
    {
        "name": "pulse_sse_summarize",
        "description": "Summarize a pasted SSE document (event counts, latest id/retry).",
        "inputSchema": {
            "type": "object",
            "required": ["text"],
            "properties": {"text": {"type": "string"}},
        },
    },
    {
        "name": "pulse_graphql_examples",
        "description": "Build example GraphQL operations from an introspection body.",
        "inputSchema": {
            "type": "object",
            "required": ["body"],
            "properties": {
                "body": {"type": "string"},
                "limit": {"type": "integer", "default": 8},
            },
        },
    },
    {
        "name": "pulse_help",
        "description": "List Pulse MCP tools, prompts, and resources so the agent does not have to guess names.",
        "inputSchema": {"type": "object", "properties": {}},
    },
]


def handle_message(message: dict, notify: Notify | None = None) -> dict | None:
    method = message.get("method")
    msg_id = message.get("id")
    params = message.get("params") or {}
    meta = params.get("_meta") if isinstance(params, dict) else None
    if not isinstance(meta, dict):
        top = message.get("_meta")
        meta = top if isinstance(top, dict) else None
    token = meta.get("progressToken") if isinstance(meta, dict) else None
    notify_token = _notify.set(notify)
    progress_reset = _progress_token.set(token)
    try:
        return _dispatch(method, msg_id, params)
    finally:
        _notify.reset(notify_token)
        _progress_token.reset(progress_reset)


def _dispatch(method: object, msg_id: object, params: dict) -> dict | None:
    if method == "initialize":
        version = params.get("protocolVersion") or PROTOCOL_VERSION
        return {
            "jsonrpc": "2.0",
            "id": msg_id,
            "result": {
                "protocolVersion": version,
                "capabilities": {
                    "tools": {"listChanged": False},
                    "resources": {"subscribe": False, "listChanged": False},
                    "prompts": {"listChanged": False},
                },
                "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
            },
        }

    if method == "notifications/initialized" or method == "notifications/cancelled":
        return None

    if method == "ping":
        return {"jsonrpc": "2.0", "id": msg_id, "result": {}}

    if method == "tools/list":
        return {"jsonrpc": "2.0", "id": msg_id, "result": {"tools": TOOL_DEFS}}

    if method == "prompts/list":
        return {"jsonrpc": "2.0", "id": msg_id, "result": {"prompts": list_prompts()}}

    if method == "prompts/get":
        name = params.get("name") or ""
        prompt = get_prompt(str(name), params.get("arguments") or {})
        if prompt is None:
            return {
                "jsonrpc": "2.0",
                "id": msg_id,
                "error": {"code": -32602, "message": f"Unknown prompt: {name}"},
            }
        return {"jsonrpc": "2.0", "id": msg_id, "result": prompt}

    if method == "resources/list":
        return {"jsonrpc": "2.0", "id": msg_id, "result": {"resources": list_resources()}}

    if method == "resources/templates/list":
        return {"jsonrpc": "2.0", "id": msg_id, "result": {"resourceTemplates": list_resource_templates()}}

    if method == "resources/read":
        uri = params.get("uri") or ""
        contents = read_resource(uri)
        if contents is None:
            return {
                "jsonrpc": "2.0",
                "id": msg_id,
                "error": {"code": -32002, "message": f"Resource not found: {uri}"},
            }
        return {"jsonrpc": "2.0", "id": msg_id, "result": contents}

    if method == "tools/call":
        name = params.get("name")
        arguments = params.get("arguments") or {}
        handler = TOOLS.get(name)
        if not handler:
            return {
                "jsonrpc": "2.0",
                "id": msg_id,
                "error": {"code": -32601, "message": f"Unknown tool: {name}"},
            }
        try:
            result = handler(arguments)
        except SystemExit as error:
            result = _text(str(error), error=True)
        except Exception as error:
            result = _text(f"{type(error).__name__}: {error}", error=True)
        return {"jsonrpc": "2.0", "id": msg_id, "result": result}

    if msg_id is None:
        return None
    return {
        "jsonrpc": "2.0",
        "id": msg_id,
        "error": {"code": -32601, "message": f"Unknown method: {method}"},
    }

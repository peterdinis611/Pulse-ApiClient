from __future__ import annotations

import json
from typing import Any


def _native():
    try:
        import pulse_native

        if hasattr(pulse_native, "status_bucket_json"):
            return pulse_native
    except ImportError:
        return None
    return None


def status_bucket(status: int) -> str:
    native = _native()
    if native is not None:
        return native.status_bucket_json(int(status))
    if status == 0 or status < 100:
        return "err"
    if status < 300:
        return "2xx"
    if status < 400:
        return "3xx"
    if status < 500:
        return "4xx"
    if status < 600:
        return "5xx"
    return "err"


def is_failed_status(status: int) -> bool:
    native = _native()
    if native is not None:
        return bool(native.is_failed_status_json(int(status)))
    return status == 0 or status >= 400


def content_type_mime(raw: str) -> str:
    native = _native()
    if native is not None:
        return native.content_type_mime_json(raw)
    return (raw or "").split(";", 1)[0].strip()


def is_json_content_type(raw: str) -> bool:
    native = _native()
    if native is not None:
        return bool(native.is_json_content_type_json(raw))
    mime = content_type_mime(raw).lower()
    return mime == "application/json" or mime.endswith("+json") or mime == "text/json"


def parse_retry_after(raw: str) -> dict[str, Any] | None:
    native = _native()
    if native is not None:
        value = json.loads(native.parse_retry_after_json(raw))
        return None if value is None else value
    trimmed = (raw or "").strip()
    if trimmed.isdigit():
        return {"kind": "delay", "secs": int(trimmed)}
    return None


def parse_rate_limit_headers(headers: list[tuple[str, str]] | dict[str, str]) -> dict[str, Any]:
    if isinstance(headers, dict):
        pairs = list(headers.items())
    else:
        pairs = list(headers)
    native = _native()
    if native is not None:
        return json.loads(native.parse_rate_limit_headers_json(json.dumps(pairs)))
    info: dict[str, Any] = {
        "limit": None,
        "remaining": None,
        "resetUnix": None,
        "retryAfterSecs": None,
    }
    for key, value in pairs:
        lower = key.lower()
        if lower == "retry-after" and str(value).strip().isdigit():
            info["retryAfterSecs"] = int(str(value).strip())
        elif lower in {"x-ratelimit-limit", "ratelimit-limit"}:
            info["limit"] = int(str(value).split()[0])
        elif lower in {"x-ratelimit-remaining", "ratelimit-remaining"}:
            info["remaining"] = int(str(value).split()[0])
        elif lower in {"x-ratelimit-reset", "ratelimit-reset"}:
            info["resetUnix"] = int(str(value).strip())
    return info


def is_safe_method(method: str) -> bool:
    native = _native()
    if native is not None:
        return bool(native.is_safe_method_json(method))
    return method.strip().upper() in {"GET", "HEAD", "OPTIONS", "TRACE"}

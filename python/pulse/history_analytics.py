from __future__ import annotations

import json
import math
from typing import Any
from urllib.parse import urlparse


def _native():
    try:
        import pulse_native

        if hasattr(pulse_native, "summarize_history_json"):
            return pulse_native
    except ImportError:
        return None
    return None


def _endpoint_key(method: str, url: str) -> tuple[str, str]:
    bare = (url or "").strip().split("?", 1)[0].split("#", 1)[0]
    try:
        parsed = urlparse(bare)
        if parsed.scheme and parsed.netloc:
            path = parsed.netloc if parsed.path in ("", "/") else f"{parsed.netloc}{parsed.path}"
        else:
            path = bare.replace("https://", "").replace("http://", "")
    except Exception:
        path = bare.replace("https://", "").replace("http://", "")
    upper = (method or "GET").upper()
    return f"{upper} {path}", path


def _percentile(sorted_values: list[float], pct: float) -> float:
    if not sorted_values:
        return 0.0
    rank = int(math.ceil((pct / 100) * len(sorted_values))) - 1
    return sorted_values[max(0, min(len(sorted_values) - 1, rank))]


def _average(values: list[float]) -> float:
    return sum(values) / len(values) if values else 0.0


def _failed(status: int) -> bool:
    return status == 0 or status >= 400


def _bucket(status: int) -> str:
    if status == 0 or status < 100:
        return "err"
    if status < 300:
        return "2xx"
    if status < 400:
        return "3xx"
    if status < 500:
        return "4xx"
    return "5xx"


def summarize_history(entries: list[dict[str, Any]], top_n: int = 3) -> dict[str, Any]:
    """Latency / fail-rate summary. Prefers pulse_native when installed."""
    native = _native()
    if native is not None:
        return json.loads(native.summarize_history_json(json.dumps(entries), top_n))

    timed = [item for item in entries if isinstance(item.get("response"), dict)]
    latencies = sorted(float(item["response"].get("elapsedMs") or 0) for item in timed)
    failures = sum(1 for item in timed if _failed(int(item["response"].get("status") or 0)))
    status_counts = {"2xx": 0, "3xx": 0, "4xx": 0, "5xx": 0, "err": 0}
    groups: dict[str, dict[str, Any]] = {}
    for item in timed:
        response = item["response"]
        status = int(response.get("status") or 0)
        status_counts[_bucket(status)] += 1
        method = str((item.get("request") or {}).get("method") or "GET")
        url = str((item.get("request") or {}).get("url") or "")
        key, path = _endpoint_key(method, url)
        group = groups.get(key) or {
            "method": method.upper(),
            "path": path,
            "ms": [],
            "failures": 0,
            "latestId": item.get("id") or "",
        }
        if not group["ms"]:
            group["latestId"] = item.get("id") or ""
        group["ms"].append(float(response.get("elapsedMs") or 0))
        if _failed(status):
            group["failures"] += 1
        groups[key] = group

    stats = []
    for key, group in groups.items():
        ordered = sorted(group["ms"])
        stats.append(
            {
                "key": key,
                "method": group["method"],
                "path": group["path"],
                "count": len(group["ms"]),
                "failures": group["failures"],
                "avgMs": _average(group["ms"]),
                "p95Ms": _percentile(ordered, 95),
                "maxMs": ordered[-1] if ordered else 0.0,
                "latestId": group["latestId"],
            }
        )

    slowest = sorted(
        stats,
        key=lambda item: (item["p95Ms"], item["maxMs"], item["count"]),
        reverse=True,
    )[:top_n]
    most_failing = sorted(
        [item for item in stats if item["failures"] > 0],
        key=lambda item: (item["failures"] / item["count"], item["failures"]),
        reverse=True,
    )[:top_n]
    series = []
    for item in reversed(timed):
        response = item["response"]
        method = str((item.get("request") or {}).get("method") or "GET")
        url = str((item.get("request") or {}).get("url") or "")
        _, path = _endpoint_key(method, url)
        status = int(response.get("status") or 0)
        series.append(
            {
                "id": item.get("id") or "",
                "elapsedMs": float(response.get("elapsedMs") or 0),
                "failed": _failed(status),
                "status": status,
                "method": method.upper(),
                "path": path,
            }
        )
    return {
        "timed": len(timed),
        "failures": failures,
        "failRate": (failures / len(timed)) if timed else 0.0,
        "avgMs": _average(latencies),
        "p50Ms": _percentile(latencies, 50),
        "p95Ms": _percentile(latencies, 95),
        "maxMs": latencies[-1] if latencies else 0.0,
        "statusCounts": status_counts,
        "series": series,
        "slowest": slowest,
        "mostFailing": most_failing,
    }


def format_markdown(entries: list[dict[str, Any]], top_n: int = 3) -> str:
    native = _native()
    if native is not None and hasattr(native, "summarize_history_markdown"):
        return native.summarize_history_markdown(json.dumps(entries), top_n)
    summary = summarize_history(entries, top_n)
    if not summary["timed"]:
        return "No timed history yet."
    lines = [
        (
            f"**History** — last {summary['timed']} · fail {summary['failRate'] * 100:.0f}% · "
            f"p50 {summary['p50Ms']:.0f} ms · p95 {summary['p95Ms']:.0f} ms"
        ),
        "",
    ]
    if summary["slowest"]:
        lines.append("**Slowest (p95)**")
        for item in summary["slowest"]:
            lines.append(
                f"- `{item['method']} {item['path']}` — {item['p95Ms']:.0f} ms "
                f"({item['count']} calls)"
            )
        lines.append("")
    if summary["mostFailing"]:
        lines.append("**Most failing**")
        for item in summary["mostFailing"]:
            lines.append(
                f"- `{item['method']} {item['path']}` — {item['failures']}/{item['count']}"
            )
    return "\n".join(lines).rstrip()

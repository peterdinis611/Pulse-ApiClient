from __future__ import annotations

import json
from typing import Any


def _native():
    try:
        import pulse_native

        if hasattr(pulse_native, "log_recent_json"):
            return pulse_native
    except ImportError:
        return None
    return None


def init(level: str | None = None) -> None:
    native = _native()
    if native is None:
        return
    native.log_init_json(level)


def set_level(level: str) -> None:
    native = _native()
    if native is None:
        raise SystemExit("pulse_native missing log_set_level_json — rebuild with bun run pulse:cli:install")
    native.log_set_level_json(level)


def current_level() -> str:
    native = _native()
    if native is None:
        return "off"
    return native.log_current_level_json()


def write(level: str, target: str, message: str, fields: dict[str, Any] | None = None) -> None:
    native = _native()
    if native is None:
        return
    native.log_write_json(
        level,
        target,
        message,
        json.dumps(fields) if fields is not None else None,
    )


def recent(limit: int | None = 100) -> list[dict[str, Any]]:
    native = _native()
    if native is None:
        return []
    return json.loads(native.log_recent_json(limit))


def clear() -> None:
    native = _native()
    if native is not None:
        native.log_clear_json()

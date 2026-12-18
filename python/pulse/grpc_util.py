from __future__ import annotations

import base64
import json
from typing import Any


def _native():
    try:
        import pulse_native

        if hasattr(pulse_native, "describe_grpc_json"):
            return pulse_native
    except ImportError:
        return None
    return None


def describe(url: str) -> dict[str, Any]:
    native = _native()
    if native is not None:
        return json.loads(native.describe_grpc_json(url))
    # Minimal fallback
    trimmed = url.strip()
    tls = trimmed.lower().startswith("grpcs://") or trimmed.lower().startswith("https://")
    without = trimmed.split("://", 1)[-1] if "://" in trimmed else trimmed
    without = without.split("?", 1)[0].split("#", 1)[0]
    host, _, path = without.partition("/")
    segments = [part for part in path.split("/") if part]
    service = segments[0] if segments else ""
    method = segments[1] if len(segments) > 1 else ""
    port = 443 if tls else 50051
    host_with_port = host if ":" in host.rstrip("]") else f"{host}:{port}"
    scheme = "grpcs" if tls else "grpc"
    built = f"{scheme}://{host}"
    if service:
        built += f"/{service}"
        if method:
            built += f"/{method}"
    return {
        "url": built,
        "host": host,
        "hostWithPort": host_with_port,
        "service": service,
        "method": method,
        "tls": tls,
        "contentType": "application/grpc",
        "webContentType": "application/grpc-web+proto",
        "fullMethod": f"/{service}/{method}" if service and method else (f"/{service}" if service else ""),
    }


def parse_trailers(raw: str) -> dict[str, Any]:
    native = _native()
    if native is not None:
        return json.loads(native.parse_grpc_trailers_json(raw))
    status = 0
    message = ""
    headers: dict[str, str] = {}
    for line in raw.splitlines():
        line = line.strip()
        if not line or ":" not in line:
            continue
        key, value = line.split(":", 1)
        key = key.strip().lower()
        value = value.strip()
        if key == "grpc-status":
            try:
                status = int(value)
            except ValueError:
                status = 0
        elif key == "grpc-message":
            message = value
        else:
            headers[key] = value
    return {
        "status": status,
        "statusName": status_name(status),
        "ok": status == 0,
        "message": message,
        "headers": headers,
    }


def status_name(code: int) -> str:
    native = _native()
    if native is not None:
        return native.grpc_status_name_json(code)
    names = {
        0: "OK",
        1: "CANCELLED",
        2: "UNKNOWN",
        3: "INVALID_ARGUMENT",
        4: "DEADLINE_EXCEEDED",
        5: "NOT_FOUND",
        6: "ALREADY_EXISTS",
        7: "PERMISSION_DENIED",
        8: "RESOURCE_EXHAUSTED",
        9: "FAILED_PRECONDITION",
        10: "ABORTED",
        11: "OUT_OF_RANGE",
        12: "UNIMPLEMENTED",
        13: "INTERNAL",
        14: "UNAVAILABLE",
        15: "DATA_LOSS",
        16: "UNAUTHENTICATED",
    }
    return names.get(code, "UNKNOWN")


def encode_frame(message: bytes, compressed: bool = False) -> bytes:
    native = _native()
    if native is not None:
        encoded = native.encode_grpc_frame_b64(base64.b64encode(message).decode("ascii"), compressed)
        return base64.b64decode(encoded)
    flags = 1 if compressed else 0
    return bytes([flags]) + len(message).to_bytes(4, "big") + message


def decode_frames(buffer: bytes) -> list[dict[str, Any]]:
    native = _native()
    if native is not None:
        payload = json.loads(native.decode_grpc_frames_b64(base64.b64encode(buffer).decode("ascii")))
        return [
            {
                "compressed": item["compressed"],
                "message": base64.b64decode(item["messageBase64"]),
                "length": item["length"],
            }
            for item in payload
        ]
    frames = []
    offset = 0
    while offset + 5 <= len(buffer):
        flags = buffer[offset]
        length = int.from_bytes(buffer[offset + 1 : offset + 5], "big")
        offset += 5
        if offset + length > len(buffer):
            raise ValueError(f"incomplete gRPC frame: need {length} bytes")
        message = buffer[offset : offset + length]
        offset += length
        frames.append({"compressed": bool(flags & 1), "message": message, "length": length})
    if offset != len(buffer):
        raise ValueError(f"trailing {len(buffer) - offset} byte(s) after gRPC frames")
    return frames

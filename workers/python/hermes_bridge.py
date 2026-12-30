"""Bounded local Hermes Agent HTTP bridge (M4 / RULE-030, RULE-031, RULE-100).

Implements the /health and /v1/runs* contract expected by aegis-hermes's
HttpHermesAdapter without exposing unrestricted shell execution.
"""

from __future__ import annotations

import json
import os
import platform
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

HOST = os.environ.get("HERMES_BIND_HOST", "127.0.0.1")
PORT = int(os.environ.get("HERMES_PORT", "8090"))
AUTH_TOKEN = os.environ.get("HERMES_AUTH_TOKEN", "")
ALLOWED_CAPS = {"workspace.health", "workspace.list", "tests.run"}
DEFAULT_WORKSPACE = Path(
    os.environ.get(
        "AEGIS_WORKSPACE_ROOT",
        r"C:\Users\gullu\.gemini\antigravity\scratch\aegis-ai",
    )
).resolve()

_RUNS: dict[str, dict[str, Any]] = {}
_LOCK = threading.Lock()


def _execute_bounded(payload: dict[str, Any]) -> dict[str, Any]:
    caps = payload.get("allowed_capabilities") or []
    if not isinstance(caps, list) or not caps:
        raise PermissionError("allowed_capabilities must be a non-empty list")
    for c in caps:
        if c not in ALLOWED_CAPS:
            raise PermissionError(f"capability not permitted in local bridge: {c}")

    run_id = f"hermes_run_{uuid.uuid4().hex[:16]}"
    scope_raw = payload.get("workspace_scope")
    root = DEFAULT_WORKSPACE
    if isinstance(scope_raw, str) and scope_raw.strip():
        candidate = (DEFAULT_WORKSPACE / scope_raw).resolve()
        if DEFAULT_WORKSPACE not in candidate.parents and candidate != DEFAULT_WORKSPACE:
            raise PermissionError("workspace_scope escapes allowed root")
        root = candidate

    evidence: dict[str, Any] = {
        "platform": platform.system().lower(),
        "workspace": str(root),
        "capabilities": caps,
    }
    if "workspace.list" in caps and root.exists() and root.is_dir():
        evidence["entries"] = sorted(p.name for p in root.iterdir())[:50]

    snap = {
        "external_run_id": run_id,
        "status": "COMPLETED",
        "summary": f"Hermes bridge executed bounded capabilities: {', '.join(caps)}",
        "evidence": evidence,
        "error_code": None,
    }
    with _LOCK:
        _RUNS[run_id] = snap
    return snap


class HermesBridgeHandler(BaseHTTPRequestHandler):
    def _send_json(self, code: int, body: dict[str, Any]) -> None:
        raw = json.dumps(body).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def _authorized(self) -> bool:
        if not AUTH_TOKEN:
            return True
        header = self.headers.get("Authorization", "")
        return header == f"Bearer {AUTH_TOKEN}"

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
        return

    def do_GET(self) -> None:  # noqa: N802
        if self.path == "/health":
            self._send_json(200, {"status": "ok", "runtime": "hermes-bridge"})
            return

        if not self._authorized():
            self._send_json(401, {"error": "unauthorized"})
            return

        if self.path.startswith("/v1/runs/"):
            run_id = self.path.removeprefix("/v1/runs/").strip("/")
            with _LOCK:
                snap = _RUNS.get(run_id)
            if not snap:
                self._send_json(404, {"error": "run not found"})
                return
            self._send_json(200, snap)
            return

        self._send_json(404, {"error": "not found"})

    def do_POST(self) -> None:  # noqa: N802
        if not self._authorized():
            self._send_json(401, {"error": "unauthorized"})
            return

        if self.path == "/v1/runs":
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(min(length, 256 * 1024))
            try:
                payload = json.loads(raw.decode("utf-8"))
                snap = _execute_bounded(payload)
                self._send_json(200, snap)
            except PermissionError as exc:
                self._send_json(403, {"error": str(exc)})
            except Exception as exc:  # noqa: BLE001
                self._send_json(400, {"error": f"malformed request: {exc}"})
            return

        if self.path.startswith("/v1/runs/") and self.path.endswith("/cancel"):
            run_id = self.path.removeprefix("/v1/runs/").removesuffix("/cancel").strip("/")
            with _LOCK:
                snap = _RUNS.get(run_id)
                if not snap:
                    self._send_json(404, {"error": "run not found"})
                    return
                snap["status"] = "CANCELLED"
            self._send_json(200, snap)
            return

        self._send_json(404, {"error": "not found"})


if __name__ == "__main__":
    server = ThreadingHTTPServer((HOST, PORT), HermesBridgeHandler)
    print(f"Aegis Hermes bridge listening on http://{HOST}:{PORT}", flush=True)
    server.serve_forever()

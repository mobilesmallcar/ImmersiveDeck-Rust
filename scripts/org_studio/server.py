"""Local HTTP server for Org Studio visual management UI (zero third-party dependencies)."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import urllib.parse
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Optional

_SCRIPTS_ROOT = str(Path(__file__).resolve().parent.parent)
if _SCRIPTS_ROOT not in sys.path:
    sys.path.insert(0, _SCRIPTS_ROOT)

from org_studio.store import OrgStore, build_preset_templates

UI_HTML_PATH = Path(__file__).resolve().parent / "index.html"
CREATE_NO_WINDOW = 0x08000000 if os.name == "nt" else 0


def _find_edge() -> Optional[str]:
    for cand in [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    ]:
        if os.path.isfile(cand):
            return cand
    return shutil.which("msedge") or shutil.which("chrome")


def _pick_port(preferred: int = 18765) -> int:
    for p in range(preferred, preferred + 20):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(("127.0.0.1", p))
                return p
            except OSError:
                continue
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def _creator_projects_dir(store: OrgStore) -> Path:
    base = store.data_dir.parent / "creator_studio" / "projects"
    base.mkdir(parents=True, exist_ok=True)
    return base


def make_handler(store: OrgStore):
    class OrgStudioHandler(BaseHTTPRequestHandler):
        def log_message(self, fmt: str, *args: Any) -> None:
            return  # keep stdout clean

        def _send_json(self, payload: Any, status: int = 200) -> None:
            raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(raw)

        def _send_html(self, html_bytes: bytes) -> None:
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(html_bytes)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(html_bytes)

        def _read_body_json(self) -> Any:
            length = int(self.headers.get("Content-Length") or "0")
            raw = self.rfile.read(length) if length > 0 else b"{}"
            return json.loads(raw.decode("utf-8"))

        def do_GET(self) -> None:
            parsed = urllib.parse.urlparse(self.path)
            path = parsed.path
            qs = urllib.parse.parse_qs(parsed.query)

            if path in ("/", "/index.html"):
                self._send_html(UI_HTML_PATH.read_bytes())
                return

            if path in ("/creator", "/creator/"):
                from creator_studio.dashboard import render_dashboard_html
                html_doc = render_dashboard_html(str(_creator_projects_dir(store)))
                self._send_html(html_doc.encode("utf-8"))
                return

            if path == "/api/health":
                self._send_json({"ok": True, "data_dir": str(store.data_dir)})
                return

            if path == "/api/templates":
                presets = build_preset_templates()
                summary = [
                    {
                        "id": k,
                        "name": v["name"],
                        "icon": v["icon"],
                        "domain": v["domain"],
                        "description": v["description"],
                        "dept_count": len(v["departments"]),
                    }
                    for k, v in presets.items()
                ]
                self._send_json({"templates": summary})
                return

            if path == "/api/creator/projects":
                from creator_studio.dashboard import _collect_projects
                projs = _collect_projects(_creator_projects_dir(store))
                self._send_json({"projects": projs})
                return

            if path == "/api/orgs":
                self._send_json({"orgs": store.list_orgs(), "data_dir": str(store.data_dir)})
                return

            parts = [urllib.parse.unquote(p) for p in path.strip("/").split("/") if p]
            if len(parts) == 3 and parts[0] == "api" and parts[1] == "orgs":
                org = store.get_org(parts[2])
                if not org:
                    self._send_json({"error": "组织不存在"}, status=HTTPStatus.NOT_FOUND)
                    return
                self._send_json({"org": org})
                return

            if len(parts) == 4 and parts[0] == "api" and parts[1] == "orgs" and parts[3] == "export-prompt":
                member_id = (qs.get("member_id") or [None])[0]
                try:
                    prompt = store.export_dispatch_prompt(parts[2], member_id=member_id)
                    self._send_json({"prompt": prompt})
                except FileNotFoundError as exc:
                    self._send_json({"error": str(exc)}, status=HTTPStatus.NOT_FOUND)
                return

            self._send_json({"error": "Not found"}, status=HTTPStatus.NOT_FOUND)

        def do_POST(self) -> None:
            parsed = urllib.parse.urlparse(self.path)
            path = parsed.path
            parts = [urllib.parse.unquote(p) for p in path.strip("/").split("/") if p]

            try:
                body = self._read_body_json()
            except Exception as exc:
                self._send_json({"error": f"JSON 解析失败: {exc}"}, status=HTTPStatus.BAD_REQUEST)
                return

            if path == "/api/creator/projects":
                title = str(body.get("title") or "").strip()
                if not title:
                    self._send_json({"error": "选题标题不能为空"}, status=HTTPStatus.BAD_REQUEST)
                    return
                from creator_studio.pipeline import init_project
                proj = init_project(
                    str(_creator_projects_dir(store)),
                    title=title,
                    platform=str(body.get("platform") or "both"),
                    account_persona=str(body.get("account_persona") or ""),
                )
                self._send_json({"project": proj}, status=HTTPStatus.CREATED)
                return

            if path == "/api/orgs":
                name = str(body.get("name") or "").strip()
                if not name:
                    self._send_json({"error": "组织名称不能为空"}, status=HTTPStatus.BAD_REQUEST)
                    return
                org = store.create_org(
                    name=name,
                    icon=str(body.get("icon") or "🏢"),
                    domain=str(body.get("domain") or ""),
                    description=str(body.get("description") or ""),
                    template_id=body.get("template_id") or None,
                )
                self._send_json({"org": org}, status=HTTPStatus.CREATED)
                return

            if len(parts) == 4 and parts[0] == "api" and parts[1] == "orgs" and parts[3] == "clone":
                try:
                    cloned = store.clone_org(parts[2], str(body.get("name") or ""))
                    self._send_json({"org": cloned}, status=HTTPStatus.CREATED)
                except FileNotFoundError as exc:
                    self._send_json({"error": str(exc)}, status=HTTPStatus.NOT_FOUND)
                return

            if len(parts) == 4 and parts[0] == "api" and parts[1] == "orgs" and parts[3] == "export-sop":
                target = str(body.get("target_dir") or "").strip()
                if not target:
                    self._send_json({"error": "请指定导出目录 target_dir"}, status=HTTPStatus.BAD_REQUEST)
                    return
                try:
                    res = store.export_sop_directory(parts[2], target)
                    self._send_json(res)
                except Exception as exc:
                    self._send_json({"error": str(exc)}, status=HTTPStatus.BAD_REQUEST)
                return

            self._send_json({"error": "Not found"}, status=HTTPStatus.NOT_FOUND)

        def do_PUT(self) -> None:
            parsed = urllib.parse.urlparse(self.path)
            parts = [urllib.parse.unquote(p) for p in parsed.path.strip("/").split("/") if p]
            if len(parts) == 3 and parts[0] == "api" and parts[1] == "orgs":
                try:
                    body = self._read_body_json()
                    org = body.get("org") if isinstance(body.get("org"), dict) else body
                    org["id"] = parts[2]
                    saved = store.save_org(org)
                    self._send_json({"org": saved})
                except Exception as exc:
                    self._send_json({"error": str(exc)}, status=HTTPStatus.BAD_REQUEST)
                return
            self._send_json({"error": "Not found"}, status=HTTPStatus.NOT_FOUND)

        def do_DELETE(self) -> None:
            parsed = urllib.parse.urlparse(self.path)
            parts = [urllib.parse.unquote(p) for p in parsed.path.strip("/").split("/") if p]
            if len(parts) == 3 and parts[0] == "api" and parts[1] == "orgs":
                ok = store.delete_org(parts[2])
                if not ok:
                    self._send_json({"error": "组织不存在"}, status=HTTPStatus.NOT_FOUND)
                    return
                self._send_json({"deleted": True, "id": parts[2]})
                return
            self._send_json({"error": "Not found"}, status=HTTPStatus.NOT_FOUND)

    return OrgStudioHandler


def create_server(port: int = 18765, data_dir: Optional[str] = None) -> tuple[ThreadingHTTPServer, int, OrgStore]:
    store = OrgStore(Path(data_dir) if data_dir else None)
    actual_port = _pick_port(port)
    srv = ThreadingHTTPServer(("127.0.0.1", actual_port), make_handler(store))
    return srv, actual_port, store


def main() -> int:
    parser = argparse.ArgumentParser(description="ImmersiveDeck Org Studio Visual Workbench Server")
    parser.add_argument("--port", type=int, default=18765, help="Preferred localhost port (default 18765)")
    parser.add_argument("--data-dir", default=None, help="Custom JSON storage directory")
    parser.add_argument("--open", action="store_true", help="Open frameless Edge --app window automatically")
    args = parser.parse_args()

    srv, port, store = create_server(port=args.port, data_dir=args.data_dir)
    url = f"http://127.0.0.1:{port}/"
    print(f"ORG_STUDIO_READY {url} DATA={store.data_dir}", flush=True)

    if args.open:
        edge = _find_edge()
        if edge:
            subprocess.Popen([edge, f"--app={url}"], creationflags=CREATE_NO_WINDOW)
        else:
            import webbrowser
            webbrowser.open(url)

    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

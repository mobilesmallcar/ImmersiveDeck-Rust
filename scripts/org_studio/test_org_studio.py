"""End-to-end tests for Org Studio store, HTTP CRUD API, prompt export & SOP export."""

from __future__ import annotations

import json
import sys
import tempfile
import threading
import unittest
import urllib.request
from pathlib import Path

_SCRIPTS_ROOT = str(Path(__file__).resolve().parent.parent)
if _SCRIPTS_ROOT not in sys.path:
    sys.path.insert(0, _SCRIPTS_ROOT)

from org_studio.server import create_server


def _http_json(url: str, method: str = "GET", payload=None):
    data = json.dumps(payload, ensure_ascii=False).encode("utf-8") if payload is not None else None
    req = urllib.request.Request(
        url,
        data=data,
        method=method,
        headers={"Content-Type": "application/json"} if data is not None else {},
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        return resp.status, json.loads(resp.read().decode("utf-8"))


class OrgStudioE2ETest(unittest.TestCase):
    def test_full_org_crud_clone_export_and_html_serving(self) -> None:
        with tempfile.TemporaryDirectory(prefix="org_studio_test_") as tmp:
            srv, port, _ = create_server(port=19810, data_dir=tmp)
            t = threading.Thread(target=srv.serve_forever, daemon=True)
            t.start()
            base = f"http://127.0.0.1:{port}"
            try:
                # 1. HTML SPA loads cleanly
                with urllib.request.urlopen(f"{base}/", timeout=10) as r:
                    html_txt = r.read().decode("utf-8")
                    self.assertEqual(r.status, 200)
                    self.assertIn("Org Studio", html_txt)
                    self.assertIn("dlgNewOrg", html_txt)

                # 2. Seeded 3 preset organizations exist
                st, data = _http_json(f"{base}/api/orgs")
                self.assertEqual(st, 200)
                ids = {o["id"] for o in data["orgs"]}
                self.assertTrue({"media_factory", "indie_dev_studio", "ecommerce_growth"}.issubset(ids))

                # 3. Create a brand new non-media organization from template
                st, created = _http_json(
                    f"{base}/api/orgs",
                    method="POST",
                    payload={
                        "name": "AI投研分析团队",
                        "icon": "📈",
                        "domain": "美股与AI行业研究",
                        "template_id": "indie_dev_studio",
                    },
                )
                self.assertEqual(st, 201)
                new_id = created["org"]["id"]

                # 4. Edit department & add a member with explicit boundaries, then PUT save
                org = created["org"]
                org["departments"][0]["name"] = "财报情报部"
                org["departments"][0]["members"].append(
                    {
                        "id": "mem_risk",
                        "name": "风控官",
                        "title": "回撤与风险审查",
                        "icon": "🛡️",
                        "model_tier": "pro",
                        "responsibilities": ["审查假设漏洞与下行风险"],
                        "in_scope": ["风险提示", "数据复核"],
                        "out_of_scope": ["不直接做买卖下单操作"],
                        "deliverables": ["risk_memo.md"],
                        "system_prompt": "你是风控官，只审查风险不做下单。",
                    }
                )
                st, saved = _http_json(f"{base}/api/orgs/{new_id}", method="PUT", payload={"org": org})
                self.assertEqual(st, 200)
                self.assertEqual(saved["org"]["departments"][0]["name"], "财报情报部")

                # 5. Export full-team dispatch prompt & single-member brief
                st, exp_all = _http_json(f"{base}/api/orgs/{new_id}/export-prompt")
                self.assertEqual(st, 200)
                self.assertIn("财报情报部", exp_all["prompt"])
                self.assertIn("不直接做买卖下单操作", exp_all["prompt"])

                st, exp_one = _http_json(f"{base}/api/orgs/{new_id}/export-prompt?member_id=mem_risk")
                self.assertEqual(st, 200)
                self.assertIn("风控官", exp_one["prompt"])
                self.assertIn("你是风控官", exp_one["prompt"])

                # 6. Export SOP Markdown directory
                sop_dir = Path(tmp) / "exported_sops"
                st, sop_res = _http_json(
                    f"{base}/api/orgs/{new_id}/export-sop",
                    method="POST",
                    payload={"target_dir": str(sop_dir)},
                )
                self.assertEqual(st, 200)
                self.assertTrue((sop_dir / "team_manifest.json").is_file())
                self.assertGreaterEqual(len(sop_res["files"]), 5)

                # 7. Clone & delete
                st, cloned = _http_json(
                    f"{base}/api/orgs/{new_id}/clone",
                    method="POST",
                    payload={"name": "AI投研团队V2"},
                )
                self.assertEqual(st, 201)
                st, deleted = _http_json(f"{base}/api/orgs/{cloned['org']['id']}", method="DELETE")
                self.assertEqual(st, 200)
                self.assertTrue(deleted["deleted"])
            finally:
                srv.shutdown()
                srv.server_close()


if __name__ == "__main__":
    unittest.main(verbosity=2)

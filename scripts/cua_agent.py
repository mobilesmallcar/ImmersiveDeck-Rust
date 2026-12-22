import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

CREATE_NO_WINDOW = 0x08000000

# Mandatory Cua Driver Safety Guardrails — high-risk / irreversible actions require explicit user confirmation.
HIGH_RISK_WORDS = (
    "确认支付", "立即支付", "去支付", "付款", "转账", "提交订单", "立即购买", "下单",
    "发送", "发消息", "发布", "发表", "发帖", "评论", "删除", "彻底删除", "卸载",
    "格式化", "密码", "验证码", "支付密码", "登录密码", "注销",
    "send", "submit payment", "pay now", "purchase", "transfer", "checkout",
    "delete", "uninstall", "password", "passcode", "verification code",
)


def emit(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def find_cua_driver(explicit_bin: str = "") -> str | None:
    if explicit_bin and os.path.isfile(explicit_bin):
        return explicit_bin
    local_app = os.environ.get("LOCALAPPDATA", "")
    if local_app:
        cand = os.path.join(local_app, "Programs", "Cua", "cua-driver", "bin", "cua-driver.exe")
        if os.path.isfile(cand):
            return cand
    for name in ("cua-driver.exe", "cua-driver"):
        found = shutil.which(name)
        if found:
            return found
    return None


class CuaMcpClient:
    """Thin stdio JSON-RPC 2.0 client for `cua-driver.exe mcp` (background delivery mode)."""

    def __init__(self, bin_path: str):
        self._id = 0
        self.proc = subprocess.Popen(
            [bin_path, "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            encoding="utf-8",
            errors="replace",
            creationflags=CREATE_NO_WINDOW if os.name == "nt" else 0,
        )
        self._request(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "ImmersiveDeck", "version": "2.0"},
            },
        )
        self._notify("notifications/initialized", {})

    def _notify(self, method: str, params: dict) -> None:
        if not self.proc.stdin:
            return
        msg = {"jsonrpc": "2.0", "method": method, "params": params}
        self.proc.stdin.write(json.dumps(msg, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()

    def _request(self, method: str, params: dict) -> dict:
        if not self.proc.stdin or not self.proc.stdout:
            raise RuntimeError("cua-driver stdio pipe closed")
        self._id += 1
        req_id = self._id
        msg = {"jsonrpc": "2.0", "id": req_id, "method": method, "params": params}
        self.proc.stdin.write(json.dumps(msg, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()

        for _ in range(80):
            line = self.proc.stdout.readline()
            if not line:
                raise RuntimeError("cua-driver MCP 进程提前退出")
            line = line.strip()
            if not line:
                continue
            try:
                data = json.loads(line)
            except Exception:
                continue
            if data.get("id") == req_id:
                if "error" in data:
                    raise RuntimeError(str(data["error"]))
                return data.get("result", {})
        raise RuntimeError("等待 cua-driver MCP 响应超时")

    def call_tool(self, name: str, arguments: dict) -> tuple[str, int | None]:
        res = self._request("tools/call", {"name": name, "arguments": arguments})
        parts = []
        for item in res.get("content", []) or []:
            if isinstance(item, dict) and item.get("type") == "text" and item.get("text"):
                parts.append(str(item["text"]))
        view_id = None
        meta = res.get("_meta") or {}
        live = meta.get("ai.cua/live") if isinstance(meta, dict) else None
        if isinstance(live, dict) and isinstance(live.get("view"), int):
            view_id = live["view"]
        text = "\n".join(parts).strip()
        if view_id is None:
            m = re.search(r"\bview\s*[:=#]\s*(\d+)", text, re.I)
            if m:
                view_id = int(m.group(1))
        return text, view_id

    def close(self) -> None:
        try:
            self.call_tool("computer", {"stop": True})
        except Exception:
            pass
        try:
            if self.proc.stdin:
                self.proc.stdin.close()
        except Exception:
            pass
        try:
            self.proc.terminate()
            self.proc.wait(timeout=2)
        except Exception:
            try:
                self.proc.kill()
            except Exception:
                pass


def detect_high_risk_action(tool: str, args: dict, last_obs: str) -> str | None:
    """Enforces mandatory Cua Driver Safety Guardrails before any click/type/key action."""
    if tool not in ("computer", "browser"):
        return None
    actions = args.get("actions")
    if not isinstance(actions, list):
        return None
    obs_lines = last_obs.splitlines()
    for act in actions:
        if not isinstance(act, dict):
            continue
        blob_parts = []
        for k, v in act.items():
            if k in ("click", "double_click", "right_click", "set", "type") and isinstance(v, dict):
                if v.get("name"):
                    blob_parts.append(str(v["name"]))
                if v.get("value"):
                    blob_parts.append(str(v["value"]))
                row = v.get("row")
                if isinstance(row, int):
                    pat = re.compile(rf"(?:^|\s)\[?{row}\]?[\s:.)]+(.+)")
                    for ln in obs_lines:
                        m = pat.search(ln)
                        if m:
                            blob_parts.append(m.group(1)[:80])
                            break
            elif k == "insert" and isinstance(v, str):
                blob_parts.append(v)
        joined = " ".join(blob_parts).lower()
        for kw in HIGH_RISK_WORDS:
            if kw in joined:
                return f"涉及高风险操作「{kw}」"
    return None


def ask_cua_planner(
    api_base: str,
    api_key: str,
    model: str,
    goal: str,
    history: list[dict],
) -> dict:
    sys_prompt = """你是嵌入在 ImmersiveDeck 中的 CUA 后台桌面自动化智能体（驱动引擎：cua-driver MCP，默认后台无打扰投递模式，不抢占用户鼠标和前台窗口）。

你可以调用以下 2 个 cua-driver 工具（通过 JSON 规划下一步）：
1. `apps`:
   - 列出当前窗口: `{}`
   - 选中目标进程（后台接管）: `{"select": PID}`
   - 启动并选中软件: `{"launch": "软件名"}`
2. `computer`（选中进程后使用）:
   - 观察当前界面控件树与视图号: `{}` 或 `{"query": "关键词"}`
   - 批量执行动作（必须带上上一步返回的 view 整数！）:
     `{"view": 1, "actions": [ ... ]}`
     可用 action：
     - `{"click": {"row": 编号}}` 或 `{"click": {"name": "精确文本"}}`
     - `{"double_click": {"row": 编号}}`
     - `{"set": {"row": 编号, "value": "文本"}}`（替换输入框或下拉项）
     - `{"type": {"row": 编号, "value": "文本"}}`
     - `{"key": "enter"|"tab"|"escape"|"space"|"up"|"down"|"left"|"right"|"backspace"}`
     - `{"shortcut": "find"|"select_all"|"save"|"undo"}`
     - `{"scroll": {"x": 400, "y": 400, "direction": "down", "amount": 5}}`
     - `{"expect": "期望出现的文字"}`

【强制安全守则】：
- 绝不执行发送聊天消息/邮件/评论/发帖、支付/转账/下单、输入密码/验证码、删除文件/卸载软件/改安全设置等不可逆操作；如果步骤已经定位到这些按钮前，立刻用 `tool: "done"` 告诉用户「已帮你准备好，请亲自确认点击」。
- 每次只输出一个严格合法的 JSON 对象（不要多余说明）：
{
  "tool": "apps" | "computer" | "done",
  "args": {},
  "reason": "一句极简中文说明这一步在做什么（用于赛博状态流播报）",
  "ok": true,
  "summary": "tool为done时，用一句自然口语化的中文向用户汇报最终结果"
}"""

    messages = [{"role": "system", "content": sys_prompt}]
    messages.append({"role": "user", "content": f"用户目标：{goal}"})
    for h in history[-10:]:
        messages.append(h)

    body = json.dumps(
        {
            "model": model,
            "temperature": 0.15,
            "messages": messages,
        },
        ensure_ascii=False,
    ).encode("utf-8")

    url = api_base.rstrip("/") + "/chat/completions"
    req = urllib.request.Request(
        url,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {api_key}",
            "User-Agent": "ImmersiveDeck/2.0",
            "x-opencode-session": "imdeck-cua-agent-1",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        data = json.loads(resp.read().decode("utf-8", errors="replace"))
    raw = (data["choices"][0]["message"].get("content") or "").strip()
    s = raw.find("{")
    e = raw.rfind("}")
    if s >= 0 and e > s:
        raw = raw[s : e + 1]
    return json.loads(raw)


def main() -> None:
    if len(sys.argv) < 2:
        emit({"ev": "done", "ok": False, "summary": "缺少 CUA 操作目标"})
        return
    req = json.loads(sys.argv[1])
    goal = str(req.get("goal", "")).strip()
    api_base = str(req.get("api_base", "https://opencode.ai/zen/go/v1")).strip()
    api_key = str(req.get("api_key", "")).strip()
    model = str(req.get("model", "deepseek-v4.1-flash")).strip()
    max_steps = int(req.get("max_steps", 10) or 10)
    cua_bin = find_cua_driver(str(req.get("cua_bin", "")))

    if not goal or not api_key:
        emit({"ev": "done", "ok": False, "summary": "缺少操作目标或 API Key"})
        return
    if not cua_bin:
        emit({"ev": "done", "ok": False, "summary": "未找到 cua-driver.exe"})
        return

    emit({"ev": "step", "msg": f"CUA 后台驱动已接入 · 目标：{goal[:26]}"})
    client = None
    try:
        client = CuaMcpClient(cua_bin)
        apps_text, _ = client.call_tool("apps", {})
        emit({"ev": "step", "msg": "CUA · 已扫描桌面运行窗口，准备后台无打扰操作"})

        history: list[dict] = [
            {
                "role": "user",
                "content": f"[系统初始观测] apps({{}}) 返回：\n{apps_text[:2800]}",
            }
        ]
        last_view: int | None = None
        last_obs = apps_text

        for step_idx in range(1, max_steps + 1):
            plan = ask_cua_planner(api_base, api_key, model, goal, history)
            tool = str(plan.get("tool", "done")).strip().lower()
            args = plan.get("args") if isinstance(plan.get("args"), dict) else {}
            reason = str(plan.get("reason", "")).strip()

            if reason:
                emit({"ev": "step", "msg": f"CUA [{step_idx}] · {reason[:34]}"})

            if tool == "done":
                ok = bool(plan.get("ok", True))
                summary = str(plan.get("summary") or reason or "CUA 后台操作已完成").strip()
                emit({"ev": "done", "ok": ok, "summary": summary})
                return

            if tool not in ("apps", "computer"):
                emit({"ev": "done", "ok": False, "summary": f"不支持的 CUA 工具：{tool}"})
                return

            if tool == "computer" and "actions" in args and "view" not in args and last_view is not None:
                args["view"] = last_view

            risk = detect_high_risk_action(tool, args, last_obs)
            if risk:
                emit(
                    {
                        "ev": "done",
                        "ok": False,
                        "summary": f"已按 CUA 安全守则暂停（{risk}），请你在目标窗口亲自确认执行。",
                    }
                )
                return

            obs_text, new_view = client.call_tool(tool, args)
            if new_view is not None:
                last_view = new_view
            last_obs = obs_text

            history.append(
                {
                    "role": "assistant",
                    "content": json.dumps({"tool": tool, "args": args, "reason": reason}, ensure_ascii=False),
                }
            )
            view_hint = f" (view={last_view})" if last_view is not None else ""
            history.append(
                {
                    "role": "user",
                    "content": f"[{tool} 执行结果{view_hint}]：\n{obs_text[:3000]}",
                }
            )

        emit({"ev": "done", "ok": True, "summary": "CUA 后台操作已完成既定步骤。"})
    except Exception as exc:
        emit({"ev": "done", "ok": False, "summary": f"CUA 后台驱动遇到一点异常：{str(exc)[:80]}"})
    finally:
        if client is not None:
            client.close()


if __name__ == "__main__":
    main()

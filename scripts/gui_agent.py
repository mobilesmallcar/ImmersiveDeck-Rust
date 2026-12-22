import ctypes
import json
import os
import sys
import time
import urllib.request

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

try:
    import pyautogui
    import pyperclip
    import uiautomation as auto
except ImportError as _missing_exc:
    sys.stdout.write(
        json.dumps(
            {
                "ev": "error",
                "message": f"GUI 自动化可选依赖未安装 ({_missing_exc})，请运行: python -m pip install pyautogui pyperclip uiautomation",
            },
            ensure_ascii=False,
        )
        + "\n"
    )
    sys.stdout.flush()
    raise SystemExit(1)

# Safety: moving mouse to top-left corner (0,0) or pressing ESC immediately aborts!
pyautogui.FAILSAFE = True
pyautogui.PAUSE = 0.08

VK_ESCAPE = 0x1B


def esc_pressed() -> bool:
    try:
        return bool(ctypes.windll.user32.GetAsyncKeyState(VK_ESCAPE) & 0x8000)
    except Exception:
        return False


def emit(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def list_top_windows(limit: int = 24) -> list[dict]:
    wins = []
    try:
        root = auto.GetRootControl()
        for w in root.GetChildren():
            try:
                name = (w.Name or "").strip()
                if not name or name == "ImmersiveDeck":
                    continue
                rect = w.BoundingRectangle
                if rect.width() < 80 or rect.height() < 60:
                    continue
                wins.append(
                    {
                        "name": name[:60],
                        "class": (w.ClassName or "")[:32],
                        "x": int((rect.left + rect.right) / 2),
                        "y": int((rect.top + rect.bottom) / 2),
                        "w": int(rect.width()),
                        "h": int(rect.height()),
                    }
                )
                if len(wins) >= limit:
                    break
            except Exception:
                continue
    except Exception:
        pass
    return wins


def focus_window_by_query(query: str) -> str:
    q = (query or "").strip().lower()
    if not q:
        return "缺少窗口名称"
    try:
        root = auto.GetRootControl()
        for w in root.GetChildren():
            try:
                name = (w.Name or "").strip()
                cls = (w.ClassName or "").strip()
                if q in name.lower() or q in cls.lower():
                    w.SetActive()
                    try:
                        w.SetFocus()
                    except Exception:
                        pass
                    time.sleep(0.35)
                    return f"已切换到窗口「{name[:40]}」"
            except Exception:
                continue
    except Exception as exc:
        return f"切换窗口失败: {exc}"
    return f"未找到包含「{query}」的窗口"


def collect_ui_elements(max_items: int = 65, budget_sec: float = 2.0) -> tuple[str, list[dict]]:
    fg = auto.GetForegroundControl()
    fg_title = ""
    try:
        fg_title = (fg.Name or "").strip()
    except Exception:
        fg_title = "Desktop"

    interactive_types = {
        "ButtonControl",
        "EditControl",
        "MenuItemControl",
        "TabItemControl",
        "ListItemControl",
        "HyperlinkControl",
        "CheckBoxControl",
        "RadioButtonControl",
        "ComboBoxControl",
        "TextControl",
        "DataItemControl",
        "TreeItemControl",
    }
    elements = []
    seen = set()
    deadline = time.monotonic() + budget_sec

    def walk(ctrl, depth: int) -> None:
        if len(elements) >= max_items or depth > 6 or time.monotonic() > deadline:
            return
        try:
            ctype = ctrl.ControlTypeName or ""
            name = (ctrl.Name or "").strip()
            rect = ctrl.BoundingRectangle
            w, h = rect.width(), rect.height()
            if ctype in interactive_types and w >= 10 and h >= 10 and w <= 3600 and h <= 2000:
                cx = int((rect.left + rect.right) / 2)
                cy = int((rect.top + rect.bottom) / 2)
                if cx > 0 and cy > 0 and (name or ctype == "EditControl"):
                    key = (ctype, name[:32], cx // 16, cy // 16)
                    if key not in seen:
                        seen.add(key)
                        elements.append(
                            {
                                "id": len(elements) + 1,
                                "type": ctype.replace("Control", ""),
                                "name": (name or "输入框")[:45],
                                "x": cx,
                                "y": cy,
                            }
                        )
            # Never dive deep into huge Chromium web DOM DocumentControl subtrees (causes multi-second stalls!)
            if ctype == "DocumentControl" and depth >= 3:
                return
            for child in ctrl.GetChildren():
                if len(elements) >= max_items or time.monotonic() > deadline:
                    break
                walk(child, depth + 1)
        except Exception:
            pass

    if fg:
        walk(fg, 0)
    return fg_title, elements


def ask_planner(
    api_base: str,
    api_key: str,
    model: str,
    goal: str,
    fg_title: str,
    windows: list[dict],
    elements: list[dict],
    history: list[str],
) -> dict:
    sw, sh = pyautogui.size()
    sys_prompt = f"""你是运行在用户 Windows 11 电脑（分辨率 {sw}x{sh}）上的高精度 GUI 桌面操作专家。
你要根据用户目标、当前前台窗口、可交互 UI 控件坐标和已执行步骤，决定**下一步唯一动作**。

严禁操作支付确认、转账、删除账号、格式化磁盘等高危按钮；如果遇到需要人工确认的支付或登录验证码，立刻用 done 告知用户。

你必须只输出严格合法的 JSON（不要输出多余解释）：
{{
  "action": "focus_window" | "click" | "double_click" | "right_click" | "type_text" | "hotkey" | "scroll" | "wait" | "done",
  "reason": "用一句极简中文说明这一步在干嘛（给用户看的赛博提示）",
  "window": "focus_window时的窗口关键词",
  "x": 0,
  "y": 0,
  "text": "type_text时要输入的文本",
  "press_enter": true,
  "keys": ["ctrl", "f"],
  "amount": -400,
  "seconds": 1.0,
  "summary": "done时用一句自然中文汇报最终结果"
}}"""

    user_payload = {
        "goal": goal,
        "foreground_window": fg_title,
        "open_windows": [w["name"] for w in windows[:15]],
        "interactive_elements": elements[:60],
        "previous_steps": history[-8:],
    }
    body = json.dumps(
        {
            "model": model,
            "temperature": 0.1,
            "messages": [
                {"role": "system", "content": sys_prompt},
                {"role": "user", "content": json.dumps(user_payload, ensure_ascii=False)},
            ],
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
            "x-opencode-session": "imdeck-gui-agent-1",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        data = json.loads(resp.read().decode("utf-8", errors="replace"))
    raw = data["choices"][0]["message"]["content"].strip()
    s = raw.find("{")
    e = raw.rfind("}")
    if s >= 0 and e > s:
        raw = raw[s : e + 1]
    return json.loads(raw)


def main() -> None:
    if len(sys.argv) < 2:
        emit({"ev": "done", "ok": False, "summary": "缺少操作目标"})
        return
    req = json.loads(sys.argv[1])
    goal = str(req.get("goal", "")).strip()
    api_base = str(req.get("api_base", "https://opencode.ai/zen/go/v1")).strip()
    api_key = str(req.get("api_key", "")).strip()
    model = str(req.get("model", "deepseek-v4.1-flash")).strip()
    max_steps = int(req.get("max_steps", 8) or 8)

    if not goal or not api_key:
        emit({"ev": "done", "ok": False, "summary": "缺少操作目标或 API Key"})
        return

    emit({"ev": "step", "msg": f"接管桌面界面 · 目标：{goal[:26]}"})
    history: list[str] = []

    try:
        with auto.UIAutomationInitializerInThread():
            for step_idx in range(1, max_steps + 1):
                if esc_pressed():
                    emit({"ev": "done", "ok": False, "summary": "检测到你按了 Esc，已立刻停止自动操作。"})
                    return

                emit({"ev": "step", "msg": f"第 {step_idx} 步 · 正在读取前台界面控件..."})
                fg_title, elements = collect_ui_elements()
                windows = list_top_windows()
                emit({"ev": "step", "msg": f"第 {step_idx} 步 · 识别到 {len(elements)} 个控件，决策中..."})
                plan = ask_planner(api_base, api_key, model, goal, fg_title, windows, elements, history)
                act = str(plan.get("action", "done")).lower()
                reason = str(plan.get("reason", "")).strip()

                if reason:
                    emit({"ev": "step", "msg": f"第 {step_idx} 步 · {reason}"})

                if esc_pressed():
                    emit({"ev": "done", "ok": False, "summary": "检测到你按了 Esc，已立刻停止自动操作。"})
                    return

                if act == "done":
                    summary = str(plan.get("summary") or reason or "桌面操作已完成啦。").strip()
                    emit({"ev": "done", "ok": True, "summary": summary})
                    return
                elif act == "focus_window":
                    res = focus_window_by_query(str(plan.get("window", "")))
                    history.append(f"focus_window -> {res}")
                elif act == "click":
                    x, y = int(plan.get("x", 0)), int(plan.get("y", 0))
                    pyautogui.moveTo(x, y, duration=0.22, tween=pyautogui.easeOutQuad)
                    pyautogui.click()
                    history.append(f"click({x},{y}) {reason}")
                    time.sleep(0.35)
                elif act == "double_click":
                    x, y = int(plan.get("x", 0)), int(plan.get("y", 0))
                    pyautogui.moveTo(x, y, duration=0.22, tween=pyautogui.easeOutQuad)
                    pyautogui.doubleClick()
                    history.append(f"double_click({x},{y}) {reason}")
                    time.sleep(0.35)
                elif act == "right_click":
                    x, y = int(plan.get("x", 0)), int(plan.get("y", 0))
                    pyautogui.moveTo(x, y, duration=0.22, tween=pyautogui.easeOutQuad)
                    pyautogui.rightClick()
                    history.append(f"right_click({x},{y}) {reason}")
                    time.sleep(0.3)
                elif act == "type_text":
                    txt = str(plan.get("text", ""))
                    if txt:
                        pyperclip.copy(txt)
                        time.sleep(0.06)
                        pyautogui.hotkey("ctrl", "v")
                        time.sleep(0.12)
                    if plan.get("press_enter", True):
                        pyautogui.press("enter")
                    history.append(f"type_text('{txt[:24]}', enter={plan.get('press_enter', True)})")
                    time.sleep(0.45)
                elif act == "hotkey":
                    keys = [str(k).lower() for k in (plan.get("keys") or []) if str(k).strip()]
                    if keys:
                        pyautogui.hotkey(*keys)
                    history.append(f"hotkey({keys})")
                    time.sleep(0.35)
                elif act == "scroll":
                    amt = int(plan.get("amount", -400))
                    pyautogui.scroll(amt)
                    history.append(f"scroll({amt})")
                    time.sleep(0.25)
                elif act == "wait":
                    sec = max(0.2, min(3.0, float(plan.get("seconds", 1.0))))
                    time.sleep(sec)
                    history.append(f"wait({sec}s)")
                else:
                    history.append(f"unknown({act})")

            emit({"ev": "done", "ok": True, "summary": "已完成本轮桌面界面操作，你可以看看效果啦。"})
    except pyautogui.FailSafeException:
        emit({"ev": "done", "ok": False, "summary": "鼠标移到左上角安全区，已紧急暂停自动操作。"})
    except Exception as exc:
        emit({"ev": "done", "ok": False, "summary": f"桌面操作遇到异常：{str(exc)[:80]}"})


if __name__ == "__main__":
    main()

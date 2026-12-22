"""Visual 5-department fault-localization dashboard generator (offline HTML, zero server overhead)."""

from __future__ import annotations

import html
import json
from pathlib import Path
from typing import Any, Dict, List

from .pipeline import STAGES, STAGE_IDS

STATUS_META: Dict[str, tuple[str, str]] = {
    "pass": ("已通过", "st-pass"),
    "warn": ("有提醒", "st-warn"),
    "failed": ("卡点红灯", "st-fail"),
    "pending": ("待执行", "st-pend"),
}


def _collect_projects(projects_root: Path) -> List[Dict[str, Any]]:
    projects: List[Dict[str, Any]] = []
    if not projects_root.is_dir():
        return projects
    for pjson in sorted(projects_root.glob("*/project.json"), reverse=True):
        try:
            obj = json.loads(pjson.read_text(encoding="utf-8"))
            obj["_dir"] = str(pjson.parent.resolve())
            projects.append(obj)
        except Exception:
            continue
    return projects


def _find_preview_image(project_dir: Path) -> str:
    for pattern in [
        "04_media/xhs_slides/slide_01.png",
        "04_media/**/*.png",
        "01_intel/keyframes/shot_01.jpg",
    ]:
        matches = list(project_dir.glob(pattern))
        if matches and matches[0].is_file():
            return matches[0].as_uri()
    return ""


def render_dashboard_html(projects_root: str) -> str:
    """Scan all projects under `projects_root` and return a responsive VisionOS 5-stage fault dashboard HTML string."""
    root = Path(projects_root).resolve()
    projects = _collect_projects(root)

    total = len(projects)
    blocked = 0
    ready = 0
    winners = 0

    rows_html: List[str] = []
    blockers_html: List[str] = []

    for proj in projects:
        pdir = Path(proj["_dir"])
        stages = proj.get("stages") or {}
        title = html.escape(str(proj.get("title") or proj.get("project_id") or "未命名"))
        platform = html.escape(str(proj.get("platform") or "both"))
        persona = html.escape(str(proj.get("account_persona") or ""))
        preview = _find_preview_image(pdir)
        thumb_html = f'<img class="proj-thumb" src="{preview}" alt="" />' if preview else '<span class="proj-thumb empty">🎬</span>'

        proj_has_fail = False
        proj_all_ok = True
        stage_cells: List[str] = []

        for st in STAGES:
            sid = st["id"]
            st_obj = stages.get(sid) or {}
            status = str(st_obj.get("status") or "pending")
            label, cls = STATUS_META.get(status, ("待执行", "st-pend"))
            errs = st_obj.get("errors") or []
            warns = st_obj.get("warnings") or []
            if status == "failed":
                proj_has_fail = True
                proj_all_ok = False
                blockers_html.append(
                    f"""
                    <article class="blocker-card">
                      <div class="bc-head">
                        <span class="badge st-fail">{html.escape(st['dept'])} · {sid}</span>
                        <b>{title}</b>
                      </div>
                      <ul class="bc-list">{"".join(f"<li>{html.escape(str(e))}</li>" for e in errs)}</ul>
                      <code class="bc-cmd">python scripts/creator_studio/studio.py run-stage "{html.escape(str(pdir))}" --stage {sid}</code>
                    </article>
                    """
                )
            elif status == "pending":
                proj_all_ok = False

            detail = ""
            if errs:
                detail = f'<div class="cell-note err">{html.escape(str(errs[0]))}</div>'
            elif warns:
                detail = f'<div class="cell-note warn">{html.escape(str(warns[0]))}</div>'
            elif st_obj.get("elapsed_ms") is not None:
                detail = f'<div class="cell-note ok">{st_obj["elapsed_ms"]:.0f}ms</div>'

            stage_cells.append(f'<td><span class="badge {cls}">{label}</span>{detail}</td>')

        if proj_has_fail:
            blocked += 1
        elif proj_all_ok:
            ready += 1

        diag = proj.get("diagnosis")
        if diag:
            verdict = diag.get("verdict")
            if verdict == "winner":
                winners += 1
            sm = diag.get("summary_metrics") or {}
            findings = diag.get("findings") or []
            if findings:
                blame = " + ".join(findings[0].get("blame_stages") or [])
                diag_html = (
                    f'<span class="badge st-fail">归因: {html.escape(blame)}</span>'
                    f'<div class="cell-note err">{html.escape(str(findings[0].get("problem") or ""))}</div>'
                )
            else:
                diag_html = (
                    f'<span class="badge st-pass">爆款达标</span>'
                    f'<div class="cell-note ok">CTR {sm.get("ctr_pct",0)}% · 互动 {sm.get("engagement_rate_pct",0)}%</div>'
                )
        else:
            diag_html = '<span class="badge st-pend">待录入24h数据</span>'

        rows_html.append(
            f"""
            <tr>
              <th scope="row">
                <div class="proj-head">
                  {thumb_html}
                  <div class="proj-meta">
                    <div class="proj-title">{title}</div>
                    <div class="proj-sub">{platform} · {persona}</div>
                  </div>
                </div>
              </th>
              {"".join(stage_cells)}
              <td>{diag_html}</td>
            </tr>
            """
        )

    table_body = (
        "".join(rows_html)
        if rows_html
        else '<tr><td colspan="7" class="empty-row">尚无选题项目，点击右上角「+ 新建选题项目」或运行 studio.py init-project 即可秒级创建 5 部门标准工作台</td></tr>'
    )
    blockers_section = (
        f'<section class="blockers"><h2>🚨 当前卡点快速定位（直接只重跑对应工位）</h2><div class="blocker-grid">{"".join(blockers_html)}</div></section>'
        if blockers_html
        else '<section class="blockers ok-banner">✅ 当前所有项目无阻塞红灯！</section>'
    )

    doc = f"""<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Creator Studio · 5部门流水线与排障看板</title>
<style>
  :root {{
    color-scheme: dark;
    --bg: #070b14;
    --surface: rgba(15, 22, 38, 0.78);
    --surface-solid: #0f1628;
    --border: rgba(255, 255, 255, 0.12);
    --ink: #f1f5f9;
    --muted: rgba(203, 213, 225, 0.68);
    --accent: #38bdf8;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  *::-webkit-scrollbar {{ width: 5px; height: 5px; }}
  *::-webkit-scrollbar-track {{ background: transparent; }}
  *::-webkit-scrollbar-thumb {{ background: rgba(148, 163, 184, 0.26); border-radius: 999px; }}
  body {{
    min-height: 100vh;
    padding: 24px 28px;
    background: radial-gradient(circle at 12% 8%, rgba(56,189,248,0.14), transparent 38%),
                radial-gradient(circle at 88% 90%, rgba(168,85,247,0.12), transparent 40%),
                var(--bg);
    color: var(--ink);
    font-family: "Segoe UI Variable Display", "Segoe UI Variable", "PingFang SC", "Microsoft YaHei UI", system-ui, sans-serif;
  }}
  body.is-embed {{ padding: 16px 20px; }}
  body.is-embed .brand-block {{ display: none; }}
  body.is-embed header {{ justify-content: flex-end; margin-bottom: 16px; }}
  header {{ display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:16px; margin-bottom:22px; }}
  h1 {{ font-size:22px; font-weight:800; letter-spacing:-0.01em; }}
  .sub {{ font-size:12.5px; color:var(--muted); margin-top:4px; }}
  .head-right {{ display:flex; flex-wrap:wrap; align-items:center; gap:10px; }}
  .kpis {{ display:flex; flex-wrap:wrap; gap:10px; }}
  .kpi {{
    padding:9px 15px; border-radius:14px;
    background:var(--surface); border:1px solid var(--border);
    backdrop-filter: blur(24px) saturate(160%);
    -webkit-backdrop-filter: blur(24px) saturate(160%);
    min-width:102px;
  }}
  .kpi b {{ display:block; font-size:19px; font-variant-numeric:tabular-nums; }}
  .kpi span {{ font-size:11.5px; color:var(--muted); }}
  .new-btn {{
    height: 40px; padding: 0 16px; border-radius: 12px; cursor: pointer;
    font: inherit; font-size: 13px; font-weight: 700; color: #fff;
    background: linear-gradient(135deg, rgba(56, 189, 248, 0.32), rgba(99, 102, 241, 0.36));
    border: 1px solid rgba(125, 211, 252, 0.56);
    box-shadow: 0 4px 16px rgba(56, 189, 248, 0.18), inset 0 1px 0 rgba(255, 255, 255, 0.18);
    transition: all 0.16s ease;
  }}
  .new-btn:hover {{
    background: linear-gradient(135deg, rgba(56, 189, 248, 0.44), rgba(99, 102, 241, 0.48));
    border-color: rgba(186, 230, 253, 0.72);
  }}
  .table-wrapper {{
    overflow: auto;
    max-inline-size: 100%;
    max-block-size: min(620px, 75vh);
    border-radius: 18px;
    border: 1px solid var(--border);
    background: var(--surface);
    backdrop-filter: blur(24px) saturate(160%);
    -webkit-backdrop-filter: blur(24px) saturate(160%);
    container-type: inline-size;
  }}
  .table-wrapper:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
  table {{
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    --label-2: "01 情报部";
    --label-3: "02 策划部";
    --label-4: "03 声音部";
    --label-5: "04 剪辑部";
    --label-6: "05 运营部";
    --label-7: "24h 流量归因";
  }}
  caption {{
    text-align: left;
    padding: 14px 18px 8px;
    font-size: 13px;
    font-weight: 700;
    color: var(--muted);
  }}
  thead {{
    position: sticky;
    inset-block-start: 0;
    z-index: 2;
  }}
  thead th {{
    background: #0d1424;
    padding: 12px 14px;
    text-align: left;
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }}
  tbody th {{
    position: sticky;
    inset-inline-start: 0;
    z-index: 1;
    background: var(--surface-solid);
    padding: 14px 16px;
    text-align: left;
    border-bottom: 1px solid var(--border);
    min-width: 240px;
  }}
  tbody td {{
    padding: 14px;
    vertical-align: top;
    border-bottom: 1px solid var(--border);
    min-width: 135px;
  }}
  .proj-head {{ display:flex; align-items:center; gap:12px; }}
  .proj-thumb {{
    width:42px; height:54px; border-radius:8px; object-fit:cover; flex-shrink:0;
    border:1px solid var(--border); background:#1e293b;
  }}
  .proj-thumb.empty {{ display:inline-flex; align-items:center; justify-content:center; font-size:18px; }}
  .proj-title {{ font-size:14px; font-weight:750; line-height:1.3; }}
  .proj-sub {{ font-size:11.5px; color:var(--muted); margin-top:3px; }}
  .badge {{
    display:inline-flex; align-items:center; gap:5px;
    padding:3px 9px; border-radius:999px; font-size:11.5px; font-weight:700; white-space:nowrap;
  }}
  .st-pass {{ background:rgba(16,185,129,0.16); color:#6ee7b7; border:1px solid rgba(16,185,129,0.38); }}
  .st-warn {{ background:rgba(245,158,11,0.16); color:#fcd34d; border:1px solid rgba(245,158,11,0.38); }}
  .st-fail {{ background:rgba(244,63,94,0.18); color:#fda4af; border:1px solid rgba(244,63,94,0.44); }}
  .st-pend {{ background:rgba(148,163,184,0.14); color:#cbd5e1; border:1px solid rgba(148,163,184,0.28); }}
  .cell-note {{ margin-top:6px; font-size:11.5px; line-height:1.45; max-width:210px; }}
  .cell-note.err {{ color:#fda4af; }}
  .cell-note.warn {{ color:#fde68a; }}
  .cell-note.ok {{ color:var(--muted); }}
  .empty-row {{ text-align:center; padding:32px; color:var(--muted); }}
  .blockers {{ margin-top:22px; }}
  .blockers h2 {{ font-size:16px; margin-bottom:12px; }}
  .ok-banner {{
    padding:14px 18px; border-radius:14px;
    background:rgba(16,185,129,0.12); border:1px solid rgba(16,185,129,0.32); color:#a7f3d0; font-weight:700;
  }}
  .blocker-grid {{ display:grid; grid-template-columns:repeat(auto-fill, minmax(340px, 1fr)); gap:12px; }}
  .blocker-card {{
    padding:14px 16px; border-radius:14px;
    background:rgba(244,63,94,0.08); border:1px solid rgba(244,63,94,0.28);
  }}
  .bc-head {{ display:flex; align-items:center; gap:8px; margin-bottom:8px; }}
  .bc-list {{ padding-left:18px; font-size:12.5px; color:#fecdd3; line-height:1.55; margin-bottom:10px; }}
  .bc-cmd {{
    display:block; padding:8px 10px; border-radius:8px;
    background:rgba(0,0,0,0.42); color:#7dd3fc; font-size:11px; overflow-x:auto;
  }}
  @container (width < 760px) {{
    table, thead, tbody, tr, th, td {{ display: block; }}
    thead {{ display: none; }}
    tr {{ margin: 12px; border: 1px solid var(--border); border-radius: 14px; overflow: hidden; }}
    tbody th {{ position: sticky; inset-block-start: 0; z-index: 2; }}
    tbody td {{ display: flex; flex-direction: column; gap: 4px; }}
    td:nth-child(2)::before {{ content: var(--label-2) ": "; font-size: 11px; color: var(--muted); }}
    td:nth-child(3)::before {{ content: var(--label-3) ": "; font-size: 11px; color: var(--muted); }}
    td:nth-child(4)::before {{ content: var(--label-4) ": "; font-size: 11px; color: var(--muted); }}
    td:nth-child(5)::before {{ content: var(--label-5) ": "; font-size: 11px; color: var(--muted); }}
    td:nth-child(6)::before {{ content: var(--label-6) ": "; font-size: 11px; color: var(--muted); }}
    td:nth-child(7)::before {{ content: var(--label-7) ": "; font-size: 11px; color: var(--muted); }}
  }}
  dialog {{
    margin: auto; padding: 22px; width: min(420px, 92vw);
    border-radius: 20px; border: 1px solid rgba(125, 211, 252, 0.3);
    background: rgba(15, 22, 38, 0.96); color: var(--ink);
    box-shadow: 0 28px 72px rgba(0,0,0,0.75);
  }}
  dialog::backdrop {{ background: rgba(4, 7, 15, 0.65); backdrop-filter: blur(12px); }}
  .dlg-form {{ display:flex; flex-direction:column; gap:12px; }}
  .dlg-form input, .dlg-form select {{
    width:100%; padding:9px 12px; border-radius:10px; border:1px solid var(--border);
    background:rgba(6, 10, 20, 0.78); color:var(--ink); font:inherit; font-size:13px; outline:none;
  }}
  .dlg-form input:focus, .dlg-form select:focus {{ border-color: var(--accent); }}
  .dlg-acts {{ display:flex; justify-content:flex-end; gap:8px; margin-top:4px; }}
  .dlg-btn {{
    padding:7px 14px; border-radius:10px; border:1px solid var(--border);
    background:rgba(255,255,255,0.08); color:var(--ink); font:inherit; font-size:12.5px; font-weight:650; cursor:pointer;
  }}
</style>
</head>
<body>
  <header>
    <div class="brand-block">
      <h1>🎬 Creator Studio · 5部门协作与排障看板</h1>
      <div class="sub">平时单总控零运维串行推进 · 任意工位亮红灯可 3 秒定位并单独重跑 · 随时按 roles/ SOP 扩编多 Agent</div>
    </div>
    <div class="head-right">
      <div class="kpis">
        <div class="kpi"><b>{total}</b><span>总项目</span></div>
        <div class="kpi"><b style="color:#6ee7b7">{ready}</b><span>可发布</span></div>
        <div class="kpi"><b style="color:#fda4af">{blocked}</b><span>红灯卡点</span></div>
        <div class="kpi"><b style="color:#7dd3fc">{winners}</b><span>复盘爆款</span></div>
      </div>
      <button type="button" class="new-btn" id="btnNewCreatorProj">+ 新建选题项目</button>
    </div>
  </header>

  <div tabindex="0" role="region" aria-labelledby="pipeline-table-caption" class="table-wrapper">
    <table>
      <caption id="pipeline-table-caption">5 工位生产健康度与 24 小时流量归因矩阵</caption>
      <thead>
        <tr>
          <th scope="col">内容项目</th>
          <th scope="col">01 情报部</th>
          <th scope="col">02 策划部</th>
          <th scope="col">03 声音部</th>
          <th scope="col">04 剪辑部</th>
          <th scope="col">05 运营部</th>
          <th scope="col">24h 流量归因</th>
        </tr>
      </thead>
      <tbody>
        {table_body}
      </tbody>
    </table>
  </div>

  {blockers_section}

  <dialog id="dlgNewProj">
    <form class="dlg-form" id="formNewProj" method="dialog">
      <h3 style="font-size:16px;font-weight:750;">新建 5 部门标准选题项目</h3>
      <input type="text" id="projTitle" placeholder="输入选题标题（如：AI 桌面主舱沉浸体验拆解）" required />
      <select id="projPlatform">
        <option value="both">抖音 + 小红书双平台 (both)</option>
        <option value="douyin">抖音短视频 (douyin)</option>
        <option value="xiaohongshu">小红书图文/视频 (xiaohongshu)</option>
      </select>
      <input type="text" id="projPersona" placeholder="账号人设（可选，如：极客效率派）" />
      <div class="dlg-acts">
        <button type="button" class="dlg-btn" id="btnCancelProj">取消</button>
        <button type="submit" class="new-btn" style="height:34px;">立即创建</button>
      </div>
    </form>
  </dialog>

  <script>
  (() => {{
    if (new URLSearchParams(window.location.search).get('embed') === '1') {{
      document.body.classList.add('is-embed');
    }}
    const dlg = document.getElementById('dlgNewProj');
    const btn = document.getElementById('btnNewCreatorProj');
    if (location.protocol !== 'http:' && location.protocol !== 'https:' && btn) {{
      btn.style.display = 'none';
    }}
    btn?.addEventListener('click', () => {{ dlg?.showModal(); document.getElementById('projTitle')?.focus(); }});
    document.getElementById('btnCancelProj')?.addEventListener('click', () => dlg?.close());
    document.getElementById('formNewProj')?.addEventListener('submit', async (e) => {{
      e.preventDefault();
      const title = (document.getElementById('projTitle')?.value || '').trim();
      if (!title) return;
      const platform = document.getElementById('projPlatform')?.value || 'both';
      const account_persona = (document.getElementById('projPersona')?.value || '').trim();
      try {{
        const res = await fetch('/api/creator/projects', {{
          method: 'POST',
          headers: {{ 'Content-Type': 'application/json' }},
          body: JSON.stringify({{ title, platform, account_persona }}),
        }});
        if (res.ok) window.location.reload();
      }} catch (_) {{}}
    }});
    document.addEventListener('keydown', (e) => {{
      if (e.key === 'Escape' && !document.querySelector('dialog[open]') && window.parent !== window) {{
        e.preventDefault();
        window.parent.postMessage({{ type: 'org_studio_esc' }}, '*');
      }}
    }});
  }})();
  </script>
</body>
</html>
"""
    return doc


def build_dashboard_html(projects_root: str, output_html: str) -> str:
    """Scan all projects under `projects_root` and write a responsive 5-stage fault dashboard file."""
    doc = render_dashboard_html(projects_root)
    out = Path(output_html).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(doc, encoding="utf-8")
    return str(out)

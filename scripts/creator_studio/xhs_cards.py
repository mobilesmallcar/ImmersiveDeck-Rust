"""Xiaohongshu 3:4 (1242x1660) high-conversion card deck renderer using local Edge Headless.

Zero font garbling, crisp Chinese typography, optional Nano Banana artwork backdrop,
and 4 distinctive themes (editorial, minimal, cyber, warm).
"""

from __future__ import annotations

import concurrent.futures
import html
import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional

from .env_utils import CREATE_NO_WINDOW, find_edge_binary

CARD_WIDTH = 1242
CARD_HEIGHT = 1660

THEMES: Dict[str, Dict[str, str]] = {
    "editorial": {
        "bg": "#0e1118",
        "surface": "rgba(255, 255, 255, 0.06)",
        "border": "rgba(255, 255, 255, 0.14)",
        "ink": "#f5f7fb",
        "muted": "rgba(245, 247, 251, 0.68)",
        "accent": "#ff4d6d",
        "accent_soft": "rgba(255, 77, 109, 0.18)",
        "gradient": "radial-gradient(circle at 18% 12%, rgba(255,77,109,0.28), transparent 46%), radial-gradient(circle at 86% 88%, rgba(56,189,248,0.22), transparent 50%)",
    },
    "minimal": {
        "bg": "#f7f5f0",
        "surface": "rgba(255, 255, 255, 0.88)",
        "border": "rgba(24, 24, 27, 0.10)",
        "ink": "#18181b",
        "muted": "rgba(24, 24, 27, 0.62)",
        "accent": "#e11d48",
        "accent_soft": "rgba(225, 29, 72, 0.10)",
        "gradient": "radial-gradient(circle at 90% 8%, rgba(225,29,72,0.08), transparent 42%), radial-gradient(circle at 10% 92%, rgba(245,158,11,0.09), transparent 46%)",
    },
    "cyber": {
        "bg": "#060913",
        "surface": "rgba(13, 21, 38, 0.78)",
        "border": "rgba(56, 189, 248, 0.28)",
        "ink": "#eef8ff",
        "muted": "rgba(186, 230, 253, 0.74)",
        "accent": "#22d3ee",
        "accent_soft": "rgba(34, 211, 238, 0.16)",
        "gradient": "radial-gradient(circle at 20% 10%, rgba(34,211,238,0.26), transparent 48%), radial-gradient(circle at 85% 85%, rgba(168,85,247,0.24), transparent 50%)",
    },
    "warm": {
        "bg": "#fff8ee",
        "surface": "rgba(255, 255, 255, 0.86)",
        "border": "rgba(180, 83, 9, 0.14)",
        "ink": "#2c1c12",
        "muted": "rgba(68, 43, 28, 0.66)",
        "accent": "#ea580c",
        "accent_soft": "rgba(234, 88, 12, 0.12)",
        "gradient": "radial-gradient(circle at 82% 14%, rgba(251,146,60,0.20), transparent 46%), radial-gradient(circle at 16% 86%, rgba(253,224,71,0.20), transparent 48%)",
    },
}


def _file_url(path_str: Optional[str]) -> str:
    if not path_str:
        return ""
    p = Path(path_str).resolve()
    if not p.is_file():
        return ""
    return p.as_uri()


def build_card_html(
    card: Dict[str, Any],
    index: int,
    total: int,
    theme_name: str = "editorial",
    brand: str = "",
) -> str:
    t = THEMES.get(theme_name, THEMES["editorial"])
    kind = card.get("kind") or ("cover" if index == 0 else "content")
    kicker = html.escape(str(card.get("kicker") or (f"PART {index:02d}" if index > 0 else "干货收藏")))
    title = html.escape(str(card.get("title") or "")).replace("\n", "<br/>")
    subtitle = html.escape(str(card.get("subtitle") or "")).replace("\n", "<br/>")
    highlight = html.escape(str(card.get("highlight") or ""))
    footer_cta = html.escape(str(card.get("footer") or brand or "点赞收藏 · 防止划走找不到"))
    bg_image_url = _file_url(card.get("bg_image"))

    points: List[Any] = card.get("points") or []
    points_html = ""
    if points:
        rows = []
        for idx_p, pt in enumerate(points, start=1):
            if isinstance(pt, dict):
                head = html.escape(str(pt.get("head") or ""))
                body = html.escape(str(pt.get("body") or ""))
                rows.append(
                    f"""
                    <div class="pt-card">
                      <div class="pt-num">{idx_p:02d}</div>
                      <div class="pt-text">
                        <div class="pt-head">{head}</div>
                        <div class="pt-body">{body}</div>
                      </div>
                    </div>
                    """
                )
            else:
                rows.append(
                    f"""
                    <div class="pt-card">
                      <div class="pt-num">{idx_p:02d}</div>
                      <div class="pt-text">
                        <div class="pt-body solo">{html.escape(str(pt))}</div>
                      </div>
                    </div>
                    """
                )
        points_html = f'<div class="pt-list">{"".join(rows)}</div>'

    quote = html.escape(str(card.get("quote") or ""))
    quote_html = f'<div class="quote-box">{quote}</div>' if quote else ""

    bg_layer = ""
    if bg_image_url:
        if theme_name in ("editorial", "cyber"):
            scrim_bg = (
                "linear-gradient(180deg, rgba(8,10,16,0.88) 0%, rgba(8,10,16,0.58) 42%, "
                "rgba(8,10,16,0.14) 74%, rgba(8,10,16,0.78) 100%)"
            )
        else:
            scrim_bg = (
                "linear-gradient(180deg, rgba(255,252,247,0.92) 0%, rgba(255,252,247,0.72) 44%, "
                "rgba(255,252,247,0.22) 76%, rgba(255,252,247,0.86) 100%)"
            )
        bg_layer = (
            f'<div class="bg-photo" style="background-image:url(\'{bg_image_url}\')"></div>'
            f'<div class="bg-scrim" style="background:{scrim_bg}"></div>'
        )

    cover_class = "is-cover" if kind == "cover" else "is-content"
    highlight_html = f'<div class="cover-badge">{highlight}</div>' if highlight else ""
    is_last = (index + 1) >= total
    right_hint = html.escape(str(card.get("right_hint") or ("END · 收藏备用" if is_last else "SWIPE →")))

    return f"""<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  html, body {{
    width: {CARD_WIDTH}px;
    height: {CARD_HEIGHT}px;
    overflow: hidden;
    background: {t["bg"]};
    color: {t["ink"]};
    font-family: "Microsoft YaHei UI", "PingFang SC", "Segoe UI Variable", system-ui, sans-serif;
    -webkit-font-smoothing: antialiased;
  }}
  .canvas {{
    position: relative;
    width: 100%;
    height: 100%;
    padding: 84px 78px 74px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background-image: {t["gradient"]};
  }}
  .bg-photo, .bg-scrim {{
    position: absolute;
    inset: 0;
    background-size: cover;
    background-position: center;
    z-index: 0;
  }}
  .canvas > *:not(.bg-photo):not(.bg-scrim) {{
    position: relative;
    z-index: 2;
  }}
  .top-meta {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: {t["muted"]};
  }}
  .kicker-pill {{
    display: inline-flex;
    align-items: center;
    gap: 12px;
    padding: 12px 26px;
    border-radius: 999px;
    background: {t["accent_soft"]};
    border: 2px solid {t["accent"]};
    color: {t["accent"]};
    font-size: 30px;
    font-weight: 800;
    letter-spacing: 0.05em;
  }}
  .page-num {{
    font-variant-numeric: tabular-nums;
    font-size: 32px;
    font-weight: 700;
    opacity: 0.72;
  }}
  .main {{
    display: flex;
    flex-direction: column;
    gap: 36px;
    margin: auto 0;
  }}
  .is-cover .main {{
    margin: 72px 0 auto 0;
  }}
  .is-cover .title {{
    font-size: 108px;
    line-height: 1.18;
    font-weight: 900;
    letter-spacing: -0.02em;
    text-shadow: 0 10px 36px rgba(0, 0, 0, 0.45);
  }}
  .is-content .title {{
    font-size: 72px;
    line-height: 1.24;
    font-weight: 900;
    letter-spacing: -0.015em;
  }}
  .subtitle {{
    font-size: 40px;
    line-height: 1.55;
    color: {t["muted"]};
    font-weight: 500;
  }}
  .cover-badge {{
    align-self: flex-start;
    padding: 18px 34px;
    border-radius: 22px;
    background: {t["accent"]};
    color: #fff;
    font-size: 40px;
    font-weight: 800;
    box-shadow: 0 18px 46px rgba(0, 0, 0, 0.28);
  }}
  .pt-list {{
    display: flex;
    flex-direction: column;
    gap: 26px;
  }}
  .pt-card {{
    display: flex;
    align-items: flex-start;
    gap: 26px;
    padding: 32px 34px;
    border-radius: 28px;
    background: {t["surface"]};
    border: 2px solid {t["border"]};
    backdrop-filter: blur(18px);
  }}
  .pt-num {{
    width: 66px;
    height: 66px;
    border-radius: 18px;
    background: {t["accent"]};
    color: #fff;
    font-size: 32px;
    font-weight: 900;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }}
  .pt-text {{
    display: flex;
    flex-direction: column;
    gap: 10px;
  }}
  .pt-head {{
    font-size: 42px;
    font-weight: 800;
    line-height: 1.3;
  }}
  .pt-body {{
    font-size: 34px;
    line-height: 1.52;
    color: {t["muted"]};
    font-weight: 500;
  }}
  .pt-body.solo {{
    color: {t["ink"]};
    font-size: 38px;
    font-weight: 700;
  }}
  .quote-box {{
    padding: 32px 38px;
    border-left: 10px solid {t["accent"]};
    border-radius: 16px;
    background: {t["accent_soft"]};
    font-size: 36px;
    line-height: 1.55;
    font-weight: 700;
  }}
  .foot {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 28px;
    border-top: 2px solid {t["border"]};
    font-size: 30px;
    font-weight: 700;
    color: {t["muted"]};
  }}
  .foot-dot {{
    display: inline-block;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: {t["accent"]};
    margin-right: 12px;
  }}
</style>
</head>
<body>
  <div class="canvas {cover_class}">
    {bg_layer}
    <div class="top-meta">
      <div class="kicker-pill">{kicker}</div>
      <div class="page-num">{index + 1:02d} / {total:02d}</div>
    </div>
    <div class="main">
      {highlight_html}
      <div class="title">{title}</div>
      {f'<div class="subtitle">{subtitle}</div>' if subtitle else ''}
      {points_html}
      {quote_html}
    </div>
    <div class="foot">
      <div><span class="foot-dot"></span>{footer_cta}</div>
      <div>{right_hint}</div>
    </div>
  </div>
</body>
</html>
"""


def render_xhs_deck(spec: Dict[str, Any], output_dir: str) -> List[str]:
    """Render a deck specification into crisp 1242x1660 (3:4) PNG cards via local Edge Headless."""
    edge = find_edge_binary()
    if not edge:
        raise RuntimeError("Microsoft Edge / Chrome not found for headless card rendering.")

    out_path = Path(output_dir).resolve()
    out_path.mkdir(parents=True, exist_ok=True)
    cards = spec.get("cards") or []
    if not cards:
        raise ValueError("Deck spec must contain at least one entry in 'cards'.")

    theme = spec.get("theme", "editorial")
    brand = spec.get("brand", "")
    rendered: List[str] = []

    with tempfile.TemporaryDirectory(prefix="xhs_cards_") as tmp:
        tmp_dir = Path(tmp)

        def _render_one(idx: int, card: Dict[str, Any]) -> str:
            html_str = build_card_html(card, idx, len(cards), theme_name=theme, brand=brand)
            html_file = tmp_dir / f"card_{idx + 1:02d}.html"
            html_file.write_text(html_str, encoding="utf-8")
            png_file = out_path / f"slide_{idx + 1:02d}.png"
            profile_dir = tmp_dir / f"prof_{idx}"
            cmd = [
                edge,
                "--headless=new",
                "--disable-gpu",
                "--hide-scrollbars",
                "--no-first-run",
                "--no-default-browser-check",
                f"--user-data-dir={profile_dir}",
                f"--window-size={CARD_WIDTH},{CARD_HEIGHT}",
                "--force-device-scale-factor=1",
                f"--screenshot={png_file}",
                html_file.as_uri(),
            ]
            proc = subprocess.run(
                cmd,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=30,
                creationflags=CREATE_NO_WINDOW,
            )
            if proc.returncode != 0 or not png_file.is_file():
                raise RuntimeError(
                    f"Edge headless screenshot failed on slide {idx + 1}: {proc.stderr or proc.stdout}"
                )
            return str(png_file)

        workers = min(4, max(1, len(cards)))
        with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
            futures = [pool.submit(_render_one, i, c) for i, c in enumerate(cards)]
            rendered = [f.result() for f in futures]

    manifest = {
        "theme": theme,
        "brand": brand,
        "width": CARD_WIDTH,
        "height": CARD_HEIGHT,
        "slides": rendered,
    }
    (out_path / "deck_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    return rendered

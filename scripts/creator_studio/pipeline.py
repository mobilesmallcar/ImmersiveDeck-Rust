"""5-Stage Creator Collaboration Pipeline: standardized handoff, automated quality gates & traffic attribution.

Designed for a "1 Orchestrator + 5 Standardized Stations" workflow:
- Zero multi-agent overhead for daily solo production
- Plug-and-play scale-up to dedicated subagents / multi-team runs anytime
- Instant fault localization both pre-publish (automated stage gates) and post-publish (24h metrics diagnosis)
"""

from __future__ import annotations

import datetime as dt
import json
import re
import struct
import time
from pathlib import Path
from typing import Any, Dict, List, Optional

from .env_utils import probe_media
from .fast_render import fast_render_video
from .jianying_builder import build_jianying_draft
from .viral_analyzer import analyze_viral_video
from .xhs_cards import CARD_HEIGHT, CARD_WIDTH, render_xhs_deck

STAGES: List[Dict[str, str]] = [
    {"id": "01_intel", "dept": "情报部", "focus": "找爆款 · 拉片拆镜 · 评论区痛点"},
    {"id": "02_script", "dept": "策划部", "focus": "前3秒钩子 · 逐字稿 · 字幕分段"},
    {"id": "03_audio", "dept": "声音部", "focus": "口播/TTS · 去气口 · BGM卡点"},
    {"id": "04_media", "dept": "剪辑部", "focus": "底图/套图 · 剪映草稿 · NVENC硬编"},
    {"id": "05_ops", "dept": "运营部", "focus": "标题A/B · 主页一致 · 草稿发布 · 复盘"},
]

STAGE_IDS = [s["id"] for s in STAGES]

# High-risk China platform compliance / absolute-claim words on Douyin & Xiaohongshu
BANNED_CLAIM_WORDS: List[str] = [
    "全网第一",
    "全网最低",
    "绝对有效",
    "100%有效",
    "100%赚钱",
    "稳赚不赔",
    "躺赚",
    "暴富",
    "国家级",
    "顶级最好",
    "包过",
    "保证爆单",
    "唯一最好",
    "永久根治",
    "秒杀一切",
]


def _now_iso() -> str:
    return dt.datetime.now().astimezone().isoformat(timespec="seconds")


def _slugify(text: str) -> str:
    clean = re.sub(r"[^\w\u4e00-\u9fff-]+", "_", text.strip())
    clean = re.sub(r"_+", "_", clean).strip("_")
    return clean[:42] or "untitled"


def _read_json(path: Path) -> Optional[Dict[str, Any]]:
    if not path.is_file():
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except Exception:
        return None


def _write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")


def find_banned_words(text: str) -> List[str]:
    if not text:
        return []
    return [w for w in BANNED_CLAIM_WORDS if w in text]


def init_project(
    projects_root: str,
    title: str,
    platform: str = "both",
    source_video: str = "",
    account_persona: str = "",
) -> Dict[str, Any]:
    """Create a standardized 5-station project folder with starter templates and `project.json`."""
    root = Path(projects_root).resolve()
    root.mkdir(parents=True, exist_ok=True)
    day = dt.datetime.now().strftime("%Y%m%d")
    slug = f"{day}_{_slugify(title)}"
    proj_dir = root / slug
    proj_dir.mkdir(parents=True, exist_ok=True)

    for st in STAGES:
        (proj_dir / st["id"]).mkdir(exist_ok=True)

    stage_state: Dict[str, Any] = {}
    for st in STAGES:
        stage_state[st["id"]] = {
            "dept": st["dept"],
            "focus": st["focus"],
            "status": "pending",
            "errors": [],
            "warnings": [],
            "artifacts": [],
            "elapsed_ms": None,
            "updated_at": _now_iso(),
        }

    project = {
        "project_id": slug,
        "title": title,
        "platform": platform,  # "douyin" | "xiaohongshu" | "both"
        "account_persona": account_persona or "高效率 AI 工具实战派",
        "source_video": source_video,
        "created_at": _now_iso(),
        "updated_at": _now_iso(),
        "stages": stage_state,
        "diagnosis": None,
    }
    _write_json(proj_dir / "project.json", project)

    # Starter templates for fast handoff between orchestrator or subagents
    if not (proj_dir / "01_intel" / "intel.json").exists():
        _write_json(
            proj_dir / "01_intel" / "intel.json",
            {
                "reference_url": source_video,
                "viral_reason": "",
                "hook_pattern": "",
                "comment_pain_points": [],
                "target_audience": "",
            },
        )
    if not (proj_dir / "02_script" / "script.json").exists():
        _write_json(
            proj_dir / "02_script" / "script.json",
            {
                "hook_3s": "",
                "full_script": "",
                "top_banner": "",
                "highlight_keywords": [],
                "subtitles": [],
            },
        )
    if not (proj_dir / "03_audio" / "audio.json").exists():
        _write_json(
            proj_dir / "03_audio" / "audio.json",
            {
                "skip_audio": platform == "xiaohongshu",
                "voiceover_path": "",
                "bgm_path": "",
                "bgm_volume": 0.22,
                "douyin_native_sound_name": "",
            },
        )
    if not (proj_dir / "05_ops" / "publish.json").exists():
        _write_json(
            proj_dir / "05_ops" / "publish.json",
            {
                "titles": [],
                "cover_headline": "",
                "body": "",
                "tags": [],
                "pinned_comment": "",
                "draft_saved": False,
                "published_url": "",
            },
        )

    return {"project_dir": str(proj_dir), "project": project}


def check_stage(project_dir: str, stage_id: str) -> Dict[str, Any]:
    """Run automated quality gate for a single stage and persist result into `project.json`."""
    if stage_id not in STAGE_IDS:
        raise ValueError(f"Unknown stage '{stage_id}'. Valid stages: {STAGE_IDS}")

    pdir = Path(project_dir).resolve()
    proj_path = pdir / "project.json"
    proj = _read_json(proj_path)
    if not proj:
        raise FileNotFoundError(f"project.json not found in {pdir}")

    sdir = pdir / stage_id
    errors: List[str] = []
    warnings: List[str] = []
    artifacts: List[str] = []
    platform = str(proj.get("platform", "both"))

    if stage_id == "01_intel":
        bp = _read_json(sdir / "blueprint.json")
        intel = _read_json(sdir / "intel.json")
        if bp:
            artifacts.append(str(sdir / "blueprint.json"))
            if (sdir / "report.html").is_file():
                artifacts.append(str(sdir / "report.html"))
            if (bp.get("pacing", {}).get("shot_count") or 0) < 1:
                errors.append("拉片蓝图未检测到有效镜头 (shot_count < 1)")
        if intel:
            artifacts.append(str(sdir / "intel.json"))
            if not str(intel.get("viral_reason") or "").strip():
                warnings.append("intel.json 缺少爆火归因 (viral_reason)")
            if not (intel.get("comment_pain_points") or []):
                warnings.append("建议补充 1-3 条评论区痛点 (comment_pain_points)")
        if not bp and (not intel or not str(intel.get("viral_reason") or "").strip()):
            errors.append("缺少拉片 blueprint.json 或有效爆火归因 intel.json")

    elif stage_id == "02_script":
        script = _read_json(sdir / "script.json")
        if not script:
            errors.append("缺少 02_script/script.json")
        else:
            artifacts.append(str(sdir / "script.json"))
            hook = str(script.get("hook_3s") or "").strip()
            full_text = str(script.get("full_script") or "").strip()
            subs = script.get("subtitles") or []
            if not hook:
                errors.append("缺少前 3 秒黄金钩子 (hook_3s)")
            if not full_text and not subs:
                errors.append("逐字稿 full_script 和字幕分段 subtitles 不能同时为空")
            all_text = "\n".join([hook, full_text] + [str(x.get("text") or "") for x in subs])
            banned = find_banned_words(all_text)
            if banned:
                errors.append(f"文案触发平台高危违禁词：{', '.join(banned)}")
            long_lines: List[str] = []
            for idx, seg in enumerate(subs, start=1):
                for line in str(seg.get("text") or "").splitlines():
                    if len(line.strip()) > 16:
                        long_lines.append(f"#{idx}({len(line.strip())}字)")
            if long_lines:
                warnings.append(f"竖屏单行字幕超过 16 字易折行变丑：{', '.join(long_lines[:5])}")

    elif stage_id == "03_audio":
        aud = _read_json(sdir / "audio.json")
        if not aud:
            errors.append("缺少 03_audio/audio.json")
        else:
            artifacts.append(str(sdir / "audio.json"))
            if aud.get("skip_audio"):
                if platform == "douyin":
                    warnings.append("抖音项目设置了 skip_audio=true，请确认发布时挂载抖音原生热门原声")
            else:
                vo = str(aud.get("voiceover_path") or "").strip()
                bgm = str(aud.get("bgm_path") or "").strip()
                if not vo and not bgm:
                    errors.append("非纯图文项目需提供 voiceover_path 或 bgm_path（或显式 skip_audio=true）")
                for label, pstr in [("人声", vo), ("BGM", bgm)]:
                    if pstr:
                        fp = Path(pstr)
                        if not fp.is_file():
                            errors.append(f"{label}文件不存在：{pstr}")
                        else:
                            artifacts.append(str(fp))
                            try:
                                meta = probe_media(str(fp))
                                if not meta["has_audio"] or meta["duration_s"] <= 0.1:
                                    errors.append(f"{label}音轨异常或时长为 0：{pstr}")
                            except Exception as exc:
                                errors.append(f"{label}探测失败：{exc}")

    elif stage_id == "04_media":
        mp4s = sorted(sdir.glob("**/*.mp4"))
        drafts = sorted(sdir.glob("**/draft_content.json"))
        pngs = sorted(sdir.glob("**/*.png"))
        if not mp4s and not drafts and not pngs:
            errors.append("04_media/ 下尚无成片 MP4、剪映草稿 draft_content.json 或小红书 PNG 套图")

        for mp4 in mp4s:
            artifacts.append(str(mp4))
            try:
                meta = probe_media(str(mp4))
                if meta["duration_s"] <= 0.2:
                    errors.append(f"视频时长异常 ({meta['duration_s']}s)：{mp4.name}")
                if platform in ("douyin", "both") and meta["width"] > meta["height"]:
                    warnings.append(f"视频 {mp4.name} 为横屏 ({meta['width']}x{meta['height']})，抖音建议 9:16 竖屏")
            except Exception as exc:
                errors.append(f"视频文件损坏或无法探测 ({mp4.name})：{exc}")

        for dj in drafts:
            artifacts.append(str(dj))
            obj = _read_json(dj)
            if not obj or not isinstance(obj.get("tracks"), list) or len(obj["tracks"]) == 0:
                errors.append(f"剪映草稿无效或无轨道：{dj}")

        for png in pngs:
            artifacts.append(str(png))
            try:
                with png.open("rb") as fh:
                    hdr = fh.read(24)
                if len(hdr) >= 24 and hdr[:8] == b"\x89PNG\r\n\x1a\n" and hdr[12:16] == b"IHDR":
                    w, h = struct.unpack(">II", hdr[16:24])
                else:
                    from PIL import Image  # optional fallback
                    with Image.open(png) as im:
                        w, h = im.size
                ratio = w / max(h, 1)
                if abs(ratio - (CARD_WIDTH / CARD_HEIGHT)) > 0.04 and (w, h) != (1080, 1920):
                    warnings.append(f"图片 {png.name} 比例为 {w}x{h}，小红书建议 3:4 ({CARD_WIDTH}x{CARD_HEIGHT})")
            except Exception as exc:
                errors.append(f"图片损坏 ({png.name})：{exc}")

    elif stage_id == "05_ops":
        pub = _read_json(sdir / "publish.json")
        if not pub:
            errors.append("缺少 05_ops/publish.json")
        else:
            artifacts.append(str(sdir / "publish.json"))
            titles = [str(t).strip() for t in (pub.get("titles") or []) if str(t).strip()]
            body = str(pub.get("body") or "").strip()
            tags = [str(t).strip() for t in (pub.get("tags") or []) if str(t).strip()]
            cover_hl = str(pub.get("cover_headline") or "").strip()

            if not titles:
                errors.append("至少需要 1 个主标题（推荐提供 3 组 A/B 标题）")
            else:
                if platform in ("xiaohongshu", "both"):
                    over = [t for t in titles if len(t) > 20]
                    if over:
                        errors.append(f"小红书标题超过 20 字硬上限：{over[0]} ({len(over[0])}字)")
                if cover_hl and any(t == cover_hl for t in titles):
                    warnings.append("封面大字与标题完全重复，建议形成「封面情绪勾子 + 标题补充信息」互补")

            if not body:
                warnings.append("正文 body 为空，建议补充 3-5 行结构化要点与互动引导")
            if len(tags) < 3:
                warnings.append(f"话题标签仅 {len(tags)} 个，建议配置 4-8 个「大词+精准长尾词」")

            banned = find_banned_words("\n".join(titles + [body]))
            if banned:
                errors.append(f"运营标题/正文触发高危违禁词：{', '.join(banned)}")

    status = "failed" if errors else ("warn" if warnings else "pass")
    proj["stages"][stage_id].update(
        {
            "status": status,
            "errors": errors,
            "warnings": warnings,
            "artifacts": artifacts,
            "updated_at": _now_iso(),
        }
    )
    proj["updated_at"] = _now_iso()
    _write_json(proj_path, proj)
    return proj["stages"][stage_id]


def check_all_stages(project_dir: str) -> Dict[str, Any]:
    """Run quality gates across all 5 stages and return a concise health summary."""
    results: Dict[str, Any] = {}
    first_blocker: Optional[str] = None
    for sid in STAGE_IDS:
        res = check_stage(project_dir, sid)
        results[sid] = res
        if res["status"] == "failed" and first_blocker is None:
            first_blocker = sid
    return {
        "project_dir": str(Path(project_dir).resolve()),
        "ready_to_publish": first_blocker is None,
        "first_blocker": first_blocker,
        "stages": results,
    }


def run_stage(project_dir: str, stage_id: str) -> Dict[str, Any]:
    """Execute or re-run a single pipeline stage in isolation without disturbing other stages."""
    if stage_id not in STAGE_IDS:
        raise ValueError(f"Unknown stage '{stage_id}'")

    pdir = Path(project_dir).resolve()
    proj_path = pdir / "project.json"
    proj = _read_json(proj_path)
    if not proj:
        raise FileNotFoundError(f"project.json not found in {pdir}")

    t0 = time.perf_counter()
    outputs: Dict[str, Any] = {}
    sdir = pdir / stage_id

    if stage_id == "01_intel":
        intel = _read_json(sdir / "intel.json") or {}
        src = str(intel.get("reference_url") or proj.get("source_video") or "").strip()
        if src:
            outputs["blueprint"] = analyze_viral_video(src, str(sdir))

    elif stage_id == "04_media":
        xhs_spec = _read_json(sdir / "xhs_deck.json")
        if xhs_spec:
            outputs["xhs_slides"] = render_xhs_deck(xhs_spec, str(sdir / "xhs_slides"))

        jy_job = _read_json(sdir / "jianying_job.json")
        if jy_job:
            jy_job = dict(jy_job)
            jy_job.setdefault("drafts_root", str(sdir / "jianying_drafts"))
            outputs["jianying"] = build_jianying_draft(jy_job)

        rd_job = _read_json(sdir / "render_job.json")
        if rd_job:
            rd_job = dict(rd_job)
            rd_job.setdefault("output", str(sdir / "final_nvenc.mp4"))
            outputs["render"] = fast_render_video(rd_job)

    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    gate = check_stage(str(pdir), stage_id)
    proj = _read_json(proj_path) or proj
    proj["stages"][stage_id]["elapsed_ms"] = elapsed_ms
    _write_json(proj_path, proj)
    return {"stage": stage_id, "elapsed_ms": elapsed_ms, "outputs": outputs, "gate": gate}


def diagnose_metrics(project_dir: str, metrics: Dict[str, Any]) -> Dict[str, Any]:
    """Post-publish 24h traffic attribution: pinpoint exactly which department caused weak performance."""
    pdir = Path(project_dir).resolve()
    proj_path = pdir / "project.json"
    proj = _read_json(proj_path)
    if not proj:
        raise FileNotFoundError(f"project.json not found in {pdir}")

    platform = str(metrics.get("platform") or proj.get("platform") or "douyin").lower()
    impressions = int(metrics.get("impressions", 0))
    views = int(metrics.get("views", 0))
    ctr_pct = float(metrics.get("ctr_pct", (views / impressions * 100.0) if impressions > 0 else 0.0))
    ret_3s = float(metrics.get("retention_3s_pct", 0.0))
    comp_pct = float(metrics.get("completion_pct", 0.0))
    likes = int(metrics.get("likes", 0))
    saves = int(metrics.get("saves", 0))
    comments = int(metrics.get("comments", 0))
    eng_rate = ((likes + saves + comments) / max(views, 1)) * 100.0

    findings: List[Dict[str, Any]] = []

    if impressions > 0 and impressions < 300:
        findings.append(
            {
                "severity": "critical",
                "blame_stages": ["02_script", "05_ops"],
                "problem": f"初始曝光过低 ({impressions})，疑似限流/查重或冷启动标签不精准",
                "action": "排查违禁词与素材去重，更换 4-6 个精准长尾标签，检查是否非高峰时段发布",
            }
        )

    ctr_floor = 5.0 if "xiaohongshu" in platform or "xhs" in platform else 4.0
    if impressions >= 300 and ctr_pct < ctr_floor:
        findings.append(
            {
                "severity": "high",
                "blame_stages": ["04_media", "05_ops"],
                "problem": f"封面点击率偏低 ({ctr_pct:.1f}% < {ctr_floor:.0f}%)",
                "action": "正文先别大改！只重做 04_media 封面主视觉对比度 + 05_ops 换更有情绪/数字冲突的标题重发测试",
            }
        )

    if ("douyin" in platform or platform == "both") and ret_3s > 0 and ret_3s < 45.0:
        findings.append(
            {
                "severity": "high",
                "blame_stages": ["02_script", "04_media"],
                "problem": f"3 秒留存偏低 ({ret_3s:.1f}% < 45%)，开头滑走太快",
                "action": "砍掉 02_script 废话铺垫，第 1 秒直接抛反常识结论/痛点，并在 04_media 前 3 秒增加首帧画面冲击与切镜",
            }
        )

    if views >= 300 and eng_rate < 3.0:
        findings.append(
            {
                "severity": "medium",
                "blame_stages": ["02_script", "05_ops"],
                "problem": f"赞藏评互动率偏低 ({eng_rate:.1f}% < 3%)",
                "action": "提高 02_script 可收藏干货清单/反转密度，在 05_ops 置顶神评引导提问与收藏",
            }
        )

    verdict = "winner" if not findings and views >= 500 else ("needs_fix" if findings else "observing")
    diagnosis = {
        "evaluated_at": _now_iso(),
        "platform": platform,
        "verdict": verdict,
        "summary_metrics": {
            "impressions": impressions,
            "views": views,
            "ctr_pct": round(ctr_pct, 2),
            "retention_3s_pct": round(ret_3s, 2),
            "completion_pct": round(comp_pct, 2),
            "engagement_rate_pct": round(eng_rate, 2),
        },
        "findings": findings,
    }

    _write_json(pdir / "05_ops" / "metrics.json", {**metrics, "diagnosis": diagnosis})
    proj["diagnosis"] = diagnosis
    proj["updated_at"] = _now_iso()
    _write_json(proj_path, proj)
    return diagnosis

"""Unified CLI for Creator Studio (doctor / analyze / slice-slots / jianying / render / xhs / pipeline / dashboard)."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

# Support running directly as `python scripts/creator_studio/studio.py ...`
_SCRIPTS_ROOT = str(Path(__file__).resolve().parent.parent)
if _SCRIPTS_ROOT not in sys.path:
    sys.path.insert(0, _SCRIPTS_ROOT)

from creator_studio.dashboard import build_dashboard_html
from creator_studio.env_utils import doctor
from creator_studio.fast_render import fast_render_video
from creator_studio.jianying_builder import build_jianying_draft
from creator_studio.pipeline import (
    STAGE_IDS,
    check_all_stages,
    check_stage,
    diagnose_metrics,
    init_project,
    run_stage,
)
from creator_studio.viral_analyzer import analyze_viral_video, slice_clips_to_blueprint_slots
from creator_studio.xhs_cards import render_xhs_deck


def main() -> int:
    parser = argparse.ArgumentParser(description="ImmersiveDeck Creator Studio CLI")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sub.add_parser("doctor", help="Check FFmpeg NVENC, yt-dlp, pyJianYingDraft, Edge, and Jianying")

    p_an = sub.add_parser("analyze", help="Analyze viral video URL or file -> blueprint.json + HTML storyboard")
    p_an.add_argument("source", help="Video URL (Douyin/Bilibili/YouTube) or local video path")
    p_an.add_argument("-o", "--output", required=True, help="Output directory")
    p_an.add_argument("--threshold", type=float, default=0.28, help="Scene cut threshold (default 0.28)")

    p_sl = sub.add_parser("slice-slots", help="Slice replacement clips to exact blueprint slot durations")
    p_sl.add_argument("blueprint", help="Path to blueprint.json")
    p_sl.add_argument("-o", "--output", required=True, help="Output directory")
    p_sl.add_argument("clips", nargs="+", help="One or more replacement clip paths")

    p_jy = sub.add_parser("jianying", help="Path 1: Generate Jianying Pro draft JSON in <0.5s")
    p_jy.add_argument("job_json", help="Path to Jianying job JSON")

    p_rd = sub.add_parser("render", help="Path 2: Direct RTX NVENC FFmpeg render (no Jianying needed)")
    p_rd.add_argument("job_json", help="Path to fast-render job JSON")

    p_xhs = sub.add_parser("xhs", help="Path 2: Render Xiaohongshu 3:4 (1242x1660) PNG card deck")
    p_xhs.add_argument("deck_json", help="Path to deck spec JSON")
    p_xhs.add_argument("-o", "--output", required=True, help="Output directory")

    # === 5-Stage Collaboration Pipeline & Fault-Localization Commands ===
    p_init = sub.add_parser("init-project", help="Initialize a 5-stage project folder (01_intel .. 05_ops)")
    p_init.add_argument("title", help="Project title / topic")
    p_init.add_argument("--root", default="./creator_projects", help="Projects root directory")
    p_init.add_argument("--platform", choices=["douyin", "xiaohongshu", "both"], default="both")
    p_init.add_argument("--source", default="", help="Optional viral reference video URL or file")
    p_init.add_argument("--persona", default="", help="Account persona description")

    p_chk = sub.add_parser("check", help="Run automated quality gates across all 5 stages or one stage")
    p_chk.add_argument("project_dir", help="Path to project directory")
    p_chk.add_argument("--stage", choices=STAGE_IDS, default=None, help="Check only a single stage")

    p_run = sub.add_parser("run-stage", help="Execute / re-run a single pipeline stage in isolation")
    p_run.add_argument("project_dir", help="Path to project directory")
    p_run.add_argument("--stage", choices=STAGE_IDS, required=True, help="Stage to execute/rerun")

    p_diag = sub.add_parser("diagnose", help="Post-publish 24h traffic attribution -> blame exact stage")
    p_diag.add_argument("project_dir", help="Path to project directory")
    p_diag.add_argument("metrics_json", help="Path to JSON file containing impressions/views/ctr/retention/etc.")

    p_dash = sub.add_parser("dashboard", help="Build visual 5-department fault-localization HTML dashboard")
    p_dash.add_argument("--root", default="./creator_projects", help="Projects root directory")
    p_dash.add_argument("-o", "--output", default=None, help="Output HTML path (defaults to <root>/dashboard.html)")

    args = parser.parse_args()

    if args.cmd == "doctor":
        print(json.dumps(doctor(), ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "analyze":
        res = analyze_viral_video(args.source, args.output, scene_threshold=args.threshold)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "slice-slots":
        res = slice_clips_to_blueprint_slots(args.blueprint, args.clips, args.output)
        print(json.dumps({"slots": res}, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "jianying":
        job = json.loads(Path(args.job_json).read_text(encoding="utf-8"))
        res = build_jianying_draft(job)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "render":
        job = json.loads(Path(args.job_json).read_text(encoding="utf-8"))
        res = fast_render_video(job)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "xhs":
        spec = json.loads(Path(args.deck_json).read_text(encoding="utf-8"))
        slides = render_xhs_deck(spec, args.output)
        print(json.dumps({"slides": slides}, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "init-project":
        res = init_project(
            args.root,
            args.title,
            platform=args.platform,
            source_video=args.source,
            account_persona=args.persona,
        )
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "check":
        res = check_stage(args.project_dir, args.stage) if args.stage else check_all_stages(args.project_dir)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "run-stage":
        res = run_stage(args.project_dir, args.stage)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "diagnose":
        metrics = json.loads(Path(args.metrics_json).read_text(encoding="utf-8"))
        res = diagnose_metrics(args.project_dir, metrics)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "dashboard":
        out_html = args.output or str(Path(args.root).resolve() / "dashboard.html")
        path = build_dashboard_html(args.root, out_html)
        print(json.dumps({"dashboard_html": path}, ensure_ascii=False, indent=2))
        return 0

    return 1


if __name__ == "__main__":
    raise SystemExit(main())

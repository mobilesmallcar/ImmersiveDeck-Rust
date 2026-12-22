"""Path 1: Sub-second Jianying Pro draft generator powered by pyJianYingDraft (no GUI clicking).

Writes complete multi-track `draft_content.json` directly to Jianying Pro's Drafts directory
(or a custom output directory if Jianying Pro isn't installed yet).
"""

from __future__ import annotations

import json
import time
from pathlib import Path
from typing import Any, Dict, List, Optional

from .env_utils import find_jianying_drafts_dir, probe_media


def _resolve_drafts_root(explicit_root: Optional[str]) -> Path:
    if explicit_root:
        root = Path(explicit_root).resolve()
        root.mkdir(parents=True, exist_ok=True)
        return root
    detected = find_jianying_drafts_dir()
    if detected:
        return Path(detected)
    fallback = Path.cwd() / "jianying_drafts_out"
    fallback.mkdir(parents=True, exist_ok=True)
    return fallback


def build_jianying_draft(job: Dict[str, Any]) -> Dict[str, Any]:
    """Generate a ready-to-open Jianying Pro multi-track draft in < 0.5s.

    job schema:
      draft_name: str
      drafts_root: optional str (defaults to auto-detected JianyingPro Drafts dir)
      width: int (default 1080)
      height: int (default 1920)
      fps: int (default 30)
      blueprint_path: optional str (if provided with `replacement_clips`, maps clips to exact blueprint shot durations)
      replacement_clips: optional list[str]
      clips: optional list[{path, duration_s?, source_start_s?, volume?, zoom_in?: bool}]
      voiceover: optional str (audio path)
      bgm: optional str (audio path)
      bgm_volume: float (default 0.25)
      srt_path: optional str
      subtitles: optional list[{start, end, text}]
    """
    t0 = time.perf_counter()
    try:
        import pyJianYingDraft as draft
    except ImportError as exc:
        raise RuntimeError(
            "未安装可选剪映草稿库 pyJianYingDraft，请运行: python -m pip install pyJianYingDraft"
        ) from exc
    draft_name = str(job.get("draft_name") or f"AutoDraft_{int(time.time())}").strip()
    drafts_root = _resolve_drafts_root(job.get("drafts_root"))
    width = int(job.get("width", 1080))
    height = int(job.get("height", 1920))
    fps = int(job.get("fps", 30))

    # Build clip sequence either from explicit `clips` or from `blueprint_path` + `replacement_clips`
    clips: List[Dict[str, Any]] = list(job.get("clips") or [])
    if not clips and job.get("blueprint_path") and job.get("replacement_clips"):
        bp = json.loads(Path(job["blueprint_path"]).read_text(encoding="utf-8"))
        repl = [str(Path(p).resolve()) for p in job["replacement_clips"]]
        for idx, shot in enumerate(bp.get("shots") or []):
            clips.append(
                {
                    "path": repl[idx % len(repl)],
                    "duration_s": float(shot["duration_s"]),
                    "source_start_s": 0.0,
                    "volume": 0.0 if job.get("voiceover") else 1.0,
                    "zoom_in": (idx % 2 == 0),
                }
            )
    if not clips:
        raise ValueError("Job must provide 'clips' or ('blueprint_path' + 'replacement_clips').")

    folder = draft.DraftFolder(str(drafts_root))
    script = folder.create_draft(
        draft_name,
        width=width,
        height=height,
        fps=fps,
        allow_replace=True,
    )

    v_track = script.append_track(draft.TrackSpec(draft.TrackType.video, name="main_video"))
    cursor = 0.0

    for item in clips:
        media_path = str(Path(item["path"]).resolve())
        mat = draft.VideoMaterial(media_path)
        mat_dur_s = mat.duration / float(draft.SEC)
        src_start = max(0.0, float(item.get("source_start_s", 0.0)))
        req_dur = float(item["duration_s"]) if item.get("duration_s") else max(0.3, mat_dur_s - src_start)
        # Clamp to available source duration for video files; images can span arbitrary duration
        is_image = Path(media_path).suffix.lower() in {".png", ".jpg", ".jpeg", ".webp", ".bmp"}
        if not is_image:
            avail = max(0.1, mat_dur_s - src_start)
            dur = min(req_dur, avail)
        else:
            dur = req_dur

        vol = float(item.get("volume", 1.0))
        seg = draft.VideoSegment(
            mat,
            draft.trange_seconds(cursor, duration=dur),
            source_timerange=draft.trange_seconds(src_start, duration=dur) if not is_image else None,
            volume=vol,
        )
        if item.get("zoom_in") and dur >= 0.4:
            seg.add_keyframe(draft.KeyframeProperty.uniform_scale, 0, 1.0)
            seg.add_keyframe(draft.KeyframeProperty.uniform_scale, int(dur * draft.SEC), 1.08)

        script.add_segment(seg, v_track)
        cursor += dur

    total_dur = max(cursor, 0.5)

    # Voiceover audio track
    voiceover = job.get("voiceover")
    if voiceover and Path(voiceover).is_file():
        vo_track = script.append_track(draft.TrackSpec(draft.TrackType.audio, name="voiceover"))
        vo_mat = draft.AudioMaterial(str(Path(voiceover).resolve()))
        vo_dur = min(vo_mat.duration / float(draft.SEC), total_dur)
        vo_seg = draft.AudioSegment(
            vo_mat,
            draft.trange_seconds(0.0, duration=vo_dur),
            source_timerange=draft.trange_seconds(0.0, duration=vo_dur),
            volume=float(job.get("voiceover_volume", 1.0)),
        )
        script.add_segment(vo_seg, vo_track)

    # BGM audio track
    bgm = job.get("bgm")
    if bgm and Path(bgm).is_file():
        bgm_track = script.append_track(draft.TrackSpec(draft.TrackType.audio, name="bgm"))
        bgm_mat = draft.AudioMaterial(str(Path(bgm).resolve()))
        bgm_dur_s = bgm_mat.duration / float(draft.SEC)
        bgm_cursor = 0.0
        bgm_vol = float(job.get("bgm_volume", 0.25))
        while bgm_cursor < total_dur - 0.05:
            chunk = min(bgm_dur_s, total_dur - bgm_cursor)
            if chunk < 0.05:
                break
            bgm_seg = draft.AudioSegment(
                bgm_mat,
                draft.trange_seconds(bgm_cursor, duration=chunk),
                source_timerange=draft.trange_seconds(0.0, duration=chunk),
                volume=bgm_vol,
            )
            script.add_segment(bgm_seg, bgm_track)
            bgm_cursor += chunk

    # Subtitles: either SRT file or inline subtitle segments
    srt_path = job.get("srt_path")
    subtitles = job.get("subtitles") or []
    caption_style = draft.TextStyle(
        size=9.0,
        bold=True,
        color=(1.0, 1.0, 1.0),
        align=1,
        auto_wrapping=True,
        max_line_width=0.84,
    )
    caption_clip = draft.ClipSettings(transform_y=-0.62)
    caption_border = draft.TextBorder(color=(0.05, 0.05, 0.08), width=40.0)

    if srt_path and Path(srt_path).is_file():
        script.import_srt(
            str(Path(srt_path).resolve()),
            track_name="captions",
            text_style=caption_style,
            clip_settings=caption_clip,
        )
    elif subtitles:
        t_track = script.append_track(draft.TrackSpec(draft.TrackType.text, name="captions"))
        for sub in subtitles:
            st = max(0.0, float(sub.get("start", 0.0)))
            ed = float(sub.get("end", st + 1.0))
            txt = str(sub.get("text") or "").strip()
            if not txt or ed <= st:
                continue
            t_seg = draft.TextSegment(
                txt,
                draft.trange_seconds(st, end=ed),
                style=caption_style,
                clip_settings=caption_clip,
                border=caption_border,
            )
            script.add_segment(t_seg, t_track)

    script.save()
    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    draft_dir = drafts_root / draft_name
    return {
        "draft_name": draft_name,
        "draft_dir": str(draft_dir),
        "draft_content_json": str(draft_dir / "draft_content.json"),
        "clip_count": len(clips),
        "total_duration_s": round(total_dur, 3),
        "elapsed_ms": elapsed_ms,
        "jianying_installed": find_jianying_drafts_dir() is not None,
    }

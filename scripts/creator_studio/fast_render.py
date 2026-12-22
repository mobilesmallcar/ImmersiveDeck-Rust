"""Path 2: Direct RTX NVENC hardware-accelerated short-video render engine (no Jianying GUI needed).

Supports:
- Automatic silence/breath removal via auto-editor (optional)
- 9:16 vertical smart framing (center crop or blurred pillarbox)
- High-readability ASS viral subtitles with bold outline + keyword highlight
- BGM mixing with automatic voice-ducking (sidechaincompress)
- Automatic RTX NVENC (h264_nvenc) with libx264 fallback
"""

from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional

from .env_utils import CREATE_NO_WINDOW, find_ffmpeg_binary, has_nvenc_support, probe_media


def _ass_timestamp(sec: float) -> str:
    sec = max(0.0, sec)
    h = int(sec // 3600)
    m = int((sec % 3600) // 60)
    s = sec % 60
    return f"{h}:{m:02d}:{s:05.2f}"


def _escape_ass(text: str) -> str:
    return text.replace("\\", r"\\").replace("{", r"\{").replace("}", r"\}").replace("\n", r"\N")


def write_viral_ass_subtitles(
    segments: List[Dict[str, Any]],
    out_ass_path: str,
    width: int = 1080,
    height: int = 1920,
    highlight_keywords: Optional[List[str]] = None,
    margin_v: int = 450,
    top_banner: Optional[str] = None,
    duration_s: float = 0.0,
) -> str:
    """Write a Douyin/XHS safe-zone ASS subtitle file with optional persistent top hook banner."""
    keywords = [k for k in (highlight_keywords or []) if k]
    header = f"""[Script Info]
ScriptType: v4.00+
PlayResX: {width}
PlayResY: {height}
WrapStyle: 1
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Microsoft YaHei UI,72,&H00FFFFFF,&H0000FFFF,&H00101018,&H80000000,-1,0,0,0,100,100,2,0,1,6,2,2,88,148,{margin_v},1
Style: TopBanner,Microsoft YaHei UI,78,&H0038E8FF,&H00FFFFFF,&H0012121A,&H90000000,-1,0,0,0,100,100,3,0,1,7,3,8,80,80,190,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
    lines = [header]
    max_end = max([duration_s] + [float(s.get("end", 0.0)) for s in segments] + [1.0])
    if top_banner and top_banner.strip():
        banner_txt = _escape_ass(top_banner.strip())
        lines.append(f"Dialogue: 1,0:00:00.00,{_ass_timestamp(max_end)},TopBanner,,0,0,0,,{banner_txt}\n")
    for seg in segments:
        start = _ass_timestamp(float(seg.get("start", 0.0)))
        end = _ass_timestamp(float(seg.get("end", 0.0)))
        text = _escape_ass(str(seg.get("text") or "").strip())
        if not text:
            continue
        for kw in keywords:
            ek = _escape_ass(kw)
            text = text.replace(ek, r"{\c&H0038E8FF&\b1}" + ek + r"{\c&H00FFFFFF&\b1}")
        lines.append(f"Dialogue: 0,{start},{end},Default,,0,0,0,,{text}\n")

    Path(out_ass_path).write_text("".join(lines), encoding="utf-8")
    return str(out_ass_path)


def trim_silences_auto_editor(input_video: str, output_video: str, margin: str = "0.15s") -> str:
    """Use auto-editor to strip dead air and breaths from talking-head videos."""
    ae = shutil.which("auto-editor")
    if not ae:
        raise RuntimeError("auto-editor CLI not installed.")
    cmd = [ae, str(input_video), "--margin", margin, "--no-open", "-o", str(output_video)]
    proc = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=300,
        creationflags=CREATE_NO_WINDOW,
    )
    if proc.returncode != 0 or not Path(output_video).is_file():
        raise RuntimeError(f"auto-editor failed: {proc.stderr or proc.stdout}")
    return output_video


def _ffmpeg_filter_path(path_str: str) -> str:
    """Escape Windows path for FFmpeg libass filter syntax."""
    norm = str(Path(path_str).resolve()).replace("\\", "/")
    return norm.replace(":", r"\:").replace("'", r"\'")


def fast_render_video(job: Dict[str, Any]) -> Dict[str, Any]:
    """Render a vertical/horizontal short video directly via FFmpeg (NVENC accelerated).

    job schema:
      input: str (path to source video)
      output: str (target mp4 path)
      width: int (default 1080)
      height: int (default 1920)
      fps: int (default 30)
      framing: "crop" | "blur" (default "crop")
      trim_silence: bool (default False)
      bgm: optional str (path to background music)
      bgm_volume: float (default 0.22)
      subtitles: optional list[{start, end, text}]
      highlight_keywords: optional list[str]
    """
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("FFmpeg not found. Install FFmpeg first.")

    src = str(Path(job["input"]).resolve())
    out = str(Path(job["output"]).resolve())
    Path(out).parent.mkdir(parents=True, exist_ok=True)

    width = int(job.get("width", 1080))
    height = int(job.get("height", 1920))
    fps = int(job.get("fps", 30))
    framing = str(job.get("framing", "crop"))
    bgm = job.get("bgm")
    bgm_vol = float(job.get("bgm_volume", 0.22))
    subtitles = job.get("subtitles") or []
    keywords = job.get("highlight_keywords") or []
    margin_v = int(job.get("subtitle_margin_v", 450 if height >= width else 96))
    top_banner = job.get("top_banner")

    use_nvenc = bool(job.get("use_nvenc", True)) and has_nvenc_support(ffmpeg)

    with tempfile.TemporaryDirectory(prefix="fast_render_") as tmp:
        tmp_dir = Path(tmp)
        working_src = src
        if job.get("trim_silence"):
            trimmed = str(tmp_dir / "trimmed.mp4")
            working_src = trim_silences_auto_editor(src, trimmed, margin=str(job.get("silence_margin", "0.15s")))

        meta = probe_media(working_src)
        ass_path = None
        if subtitles or top_banner:
            ass_path = write_viral_ass_subtitles(
                subtitles,
                str(tmp_dir / "captions.ass"),
                width=width,
                height=height,
                highlight_keywords=keywords,
                margin_v=margin_v,
                top_banner=top_banner,
                duration_s=meta["duration_s"],
            )

        if framing == "blur":
            v_chain = (
                f"[0:v]split=2[bg][fg];"
                f"[bg]scale={width}:{height}:force_original_aspect_ratio=increase,"
                f"crop={width}:{height},setsar=1,boxblur=24:10[bgb];"
                f"[fg]scale={width}:{height}:force_original_aspect_ratio=decrease,setsar=1[fgs];"
                f"[bgb][fgs]overlay=(W-w)/2:(H-h)/2,fps={fps},format=yuv420p"
            )
        else:
            v_chain = (
                f"[0:v]scale={width}:{height}:force_original_aspect_ratio=increase,"
                f"crop={width}:{height},setsar=1,fps={fps},format=yuv420p"
            )

        if ass_path:
            v_chain += f",ass='{_ffmpeg_filter_path(ass_path)}'"
        v_chain += "[vout]"

        cmd = [ffmpeg, "-y", "-hide_banner", "-loglevel", "error", "-i", working_src]
        filter_parts = [v_chain]
        audio_map = []

        if bgm and Path(bgm).is_file():
            cmd.extend(["-stream_loop", "-1", "-i", str(Path(bgm).resolve())])
            if meta["has_audio"]:
                filter_parts.append(
                    f"[1:a]volume={bgm_vol:.3f}[bgma];"
                    f"[bgma][0:a]sidechaincompress=threshold=0.04:ratio=6:attack=20:release=260[ducked];"
                    f"[0:a][ducked]amix=inputs=2:duration=first:dropout_transition=2[aout]"
                )
            else:
                filter_parts.append(f"[1:a]volume={bgm_vol:.3f},atrim=0:{meta['duration_s']:.3f}[aout]")
            audio_map = ["-map", "[aout]", "-c:a", "aac", "-b:a", "192k"]
        elif meta["has_audio"]:
            audio_map = ["-map", "0:a", "-c:a", "aac", "-b:a", "192k"]

        cmd.extend(["-filter_complex", ";".join(filter_parts), "-map", "[vout]"])
        cmd.extend(audio_map)

        if use_nvenc:
            cmd.extend(["-c:v", "h264_nvenc", "-preset", "p4", "-cq", "21", "-movflags", "+faststart", out])
        else:
            cmd.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-movflags", "+faststart", out])

        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=600,
            creationflags=CREATE_NO_WINDOW,
        )
        if proc.returncode != 0 or not Path(out).is_file():
            raise RuntimeError(f"FFmpeg render failed: {proc.stderr or proc.stdout}")

    out_meta = probe_media(out)
    return {
        "output": out,
        "encoder": "h264_nvenc" if use_nvenc else "libx264",
        "width": out_meta["width"],
        "height": out_meta["height"],
        "duration_s": out_meta["duration_s"],
        "size_bytes": out_meta["size_bytes"],
    }

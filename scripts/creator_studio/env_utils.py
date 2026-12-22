"""Environment discovery & diagnostics for Creator Studio (FFmpeg/NVENC, yt-dlp, Edge, Jianying)."""

from __future__ import annotations

import glob
import json
import os
import shutil
import subprocess
from pathlib import Path
from typing import Any, Dict, Optional

CREATE_NO_WINDOW = 0x08000000 if os.name == "nt" else 0


def _run_quiet(cmd: list[str], timeout: int = 12) -> tuple[int, str, str]:
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            creationflags=CREATE_NO_WINDOW,
        )
        return proc.returncode, proc.stdout.strip(), proc.stderr.strip()
    except Exception as exc:
        return -1, "", str(exc)


def find_ffmpeg_binary(name: str = "ffmpeg") -> Optional[str]:
    """Locate ffmpeg or ffprobe on PATH or in WinGet / common Windows install locations."""
    found = shutil.which(name)
    if found:
        return found

    exe = f"{name}.exe" if os.name == "nt" and not name.endswith(".exe") else name
    local_app = os.environ.get("LOCALAPPDATA", "")
    user_profile = os.environ.get("USERPROFILE", "")
    candidates = [
        os.path.join(local_app, "Microsoft", "WinGet", "Links", exe),
        os.path.join(local_app, "Microsoft", "WinGet", "Packages", "Gyan.FFmpeg*", "**", "bin", exe),
        os.path.join("C:\\ffmpeg\\bin", exe),
        os.path.join("C:\\Program Files\\ffmpeg\\bin", exe),
        os.path.join(user_profile, "scoop", "shims", exe),
    ]
    for pattern in candidates:
        if "*" in pattern:
            matches = glob.glob(pattern, recursive=True)
            for m in matches:
                if os.path.isfile(m):
                    return m
        elif os.path.isfile(pattern):
            return pattern
    return None


def find_edge_binary() -> Optional[str]:
    for cand in [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ]:
        if os.path.isfile(cand):
            return cand
    return shutil.which("msedge") or shutil.which("chrome")


def find_jianying_drafts_dir() -> Optional[str]:
    local_app = os.environ.get("LOCALAPPDATA", "")
    candidates = [
        os.path.join(local_app, "JianyingPro", "User Data", "Projects", "com.lveditor.draft"),
        os.path.join(local_app, "CapCut", "User Data", "Projects", "com.lveditor.draft"),
    ]
    for path in candidates:
        if os.path.isdir(path):
            return path
    return None


def has_nvenc_support(ffmpeg_bin: Optional[str] = None) -> bool:
    ffmpeg = ffmpeg_bin or find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        return False
    code, out, _ = _run_quiet([ffmpeg, "-hide_banner", "-encoders"])
    if code != 0 or "h264_nvenc" not in out:
        return False
    # Probe actual GPU hardware init with a 1-frame null encode
    code2, _, _ = _run_quiet(
        [
            ffmpeg,
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=256x256:d=0.1",
            "-frames:v",
            "1",
            "-c:v",
            "h264_nvenc",
            "-f",
            "null",
            "-",
        ],
        timeout=15,
    )
    return code2 == 0


def probe_media(media_path: str, ffprobe_bin: Optional[str] = None) -> Dict[str, Any]:
    ffprobe = ffprobe_bin or find_ffmpeg_binary("ffprobe")
    if not ffprobe:
        raise RuntimeError("ffprobe not found. Please install FFmpeg first.")
    code, out, err = _run_quiet(
        [
            ffprobe,
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            str(media_path),
        ],
        timeout=20,
    )
    if code != 0:
        raise RuntimeError(f"ffprobe failed on {media_path}: {err}")
    data = json.loads(out)
    v_stream = next((s for s in data.get("streams", []) if s.get("codec_type") == "video"), None)
    a_stream = next((s for s in data.get("streams", []) if s.get("codec_type") == "audio"), None)
    duration = float(data.get("format", {}).get("duration") or 0.0)
    fps = 30.0
    if v_stream:
        raw_fps = v_stream.get("avg_frame_rate") or v_stream.get("r_frame_rate") or "30/1"
        try:
            num, den = raw_fps.split("/")
            fps = round(float(num) / max(float(den), 1.0), 3)
        except Exception:
            fps = 30.0
    return {
        "path": str(Path(media_path).resolve()),
        "duration_s": round(duration, 3),
        "size_bytes": int(data.get("format", {}).get("size") or 0),
        "width": int(v_stream.get("width", 0)) if v_stream else 0,
        "height": int(v_stream.get("height", 0)) if v_stream else 0,
        "fps": fps,
        "has_audio": a_stream is not None,
        "video_codec": v_stream.get("codec_name", "") if v_stream else "",
        "audio_codec": a_stream.get("codec_name", "") if a_stream else "",
    }


def check_module(name: str) -> bool:
    try:
        __import__(name)
        return True
    except Exception:
        return False


def doctor() -> Dict[str, Any]:
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    ffprobe = find_ffmpeg_binary("ffprobe")
    edge = find_edge_binary()
    jianying_dir = find_jianying_drafts_dir()
    nvenc = has_nvenc_support(ffmpeg) if ffmpeg else False
    return {
        "ffmpeg": ffmpeg,
        "ffprobe": ffprobe,
        "nvenc_h264": nvenc,
        "edge_headless": edge,
        "jianying_drafts_dir": jianying_dir,
        "python_packages": {
            "yt_dlp": check_module("yt_dlp"),
            "pyJianYingDraft": check_module("pyJianYingDraft"),
            "scenedetect": check_module("scenedetect"),
            "PIL": check_module("PIL"),
            "auto_editor_cli": bool(shutil.which("auto-editor")),
        },
    }

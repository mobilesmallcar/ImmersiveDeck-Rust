"""Viral video deconstructor: shot segmentation, beat-peak detection, keyframes, blueprint & HTML storyboard."""

from __future__ import annotations

import html
import json
import math
import re
import struct
import subprocess
import wave
from pathlib import Path
from typing import Any, Dict, List, Optional

from .env_utils import CREATE_NO_WINDOW, find_ffmpeg_binary, probe_media


def download_video_if_url(source: str, work_dir: Path) -> tuple[str, Dict[str, Any]]:
    """If `source` is an HTTP(S) URL, download best MP4 via yt-dlp; otherwise return local path."""
    if not re.match(r"^https?://", source.strip(), re.IGNORECASE):
        local = Path(source).resolve()
        if not local.is_file():
            raise FileNotFoundError(f"Video file not found: {source}")
        return str(local), {"source_type": "local", "title": local.stem, "url": ""}

    import yt_dlp  # type: ignore

    dl_dir = work_dir / "source"
    dl_dir.mkdir(parents=True, exist_ok=True)
    out_tpl = str(dl_dir / "source_video.%(ext)s")
    opts = {
        "outtmpl": out_tpl,
        "format": "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/b",
        "merge_output_format": "mp4",
        "quiet": True,
        "no_warnings": True,
        "noplaylist": True,
    }
    with yt_dlp.YoutubeDL(opts) as ydl:
        info = ydl.extract_info(source.strip(), download=True)
        filename = ydl.prepare_filename(info)
        mp4_cand = Path(filename).with_suffix(".mp4")
        final_file = str(mp4_cand if mp4_cand.is_file() else Path(filename))

    meta = {
        "source_type": "url",
        "url": source.strip(),
        "title": info.get("title") or "",
        "uploader": info.get("uploader") or "",
        "like_count": info.get("like_count"),
        "comment_count": info.get("comment_count"),
        "view_count": info.get("view_count"),
        "description": (info.get("description") or "")[:600],
    }
    return final_file, meta


def detect_shots_ffmpeg(video_path: str, duration_s: float, threshold: float = 0.28) -> List[Dict[str, float]]:
    """Fast, zero-OpenCV shot boundary detector using FFmpeg scene change score."""
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("FFmpeg not found.")

    cmd = [
        ffmpeg,
        "-hide_banner",
        "-i",
        str(video_path),
        "-vf",
        f"select='gt(scene,{threshold})',showinfo",
        "-f",
        "null",
        "-",
    ]
    proc = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=180,
        creationflags=CREATE_NO_WINDOW,
    )
    cuts = [0.0]
    for line in proc.stderr.splitlines():
        m = re.search(r"pts_time:([0-9]+\.?[0-9]*)", line)
        if m:
            t = round(float(m.group(1)), 3)
            if t - cuts[-1] >= 0.35 and (duration_s - t) >= 0.25:
                cuts.append(t)
    if duration_s > cuts[-1]:
        cuts.append(round(duration_s, 3))

    shots: List[Dict[str, float]] = []
    for i in range(len(cuts) - 1):
        st = cuts[i]
        ed = cuts[i + 1]
        if ed - st < 0.15:
            continue
        shots.append(
            {
                "index": i + 1,
                "start_s": round(st, 3),
                "end_s": round(ed, 3),
                "duration_s": round(ed - st, 3),
            }
        )
    if not shots and duration_s > 0:
        shots.append({"index": 1, "start_s": 0.0, "end_s": round(duration_s, 3), "duration_s": round(duration_s, 3)})
    return shots


def detect_audio_beats_and_silences(video_path: str, work_dir: Path) -> Dict[str, Any]:
    """Extract 16kHz mono WAV and compute RMS beat-peak timestamps + silence intervals in pure Python."""
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        return {"beat_peaks_s": [], "silences": [], "wav_path": None}

    wav_path = work_dir / "audio_16k.wav"
    proc = subprocess.run(
        [
            ffmpeg,
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            str(video_path),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-acodec",
            "pcm_s16le",
            str(wav_path),
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=90,
        creationflags=CREATE_NO_WINDOW,
    )
    if proc.returncode != 0 or not wav_path.is_file():
        return {"beat_peaks_s": [], "silences": [], "wav_path": None}

    # Compute 50ms window RMS energy for onset/beat peak detection
    win_ms = 50
    energies: List[float] = []
    with wave.open(str(wav_path), "rb") as wf:
        sr = wf.getframerate()
        win_frames = max(1, int(sr * win_ms / 1000))
        while True:
            raw = wf.readframes(win_frames)
            if not raw:
                break
            count = len(raw) // 2
            if count == 0:
                break
            samples = struct.unpack(f"<{count}h", raw)
            rms = math.sqrt(sum(s * s for s in samples) / count) / 32768.0
            energies.append(rms)

    beat_peaks: List[float] = []
    if len(energies) >= 5:
        avg_e = sum(energies) / len(energies)
        # Onset flux: sudden energy rise above local average (captures rising edge of drum/beat hits)
        last_peak_t = -1.0
        for i in range(1, len(energies)):
            cur = energies[i]
            prev = energies[i - 1]
            t = round(i * (win_ms / 1000.0), 3)
            if cur > max(avg_e * 1.30, 0.04) and cur >= max(prev * 1.30, prev + 0.03) and (t - last_peak_t) >= 0.30:
                beat_peaks.append(t)
                last_peak_t = t

    # Detect silence ranges via ffmpeg silencedetect
    s_proc = subprocess.run(
        [
            ffmpeg,
            "-hide_banner",
            "-i",
            str(wav_path),
            "-af",
            "silencedetect=noise=-34dB:d=0.35",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=60,
        creationflags=CREATE_NO_WINDOW,
    )
    silences: List[Dict[str, float]] = []
    cur_start: Optional[float] = None
    for line in s_proc.stderr.splitlines():
        ms = re.search(r"silence_start:\s*([0-9]+\.?[0-9]*)", line)
        if ms:
            cur_start = round(float(ms.group(1)), 3)
        me = re.search(r"silence_end:\s*([0-9]+\.?[0-9]*)", line)
        if me and cur_start is not None:
            ed = round(float(me.group(1)), 3)
            silences.append({"start_s": cur_start, "end_s": ed, "duration_s": round(ed - cur_start, 3)})
            cur_start = None

    return {
        "beat_peaks_s": beat_peaks[:120],
        "silences": silences,
        "wav_path": str(wav_path),
    }


def extract_shot_keyframes(video_path: str, shots: List[Dict[str, Any]], frames_dir: Path) -> None:
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        return
    frames_dir.mkdir(parents=True, exist_ok=True)
    for shot in shots:
        mid_t = round(shot["start_s"] + min(0.25, shot["duration_s"] * 0.35), 3)
        jpg = frames_dir / f"shot_{shot['index']:02d}.jpg"
        proc = subprocess.run(
            [
                ffmpeg,
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-ss",
                f"{mid_t:.3f}",
                "-i",
                str(video_path),
                "-frames:v",
                "1",
                "-q:v",
                "3",
                str(jpg),
            ],
            capture_output=True,
            timeout=25,
            creationflags=CREATE_NO_WINDOW,
        )
        if proc.returncode == 0 and jpg.is_file():
            shot["keyframe"] = str(jpg)


def write_storyboard_html(blueprint: Dict[str, Any], out_html: Path) -> str:
    shots = blueprint.get("shots") or []
    pacing = blueprint.get("pacing") or {}
    meta = blueprint.get("video") or {}
    cards = []
    for s in shots:
        img_tag = ""
        if s.get("keyframe") and Path(s["keyframe"]).is_file():
            img_tag = f'<img src="{Path(s["keyframe"]).as_uri()}" alt="shot {s["index"]}" />'
        cards.append(
            f"""
            <div class="shot">
              <div class="thumb">{img_tag}<span class="badge">#{s['index']:02d} · {s['duration_s']:.2f}s</span></div>
              <div class="meta">
                <div><b>{s['start_s']:.2f}s → {s['end_s']:.2f}s</b></div>
                <div class="slot-hint">复刻槽位：建议替换为 {s['duration_s']:.2f}s 画面</div>
              </div>
            </div>
            """
        )

    beats_preview = ", ".join(f"{b:.2f}s" for b in (blueprint.get("beat_peaks_s") or [])[:24]) or "未检测到强鼓点"
    doc = f"""<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<title>爆款分镜拉片报告</title>
<style>
  body {{ margin:0; padding:28px; background:#0b0f1a; color:#eef4ff; font-family:"Microsoft YaHei UI",sans-serif; }}
  .head {{ display:flex; flex-wrap:wrap; gap:14px; align-items:center; justify-content:space-between; margin-bottom:22px; }}
  .pills {{ display:flex; flex-wrap:wrap; gap:10px; }}
  .pill {{ padding:8px 14px; border-radius:999px; background:rgba(255,255,255,0.08); border:1px solid rgba(255,255,255,0.14); font-size:13px; }}
  .beats {{ margin-bottom:22px; padding:14px 18px; border-radius:14px; background:rgba(34,211,238,0.09); border:1px solid rgba(34,211,238,0.28); font-size:13px; line-height:1.6; }}
  .grid {{ display:grid; grid-template-columns:repeat(auto-fill, minmax(230px, 1fr)); gap:16px; }}
  .shot {{ border-radius:16px; overflow:hidden; background:rgba(255,255,255,0.05); border:1px solid rgba(255,255,255,0.12); }}
  .thumb {{ position:relative; aspect-ratio:9/14; background:#111827; overflow:hidden; }}
  .thumb img {{ width:100%; height:100%; object-fit:cover; display:block; }}
  .badge {{ position:absolute; left:10px; top:10px; padding:4px 10px; border-radius:999px; background:rgba(0,0,0,0.72); font-size:12px; font-weight:700; }}
  .meta {{ padding:12px 14px; font-size:13px; }}
  .slot-hint {{ margin-top:4px; color:rgba(238,244,255,0.62); font-size:12px; }}
</style>
</head>
<body>
  <div class="head">
    <h1>🎬 爆款视频分镜拉片报告</h1>
    <div class="pills">
      <div class="pill">分辨率 {meta.get('width',0)}×{meta.get('height',0)} · {meta.get('fps',30)}fps</div>
      <div class="pill">总时长 {meta.get('duration_s',0):.2f}s</div>
      <div class="pill">镜头数 {len(shots)}</div>
      <div class="pill">平均镜头 {pacing.get('avg_shot_s',0):.2f}s</div>
      <div class="pill">前3秒切镜 {pacing.get('cuts_in_first_3s',0)} 次</div>
    </div>
  </div>
  <div class="beats"><b>🎵 音频强卡点 / 鼓点时间戳：</b> {html.escape(beats_preview)}</div>
  <div class="grid">{"".join(cards)}</div>
</body>
</html>
"""
    out_html.write_text(doc, encoding="utf-8")
    return str(out_html)


def analyze_viral_video(source: str, output_dir: str, scene_threshold: float = 0.28) -> Dict[str, Any]:
    """End-to-end viral video breakdown -> blueprint.json + keyframes + report.html."""
    out_dir = Path(output_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    video_path, src_meta = download_video_if_url(source, out_dir)
    vid_meta = probe_media(video_path)
    shots = detect_shots_ffmpeg(video_path, vid_meta["duration_s"], threshold=scene_threshold)
    extract_shot_keyframes(video_path, shots, out_dir / "keyframes")
    audio_info = detect_audio_beats_and_silences(video_path, out_dir)

    avg_shot = round(sum(s["duration_s"] for s in shots) / max(len(shots), 1), 3)
    cuts_3s = sum(1 for s in shots if 0.0 < s["start_s"] <= 3.0)

    blueprint: Dict[str, Any] = {
        "source": src_meta,
        "video": vid_meta,
        "pacing": {
            "shot_count": len(shots),
            "avg_shot_s": avg_shot,
            "cuts_in_first_3s": cuts_3s,
            "silence_count": len(audio_info["silences"]),
        },
        "beat_peaks_s": audio_info["beat_peaks_s"],
        "silences": audio_info["silences"],
        "audio_wav": audio_info["wav_path"],
        "shots": shots,
    }

    bp_path = out_dir / "blueprint.json"
    bp_path.write_text(json.dumps(blueprint, ensure_ascii=False, indent=2), encoding="utf-8")
    report_path = write_storyboard_html(blueprint, out_dir / "report.html")
    blueprint["blueprint_path"] = str(bp_path)
    blueprint["report_html"] = report_path
    return blueprint


def slice_clips_to_blueprint_slots(
    blueprint_path: str,
    replacement_clips: List[str],
    output_dir: str,
) -> List[str]:
    """Pre-cut replacement clips to exact shot durations for 10-second Jianying template slot swapping."""
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("FFmpeg not found.")
    bp = json.loads(Path(blueprint_path).read_text(encoding="utf-8"))
    shots = bp.get("shots") or []
    out_dir = Path(output_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    if not replacement_clips:
        raise ValueError("Provide at least one replacement clip.")

    sliced: List[str] = []
    for idx, shot in enumerate(shots):
        src = str(Path(replacement_clips[idx % len(replacement_clips)]).resolve())
        dur = max(0.3, float(shot["duration_s"]))
        out_file = out_dir / f"{idx + 1:02d}_{dur:.2f}s.mp4"
        cmd = [
            ffmpeg,
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-stream_loop",
            "-1",
            "-i",
            src,
            "-t",
            f"{dur:.3f}",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            str(out_file),
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60, creationflags=CREATE_NO_WINDOW)
        if proc.returncode != 0 or not out_file.is_file():
            raise RuntimeError(f"Failed slicing slot {idx + 1}: {proc.stderr}")
        sliced.append(str(out_file))
    return sliced

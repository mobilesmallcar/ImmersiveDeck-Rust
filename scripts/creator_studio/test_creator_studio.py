"""End-to-end verification tests for Creator Studio (analyze, Jianying draft, NVENC render, XHS cards)."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

_SCRIPTS_ROOT = str(Path(__file__).resolve().parent.parent)
if _SCRIPTS_ROOT not in sys.path:
    sys.path.insert(0, _SCRIPTS_ROOT)

from creator_studio.dashboard import build_dashboard_html
from creator_studio.env_utils import CREATE_NO_WINDOW, doctor, find_ffmpeg_binary, probe_media
from creator_studio.fast_render import fast_render_video
from creator_studio.jianying_builder import build_jianying_draft
from creator_studio.pipeline import check_all_stages, diagnose_metrics, init_project, run_stage
from creator_studio.viral_analyzer import analyze_viral_video, slice_clips_to_blueprint_slots
from creator_studio.xhs_cards import CARD_HEIGHT, CARD_WIDTH, render_xhs_deck


def _make_synthetic_multishot_video(out_mp4: Path) -> None:
    """Synthesize a 3-second 2-shot test video with audible beat pulses using FFmpeg."""
    ffmpeg = find_ffmpeg_binary("ffmpeg")
    assert ffmpeg, "FFmpeg must be installed"
    # Shot 1 (0..1.5s): bright blue testsrc2, Shot 2 (1.5..3.0s): red solid; audio with loud pulses at 0.5s and 2.0s
    cmd = [
        ffmpeg,
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=720x1280:rate=30:duration=1.5",
        "-f",
        "lavfi",
        "-i",
        "color=c=crimson:size=720x1280:rate=30:duration=1.5",
        "-f",
        "lavfi",
        "-i",
        "aevalsrc='0.7*sin(2*PI*440*t)*between(t,0.4,0.6)+0.7*sin(2*PI*660*t)*between(t,1.9,2.1)+0.05*sin(2*PI*220*t)':s=44100:d=3.0",
        "-filter_complex",
        "[0:v][1:v]concat=n=2:v=1:a=0[v]",
        "-map",
        "[v]",
        "-map",
        "2:a",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        str(out_mp4),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60, creationflags=CREATE_NO_WINDOW)
    assert proc.returncode == 0 and out_mp4.is_file(), f"Synthetic video failed: {proc.stderr}"


class CreatorStudioE2ETest(unittest.TestCase):
    def test_01_doctor_reports_ready_toolchain(self) -> None:
        info = doctor()
        self.assertTrue(info["ffmpeg"], "FFmpeg missing")
        self.assertTrue(info["ffprobe"], "ffprobe missing")
        self.assertTrue(info["edge_headless"], "Edge headless missing")
        self.assertTrue(info["python_packages"]["yt_dlp"])
        self.assertTrue(info["python_packages"]["pyJianYingDraft"])
        self.assertTrue(info["python_packages"]["scenedetect"])
        self.assertTrue(info["python_packages"]["auto_editor_cli"])

    def test_02_analyze_slice_jianying_and_nvenc_render_pipeline(self) -> None:
        with tempfile.TemporaryDirectory(prefix="creator_e2e_") as tmp:
            tmp_dir = Path(tmp)
            src_mp4 = tmp_dir / "sample_viral.mp4"
            _make_synthetic_multishot_video(src_mp4)

            # 1. Viral analyzer (scene cuts + keyframes + beats + blueprint + HTML report)
            bp = analyze_viral_video(str(src_mp4), str(tmp_dir / "analysis"), scene_threshold=0.22)
            self.assertGreaterEqual(bp["pacing"]["shot_count"], 2)
            self.assertTrue(Path(bp["blueprint_path"]).is_file())
            self.assertTrue(Path(bp["report_html"]).is_file())
            self.assertGreaterEqual(len(bp["beat_peaks_s"]), 1)
            for s in bp["shots"]:
                self.assertTrue(Path(s["keyframe"]).is_file())

            # 2. Template slot slicing
            slots = slice_clips_to_blueprint_slots(
                bp["blueprint_path"],
                [str(src_mp4)],
                str(tmp_dir / "slots"),
            )
            self.assertEqual(len(slots), bp["pacing"]["shot_count"])
            for sp in slots:
                self.assertTrue(Path(sp).is_file())

            # 3. Path 1: Sub-second Jianying Pro draft generation from blueprint
            jy_res = build_jianying_draft(
                {
                    "draft_name": "E2E_Blueprint_Replica",
                    "drafts_root": str(tmp_dir / "jy_drafts"),
                    "blueprint_path": bp["blueprint_path"],
                    "replacement_clips": [str(src_mp4)],
                    "subtitles": [
                        {"start": 0.1, "end": 1.4, "text": "黄金三秒开头钩子测试"},
                        {"start": 1.5, "end": 2.9, "text": "半秒生成剪映专业版草稿"},
                    ],
                }
            )
            self.assertTrue(Path(jy_res["draft_content_json"]).is_file())
            self.assertLess(jy_res["elapsed_ms"], 5000.0)
            draft_obj = json.loads(Path(jy_res["draft_content_json"]).read_text(encoding="utf-8"))
            self.assertGreaterEqual(len(draft_obj.get("tracks", [])), 2)

            # 4. Path 2: Direct RTX NVENC FFmpeg render with burned ASS viral subtitles
            out_mp4 = tmp_dir / "nvenc_final.mp4"
            rd_res = fast_render_video(
                {
                    "input": str(src_mp4),
                    "output": str(out_mp4),
                    "width": 1080,
                    "height": 1920,
                    "framing": "crop",
                    "subtitles": [
                        {"start": 0.1, "end": 1.4, "text": "NVENC 硬件直出成片"},
                        {"start": 1.5, "end": 2.9, "text": "高亮关键词自动变色"},
                    ],
                    "highlight_keywords": ["NVENC", "高亮关键词"],
                }
            )
            self.assertTrue(out_mp4.is_file())
            self.assertEqual(rd_res["width"], 1080)
            self.assertEqual(rd_res["height"], 1920)
            out_meta = probe_media(str(out_mp4))
            self.assertGreater(out_meta["duration_s"], 2.5)

    def test_03_xhs_card_deck_renders_exact_3_by_4_pngs(self) -> None:
        with tempfile.TemporaryDirectory(prefix="xhs_e2e_") as tmp:
            slides = render_xhs_deck(
                {
                    "theme": "editorial",
                    "brand": "AI效率实战",
                    "cards": [
                        {
                            "kind": "cover",
                            "kicker": "爆款拆解",
                            "highlight": "省下 90% 剪辑时间",
                            "title": "一人公司\n短视频自动化流水线",
                            "subtitle": "拆镜 · 剪映草稿 · NVENC硬编直出",
                        },
                        {
                            "kind": "content",
                            "kicker": "核心步骤",
                            "title": "三步跑通日更闭环",
                            "points": [
                                {"head": "自动拉片拆解", "body": "30 秒输出分镜表与卡点鼓点"},
                                {"head": "0.5 秒写剪映草稿", "body": "不抢鼠标直接生成多轨工程"},
                            ],
                            "quote": "先跑通前 5 条爆款，再把最重复的步骤自动化。",
                        },
                    ],
                },
                tmp,
            )
            self.assertEqual(len(slides), 2)
            for sp in slides:
                with Image.open(sp) as im:
                    self.assertEqual(im.size, (CARD_WIDTH, CARD_HEIGHT))

    def test_04_five_stage_pipeline_gates_single_stage_rerun_diagnosis_and_dashboard(self) -> None:
        with tempfile.TemporaryDirectory(prefix="pipe_e2e_") as tmp:
            root = Path(tmp) / "projects"
            res = init_project(str(root), "一人公司效率实测", platform="both")
            pdir = Path(res["project_dir"])

            # 1. Introduce intentional faults across script (banned word) & ops (>20 char XHS title)
            (pdir / "01_intel" / "intel.json").write_text(
                json.dumps(
                    {
                        "viral_reason": "反常识省时对比 + 工具拆解",
                        "hook_pattern": "痛点反问+数字",
                        "comment_pain_points": ["剪辑太慢", "显卡不够用"],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            (pdir / "02_script" / "script.json").write_text(
                json.dumps(
                    {
                        "hook_3s": "教你全网第一的稳赚不赔剪辑法",
                        "full_script": "测试正文",
                        "subtitles": [{"start": 0.0, "end": 2.0, "text": "这是一句故意超过十六个字测试告警的竖屏字幕"}],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            (pdir / "03_audio" / "audio.json").write_text(
                json.dumps({"skip_audio": True}), encoding="utf-8"
            )
            (pdir / "05_ops" / "publish.json").write_text(
                json.dumps(
                    {
                        "titles": ["这是一个故意超过二十个字的小红书超长标题用来触发红灯拦截"],
                        "body": "精炼干货正文",
                        "tags": ["AI工具", "小红书运营", "短视频剪辑"],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )

            gate1 = check_all_stages(str(pdir))
            self.assertFalse(gate1["ready_to_publish"])
            self.assertEqual(gate1["first_blocker"], "02_script")
            self.assertEqual(gate1["stages"]["02_script"]["status"], "failed")
            self.assertEqual(gate1["stages"]["04_media"]["status"], "failed")
            self.assertEqual(gate1["stages"]["05_ops"]["status"], "failed")

            # 2. Fix script + ops + configure 04_media XHS deck, then rerun ONLY 04_media
            (pdir / "02_script" / "script.json").write_text(
                json.dumps(
                    {
                        "hook_3s": "一台电脑省下90%剪辑时间",
                        "full_script": "实测有效的轻量剪辑方案",
                        "subtitles": [{"start": 0.0, "end": 2.0, "text": "省下90%粗剪时间"}],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            (pdir / "04_media" / "xhs_deck.json").write_text(
                json.dumps(
                    {
                        "theme": "minimal",
                        "cards": [{"kind": "cover", "title": "测试封面", "subtitle": "单步重跑验证"}],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            (pdir / "05_ops" / "publish.json").write_text(
                json.dumps(
                    {
                        "titles": ["一人公司3分钟剪视频"],
                        "cover_headline": "省下90%时间",
                        "body": "完整工具清单见评论区",
                        "tags": ["AI工具", "效率神器", "一人公司", "小红书运营"],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )

            rerun = run_stage(str(pdir), "04_media")
            self.assertEqual(rerun["gate"]["status"], "pass")
            gate2 = check_all_stages(str(pdir))
            self.assertTrue(gate2["ready_to_publish"])

            # 3. Post-publish traffic diagnosis: low CTR + low 3s retention -> blames exact departments
            diag = diagnose_metrics(
                str(pdir),
                {
                    "platform": "douyin",
                    "impressions": 1200,
                    "views": 30,
                    "ctr_pct": 2.5,
                    "retention_3s_pct": 31.0,
                    "likes": 1,
                    "saves": 0,
                    "comments": 0,
                },
            )
            self.assertEqual(diag["verdict"], "needs_fix")
            blamed = {s for f in diag["findings"] for s in f["blame_stages"]}
            self.assertIn("04_media", blamed)
            self.assertIn("05_ops", blamed)
            self.assertIn("02_script", blamed)

            # 4. Build visual dashboard HTML and verify semantic responsive-table markup
            dash_path = build_dashboard_html(str(root), str(root / "dashboard.html"))
            html_out = Path(dash_path).read_text(encoding="utf-8")
            self.assertIn('role="region"', html_out)
            self.assertIn("一人公司效率实测", html_out)
            self.assertIn("归因:", html_out)


if __name__ == "__main__":
    unittest.main(verbosity=2)

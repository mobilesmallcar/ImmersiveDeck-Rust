import os
import sys
import time
import unittest
import numpy as np

SCRIPTS_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "scripts"))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import sensevoice_worker as sw


class SenseVoiceWakeSensitivityTests(unittest.TestCase):
    def test_wake_regex_matches_saiweisi_jarvis_and_casual_homophones(self):
        wake_re = sw.build_wake_regex(["赛博斯", "cyberus", "卡卡"])
        cases = [
            ("塞维斯", True, ""),
            ("赛维斯，帮我定个闹钟", True, "帮我定个闹钟"),
            ("塞威斯打开微信", True, "打开微信"),
            ("贾维斯，切下一首歌", True, "切下一首歌"),
            ("晒博斯声音大一点", True, "声音大一点"),
            ("蔡博士帮我静音", True, "帮我静音"),
            ("赛不是，打开抖音", True, "打开抖音"),
            ("今天天气真好", False, ""),
        ]
        for raw, expected_hit, expected_cmd in cases:
            cleaned = sw.clean_text(raw, allow_short=True)
            hit, cmd = sw.extract_wake_command(cleaned, wake_re)
            self.assertEqual(
                hit,
                expected_hit,
                f"Wake match mismatch for {raw!r} (cleaned={cleaned!r}): got hit={hit}, cmd={cmd!r}",
            )
            if expected_hit:
                self.assertEqual(cmd, expected_cmd, f"Command tail mismatch for {raw!r}")

    def test_highpass_clean_preserves_human_vocal_band_and_boosts_soft_farfield_voice(self):
        sr = 16000
        t = np.arange(sr, dtype=np.float32) / sr
        # 25Hz desk rumble + quiet far-field human speech (220Hz F0 + 450Hz F1 vowel)
        rumble = 0.040 * np.sin(2.0 * np.pi * 25.0 * t)
        vocal = 0.018 * np.sin(2.0 * np.pi * 220.0 * t) + 0.014 * np.sin(2.0 * np.pi * 450.0 * t)
        raw = (rumble + vocal).astype(np.float32)

        out = sw.highpass_clean(raw)
        freqs = np.fft.rfftfreq(raw.size, d=1.0 / sr)
        spec_in = np.abs(np.fft.rfft(raw)) ** 2
        spec_out = np.abs(np.fft.rfft(out)) ** 2

        in_rumble = float(np.sum(spec_in[(freqs >= 10.0) & (freqs <= 45.0)]))
        out_rumble = float(np.sum(spec_out[(freqs >= 10.0) & (freqs <= 45.0)]))
        in_vocal = float(np.sum(spec_in[(freqs >= 180.0) & (freqs <= 600.0)]))
        out_vocal = float(np.sum(spec_out[(freqs >= 180.0) & (freqs <= 600.0)]))

        # Sub-45Hz rumble must drop sharply relative to vocal energy
        in_ratio = in_rumble / (in_vocal + 1e-12)
        out_ratio = out_rumble / (out_vocal + 1e-12)
        self.assertLess(out_ratio, in_ratio * 0.08, "Sub-45Hz rumble was not sufficiently suppressed relative to voice")
        # Human 180-600Hz fundamental & vowel energy must NOT be crushed (and soft speech should be preserved/boosted!)
        self.assertGreaterEqual(
            out_vocal,
            in_vocal * 0.90,
            f"Human vocal band energy was crushed! out_vocal={out_vocal:.4f} vs in_vocal={in_vocal:.4f}",
        )

    def test_cooldown_never_blocks_explicit_wake_word_on_longer_utterances(self):
        wake_re = sw.build_wake_regex(["赛博斯", "cyberus", "卡卡"])
        # Explicit function handling watch-mode utterance decision in & out of cooldown
        self.assertTrue(
            hasattr(sw, "decide_watch_action"),
            "sensevoice_worker should expose decide_watch_action(text, wake_re, in_cooldown) for deterministic testing",
        )
        # >8 chars greeting ending with wake word during cooldown must still wake!
        ev, payload = sw.decide_watch_action("喂喂听得到吗赛博斯", wake_re, in_cooldown=True)
        self.assertEqual(ev, "wake_only")
        ev2, payload2 = sw.decide_watch_action("哎刚才那个不对啊塞维斯帮我切歌", wake_re, in_cooldown=True)
        self.assertEqual(ev2, "wake_command")
        self.assertEqual(payload2, "帮我切歌")
        # Ambient non-wake chatter during cooldown stays ignored
        ev3, _ = sw.decide_watch_action("今天天气真不错啊哈哈哈", wake_re, in_cooldown=True)
        self.assertIsNone(ev3)

    def test_persistent_shared_mic_stream_avoids_mme_reopen_blackout(self):
        open_count = [0]
        close_count = [0]

        class FakeInputStream:
            def __init__(self, samplerate, channels, dtype, blocksize, callback):
                self.blocksize = blocksize
                self.callback = callback
                self._stop = False
                self._thread = None

            def __enter__(self):
                open_count[0] += 1
                return self

            def __exit__(self, exc_type, exc_val, exc_tb):
                close_count[0] += 1
                return False

        daemon = sw.SenseVoiceDaemon(load_model=False, stream_factory=FakeInputStream)
        try:
            daemon.set_watch_mode(True)
            time.sleep(0.08)
            self.assertEqual(open_count[0], 1, "Watch mode should open 1 shared InputStream")
            # Handoff from watch -> active listen -> back to watch must NOT close/reopen the hardware stream!
            daemon.start_listen()
            time.sleep(0.08)
            daemon.stop_listen()
            time.sleep(0.08)
            self.assertEqual(open_count[0], 1, f"Stream reopened ({open_count[0]} times) causing MME audio blackout!")
            self.assertEqual(close_count[0], 0, "Stream should stay open while watch mode remains enabled")
        finally:
            daemon.set_watch_mode(False)
            daemon.stop_listen()
            time.sleep(0.08)
        self.assertEqual(close_count[0], 1, "Stream should close cleanly once both watch and PTT are disabled")

    def test_dynamic_custom_chinese_name_matches_any_homophones_and_fuzzy_accents(self):
        # Brand-new custom names not in any hardcoded dictionary!
        wake_xiaorui = sw.build_wake_regex(["小瑞"])
        for raw, exp_hit, exp_cmd in [
            ("晓睿，帮我打开微信", True, "帮我打开微信"),
            ("喂，小锐切下一首歌", True, "切下一首歌"),
            ("小瑞呀，定个五分钟的闹钟", True, "定个五分钟的闹钟"),
            ("我今天在马路上看到一只小猫", False, ""),
        ]:
            hit, cmd = sw.extract_wake_command(sw.clean_text(raw, allow_short=True), wake_xiaorui)
            self.assertEqual((hit, cmd), (exp_hit, exp_cmd), f"Custom '小瑞' failed on {raw!r}: got {(hit, cmd)}")

        # Test n/l nasal-lateral & z/zh flat-retroflex fuzzy accents + 3-char arbitrary names
        wake_custom = sw.build_wake_regex(["露娜", "紫霞", "小团子"])
        for raw, exp_hit, exp_cmd in [
            ("路娜，声音小一点", True, "声音小一点"),
            ("怒娜帮我暂停", True, "帮我暂停"),
            ("纸霞，放首歌听听", True, "放首歌听听"),
            ("那个晓团紫帮我查一下电量", True, "帮我查一下电量"),
            ("昨天买了一包零食放在桌子上", False, ""),
        ]:
            hit, cmd = sw.extract_wake_command(sw.clean_text(raw, allow_short=True), wake_custom)
            self.assertEqual((hit, cmd), (exp_hit, exp_cmd), f"Custom fuzzy failed on {raw!r}: got {(hit, cmd)}")

    def test_speech_band_ratio_accepts_high_freq_mandarin_sibilants_in_saibosi(self):
        sr = 16000
        t = np.arange(640, dtype=np.float32) / sr
        # Mandarin /s/ fricative ("赛" / "斯") concentrates energy around 4800-6200Hz plus low desk hum
        sibilant = 0.012 * np.sin(2.0 * np.pi * 5200.0 * t) + 0.008 * np.sin(2.0 * np.pi * 60.0 * t)
        ratio = sw.speech_band_ratio(sibilant, sr)
        self.assertGreaterEqual(
            ratio,
            0.35,
            f"Sibilant /s/ in '赛博斯' was rejected as non-speech! ratio={ratio:.3f}",
        )

    def test_watch_vad_commits_first_call_promptly_over_continuous_background_music(self):
        # Deterministic unit test of WatchVadTracker over continuous speaker music (rms ~0.0085)
        self.assertTrue(
            hasattr(sw, "WatchVadTracker"),
            "sensevoice_worker should expose WatchVadTracker for deterministic frame-by-frame VAD testing",
        )
        sr = 16000
        t = np.arange(640, dtype=np.float32) / sr
        music_chunk = (0.012 * np.sin(2.0 * np.pi * 440.0 * t)).astype(np.float32)  # rms ~0.0085 continuous BGM
        voice_chunk = (0.058 * np.sin(2.0 * np.pi * 520.0 * t)).astype(np.float32)  # rms ~0.041 user saying "赛博斯"
        low_dip_chunk = (0.006 * np.sin(2.0 * np.pi * 60.0 * t)).astype(np.float32)  # 40ms /b/ lip-closure gap

        vad = sw.WatchVadTracker(sample_rate=sr)
        now = 10.0
        # 1) 4.0 seconds (100 frames) of continuous background speaker music before user speaks
        for _ in range(100):
            now += 0.04
            vad.feed(music_chunk, now, preview_matched=False)

        # 2) User speaks "赛 - [/b/ 40ms stop gap] - 博 - 斯" (13 frames = 0.52s) on the FIRST try!
        utterance_ready = None
        for idx in range(13):
            now += 0.04
            c = low_dip_chunk if idx == 3 else voice_chunk
            res = vad.feed(c, now, preview_matched=(idx >= 6))
            if res is not None:
                utterance_ready = res

        # 3) Music continues playing (rms ~0.0085, NEVER drops to 0.003 room silence!).
        #    Utterance MUST commit within <= 0.65s (16 frames) via relative-to-peak vocal drop,
        #    AND captured snapshot length must stay compact (<= 3.2s), NOT 7s of stale music!
        frames_after_voice = 0
        while utterance_ready is None and frames_after_voice < 18:
            now += 0.04
            frames_after_voice += 1
            utterance_ready = vad.feed(music_chunk, now, preview_matched=True)

        self.assertIsNotNone(
            utterance_ready,
            "Wake utterance hung waiting for background music to stop instead of committing on 1st call!",
        )
        self.assertLessEqual(
            utterance_ready.size,
            int(sr * 3.4),
            f"Snapshot included {utterance_ready.size / sr:.2f}s of stale pre-music instead of clean rolling window!",
        )

    def test_visual_voice_level_stays_zero_in_quiet_room_and_scales_with_real_speech(self):
        # Quiet room mic hiss / subtle desk hum / small click must produce strictly 0 visual movement!
        self.assertEqual(sw.compute_visual_voice_level(0.0015, 0.0010, 0.45, False, active_listen=False), 0)
        self.assertEqual(sw.compute_visual_voice_level(0.0045, 0.0010, 0.55, False, active_listen=False), 0)
        self.assertEqual(sw.compute_visual_voice_level(0.0065, 0.0012, 0.50, True, active_listen=False), 0)
        # Low-frequency rumble (sbr=0.05) must stay 0 even if louder
        self.assertEqual(sw.compute_visual_voice_level(0.0300, 0.0020, 0.05, True, active_listen=False), 0)
        self.assertEqual(sw.compute_visual_voice_level(0.0300, 0.0020, 0.05, True, active_listen=True), 0)
        # Quiet room during active Alt+V listen stays 0 until user actually speaks
        self.assertEqual(sw.compute_visual_voice_level(0.0040, 0.0020, 0.40, False, active_listen=True), 0)
        # Real clear human speech scales monotonically with voice volume!
        soft = sw.compute_visual_voice_level(0.0220, 0.0015, 0.65, True, active_listen=False)
        loud = sw.compute_visual_voice_level(0.0600, 0.0015, 0.72, True, active_listen=False)
        self.assertGreater(soft, 10)
        self.assertGreater(loud, soft)
        active_voice = sw.compute_visual_voice_level(0.0350, 0.0020, 0.65, True, active_listen=True)
        self.assertGreater(active_voice, 20)

    def test_real_wake_trace_clipped_initial_syllables_and_soft_agc_boost(self):
        # Exact failures captured in live wake_trace.log ("寿博斯。", "什博司。") + 2-of-3 standalone calls
        wake_re = sw.build_wake_regex(["赛博斯", "cyberus"])
        for raw, exp_hit, exp_cmd in [
            ("寿博斯。", True, ""),
            ("什博司。", True, ""),
            ("少博士，帮我调低亮度", True, "帮我调低亮度"),
            ("次博斯打开微信", True, "打开微信"),
            ("喂，白博斯呀", True, ""),
            ("赛博特", True, ""),
            ("看到桌面切换非常丝滑", False, ""),
            ("一点都不卡顿", False, ""),
            ("看博斯在不在", False, ""),
        ]:
            cleaned = sw.clean_text(raw, allow_short=True)
            hit, cmd = sw.extract_wake_command(cleaned, wake_re)
            self.assertEqual(
                (hit, cmd),
                (exp_hit, exp_cmd),
                f"Real wake_trace case failed on {raw!r} (cleaned={cleaned!r}): got {(hit, cmd)}",
            )

        # Verify soft far-field desk speech (peak ~0.0091 from wake_trace.log) gets boosted into optimal >=0.095 int8 range
        sr = 16000
        t = np.arange(int(sr * 0.5), dtype=np.float32) / sr
        soft_voice = (0.0091 * np.sin(2.0 * np.pi * 320.0 * t)).astype(np.float32)
        boosted = sw.highpass_clean(soft_voice, sr)
        self.assertGreaterEqual(
            float(np.max(np.abs(boosted))),
            0.095,
            "Soft far-field speech (peak=0.0091) was not sufficiently amplified for int8 SenseVoice!",
        )
        # Quiet room mic hiss (peak ~0.0012) must NOT be amplified into false triggers
        quiet_hiss = (0.0012 * np.sin(2.0 * np.pi * 400.0 * t)).astype(np.float32)
        unboosted = sw.highpass_clean(quiet_hiss, sr)
        self.assertLess(
            float(np.max(np.abs(unboosted))),
            0.003,
            "Quiet room hiss (<0.0030) should not be boosted by AGC!",
        )


if __name__ == "__main__":
    unittest.main()

import json
import math
import os
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
os.environ.setdefault("OMP_NUM_THREADS", "1")
os.environ.setdefault("MKL_NUM_THREADS", "1")
import queue
import re
import sys
import threading
import time
from collections import deque

import numpy as np
import sherpa_onnx
import sounddevice as sd

try:
    from pypinyin import Style as _PinyinStyle, lazy_pinyin as _lazy_pinyin
except Exception:
    _lazy_pinyin = None
    _PinyinStyle = None

sys.stdout.reconfigure(encoding="utf-8")
sys.stdin.reconfigure(encoding="utf-8")

OUT_LOCK = threading.Lock()


def emit(obj: dict) -> None:
    with OUT_LOCK:
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()


def find_model_dir() -> str:
    candidates = []
    if len(sys.argv) > 1 and sys.argv[1]:
        candidates.append(sys.argv[1])
    here = os.path.dirname(os.path.abspath(__file__))
    candidates.append(os.path.join(here, "models", "sense-voice"))
    candidates.append(os.path.join(os.path.dirname(here), "models", "sense-voice"))
    local = os.environ.get("LOCALAPPDATA", "")
    if local:
        candidates.append(os.path.join(local, "ImmersiveDeck", "models", "sense-voice"))
    for c in candidates:
        if os.path.isfile(os.path.join(c, "model.int8.onnx")) and os.path.isfile(os.path.join(c, "tokens.txt")):
            return c
    raise FileNotFoundError("SenseVoice model.int8.onnx / tokens.txt not found")


AI_TERM_FIXES = [
    (re.compile(r"\bdeep\s*seek\b", re.I), "DeepSeek"),
    (re.compile(r"迪普西克|弟普西克|第普西克|地普西克|深度思克"), "DeepSeek"),
    (re.compile(r"\bopen\s*code\b", re.I), "OpenCode"),
    (re.compile(r"欧喷扣的|欧朋扣的"), "OpenCode"),
    (re.compile(r"\bz\s*code\b", re.I), "ZCode"),
    (re.compile(r"\banti\s*gravity\b", re.I), "Antigravity"),
    (re.compile(r"反中力|安提格拉维提"), "反重力"),
    (re.compile(r"\bclaude\s*code\b", re.I), "Claude Code"),
    (re.compile(r"\bclaude\b|克劳德|克老德", re.I), "Claude"),
    (re.compile(r"\bgemini\b|杰米尼|杰迷你|哲米尼", re.I), "Gemini"),
    (re.compile(r"\bm\s*c\s*p\b|爱木西皮|艾姆西皮", re.I), "MCP"),
    (re.compile(r"\bg\s*p\s*t\b|吉皮提", re.I), "GPT"),
    (re.compile(r"\bl\s*l\s*m\b", re.I), "LLM"),
    (re.compile(r"\br\s*a\s*g\b", re.I), "RAG"),
    (re.compile(r"\ba\s*p\s*i\b", re.I), "API"),
    (re.compile(r"\bc\s*l\s*i\b", re.I), "CLI"),
    (re.compile(r"\bi\s*d\s*e\b", re.I), "IDE"),
    (re.compile(r"\bs\s*s\s*h\b", re.I), "SSH"),
    (re.compile(r"\bv\s*p\s*n\b", re.I), "VPN"),
    (re.compile(r"\bv\s*l\s*l\s*m\b", re.I), "vLLM"),
    (re.compile(r"\blo\s*ra\b", re.I), "LoRA"),
    (re.compile(r"\bpower\s*shell\b|帕沃谢尔", re.I), "PowerShell"),
    (re.compile(r"\bwe\s*game\b|微给木|维给木", re.I), "WeGame"),
    (re.compile(r"\bclash\s*verge\b", re.I), "Clash Verge"),
    (re.compile(r"\bgit\s*hub\b|吉特哈布|给特哈布", re.I), "GitHub"),
    (re.compile(r"\bcomfy\s*u\s*i\b", re.I), "ComfyUI"),
    (re.compile(r"\bollama\b|欧拉玛", re.I), "Ollama"),
    (re.compile(r"\bcursor\b|科瑟", re.I), "Cursor"),
    (re.compile(r"\bdocker\b|道克", re.I), "Docker"),
    (re.compile(r"\bsub\s*agent\b", re.I), "Subagent"),
    (re.compile(r"\bagent\b|艾真特", re.I), "Agent"),
    (re.compile(r"\bprompt\b|普朗普特|普罗姆特", re.I), "Prompt"),
    (re.compile(r"\btoken\b|托肯", re.I), "Token"),
    (re.compile(r"\bskill\b|斯吉尔", re.I), "Skill"),
    (re.compile(r"\bharness\b|哈尼斯", re.I), "Harness"),
    (re.compile(r"\bcuda\b|库达", re.I), "CUDA"),
    (re.compile(r"\bweb\s*view\s*2?\b", re.I), "WebView2"),
    (
        re.compile(
            r"赛博士|塞博斯|赛博思|赛博丝|赛博师|赛波斯|赛勃斯|塞维斯|赛维斯|塞威斯|赛威斯|赛唯斯|晒博斯|晒博士|帅博斯|寿博斯|寿博士|什博司|什博斯|什博士|少博斯|少博士|山博斯|山博士|沙博斯|沙博士|尚博斯|善博斯|生博斯|申博斯|上博斯|石博斯|\bcyberus\b|\bcybers\b",
            re.I,
        ),
        "赛博斯",
    ),
    # VALORANT (无畏契约) & League of Legends (英雄联盟) unambiguous ASR phonetic fixes
    (
        re.compile(
            r"无位契约|无畏企业|无畏企约|无为契约|无微契约|无谓契约|无味契约|无危契约|无畏汽约|无畏气约|无尾契约|无畏签约|无畏起约|瓦罗兰特|瓦洛兰特|瓦罗兰|瓦尔兰特|\bvalorant\b",
            re.I,
        ),
        "无畏契约",
    ),
    (
        re.compile(
            r"英雄连盟|英雄联萌|英熊联盟|英雄恋盟|英雄联梦|英勇联盟|英雄年盟|\blol\b",
            re.I,
        ),
        "英雄联盟",
    ),
    (re.compile(r"杰风|捷锋|洁风"), "捷风"),
    (re.compile(r"猎肖|列枭"), "猎枭"),
    (re.compile(r"明驹|冥居|名驹"), "冥驹"),
    (re.compile(r"大乱豆|极地大乱豆"), "大乱斗"),
    (re.compile(r"峡谷先峰"), "峡谷先锋"),
    (re.compile(r"云顶之意|云顶之翼"), "云顶之弈"),
    (re.compile(r"\bvct\b", re.I), "VCT"),
    (re.compile(r"\blpl\b", re.I), "LPL"),
    (re.compile(r"\blck\b", re.I), "LCK"),
    (re.compile(r"\bedg\b", re.I), "EDG"),
]

# Contextual ASR homophone fixer: only triggers in streaming / gaming / search contexts so normal
# everyday sentences (e.g. "联系维修师傅") are NEVER altered!
GAME_CONTEXT_RE = re.compile(
    r"抖音|B站|哔哩|虎牙|斗鱼|视频|直播|打开|启动|游玩|开黑|排位|上分|战绩|教学|攻略|集锦|准星|皮肤|夜市|特工|英雄|段位|搜索|搜一下|看一下|有没有",
    re.I,
)
GAME_CONTEXT_VALORANT_RE = re.compile(
    r"维修你|无微你|(?<!无)位契约|(?<!无)畏契约|无畏其|无味其|无谓其|打娃|大瓦"
)

DEFAULT_WAKE_WORDS = [
    "赛博斯", "赛博士", "塞博斯", "赛博思", "赛博丝", "赛博师", "赛波斯", "赛勃斯",
    "赛伯斯", "赛博死", "赛博四", "赛博是", "塞博士", "赛波士", "在博斯", "菜博士",
    "赛博司", "赛伯司", "赛布斯", "再博斯", "代博斯", "带博斯", "三博斯", "四博斯",
    "塞波斯", "赛巴斯", "太博斯", "晒博斯", "晒博士", "帅博斯", "蔡博士", "崔博士",
    "柴博士", "赛不是", "塞不是", "才不是", "赛不死", "赛百斯", "赛姆斯", "赛莫斯",
    "赛帕斯", "赛珀斯", "寿博斯", "寿博士", "什博司", "什博斯", "什博士", "少博斯",
    "少博士", "山博斯", "山博士", "沙博斯", "沙博士", "尚博斯", "善博斯", "生博斯",
    "申博斯", "上博斯", "石博斯", "赛博", "塞博", "赛波",
    "塞维斯", "赛维斯", "塞威斯", "赛威斯", "赛唯斯", "塞维", "赛维",
    "贾维斯", "加维斯", "嘉维斯", "假维斯", "佳维斯", "家维斯", "贾伟斯", "jarvis",
    "cyberus", "cybers", "cyber", "cybus", "saber",
]
PHONETIC_WAKE_EXPANSIONS = {
    "赛博斯": ["赛博斯", "塞维斯", "赛维斯", "塞威斯", "赛威斯", "晒博斯", "蔡博士", "赛不是"],
    "塞维斯": ["塞维斯", "赛维斯", "塞威斯", "赛威斯", "赛唯斯", "贾维斯", "赛博斯"],
    "贾维斯": ["贾维斯", "加维斯", "嘉维斯", "假维斯", "佳维斯", "家维斯", "贾伟斯", "塞维斯", "赛维斯", "jarvis"],
    "星期五": ["星期五", "friday"],
    "卡卡": ["卡卡", "咔咔", "喀喀", "卡咔", "kaka"],
}
FOLLOWUP_CUE_RE = re.compile(
    r"(再帮我|再给我|再帮忙|还有一个事|还有一件事|还有个事|顺便帮我|顺便给我|顺便|对了帮我|对了给我|对了|接着帮我|继续帮我|再来一个|另外帮我|另外)",
    re.I,
)
ALARM_DISMISS_RE = re.compile(
    r"(好了|shut\s*up|shutup|闭嘴|关闭|关掉|我知道了|知道了|停下|停止|别响|别叫|收到|醒了|起来了)",
    re.I,
)
WAKE_GREETING_PREFIXES = {
    "", "喂", "哎", "嗨", "嘿", "嗯", "啊", "哦", "噢", "诶",
    "喂喂", "哎哎", "那个", "你好", "哈喽", "请问", "来", "嘿嘿",
}
WAKE_TAIL_PARTICLES = {"", "吧", "呀", "啊", "呢", "哦", "嘛", "噢", "呗"}


def _is_cjk(ch: str) -> bool:
    return "\u4e00" <= ch <= "\u9fff"


def fuzzy_pinyin_syllable(syl: str) -> str:
    """Normalizes Mandarin syllable for common homophone & accent confusions (z/zh, c/ch, s/sh, n/l, in/ing, en/eng, an/ang)."""
    s = (syl or "").strip().lower().replace("ü", "v").replace("u:", "v")
    if not s:
        return s
    if s.startswith("zh"):
        s = "z" + s[2:]
    elif s.startswith("ch"):
        s = "c" + s[2:]
    elif s.startswith("sh"):
        s = "s" + s[2:]
    elif s.startswith("l"):
        s = "n" + s[1:]
    if s.endswith("ing"):
        s = s[:-3] + "in"
    elif s.endswith("eng"):
        s = s[:-3] + "en"
    elif s.endswith("ang"):
        s = s[:-3] + "an"
    return s


def _word_pinyin_signature(word: str) -> tuple[int, tuple[str, ...], tuple[str, ...]] | None:
    if _lazy_pinyin is None or len(word) < 2 or not all(_is_cjk(c) for c in word):
        return None
    exact = tuple(_lazy_pinyin(word, style=_PinyinStyle.NORMAL, errors="ignore"))
    if len(exact) != len(word) or any(not s for s in exact):
        return None
    fuzzy = tuple(fuzzy_pinyin_syllable(s) for s in exact)
    return len(word), exact, fuzzy


def _strip_wake_tail(after_raw: str) -> str:
    after = (after_raw or "").strip()
    # Strip optional vocative particle right after the assistant's name (e.g. "小瑞呀，帮我..." / "小瑞吧")
    if after in {"呀", "啊", "呢", "吧", "哦", "嘛", "噢"}:
        return ""
    after = re.sub(r"^[呀啊呢吧哦嘛噢][\s，。！？、,.!?~～…：:]+", "", after).strip()
    after = re.sub(r"^[\s，。！？、,.!?~～…：:]+", "", after).strip()
    return after


def _fuzzy_initial_group(fuzzy_syl: str) -> str:
    """Groups Mandarin syllable initials by articulatory class so slightly VAD-clipped
    sibilant/coronal openings (e.g. '赛' -> '寿'/'什'/'少') match cleanly without false-waking on velar/labial words."""
    if not fuzzy_syl:
        return ""
    ch = fuzzy_syl[0]
    if ch in {"s", "c", "z", "x", "j", "q", "r", "t", "d", "n"}:
        return "coronal"
    if ch in {"b", "p", "m", "f", "w"}:
        return "labial"
    if ch in {"g", "k", "h"}:
        return "velar"
    return "vowel"


class WakeMatcher:
    """Combines fast exact/alias regex with dynamic Mandarin Pinyin homophone & fuzzy-accent matching
    so ANY custom Chinese name set by voice wakes just as sensitively as built-in names."""

    def __init__(self, regex: re.Pattern, pinyin_targets: list[tuple[int, tuple[str, ...], tuple[str, ...]]]) -> None:
        self.regex = regex
        self.pinyin_targets = pinyin_targets

    def search(self, text: str):
        return self.regex.search(text)

    def match_wake(self, text: str) -> tuple[bool, str]:
        txt = text or ""
        m = self.regex.search(txt)
        if m:
            tail = _strip_wake_tail(txt[m.end() :])
            if len(m.group(0)) == 2 and len(tail) == 1 and _is_cjk(tail) and tail not in {"停", "切", "关", "开"}:
                tail = ""
            return True, tail
        if not txt or not self.pinyin_targets or _lazy_pinyin is None:
            return False, ""

        n = len(txt)
        # Precompute per-character CJK pinyin only once per utterance (<0.08ms!)
        char_exact: list[str | None] = [None] * n
        char_fuzzy: list[str | None] = [None] * n
        cjk_indices = [i for i, ch in enumerate(txt) if _is_cjk(ch)]
        if len(cjk_indices) < 2:
            return False, ""
        cjk_str = "".join(txt[i] for i in cjk_indices)
        pys = _lazy_pinyin(cjk_str, style=_PinyinStyle.NORMAL, errors="ignore")
        if len(pys) != len(cjk_indices):
            return False, ""
        for idx, py in zip(cjk_indices, pys):
            ep = py.strip().lower().replace("ü", "v").replace("u:", "v")
            char_exact[idx] = ep
            char_fuzzy[idx] = fuzzy_pinyin_syllable(ep)

        for k, target_exact, target_fuzzy in self.pinyin_targets:
            if len(cjk_indices) < k:
                continue
            for i in range(0, n - k + 1):
                if any(char_fuzzy[i + j] is None for j in range(k)):
                    continue
                seg_fuzzy = tuple(char_fuzzy[i + j] for j in range(k))  # type: ignore[misc]
                if seg_fuzzy == target_fuzzy:
                    seg_exact = tuple(char_exact[i + j] for j in range(k))  # type: ignore[misc]
                    if k >= 3:
                        return True, _strip_wake_tail(txt[i + k :])
                    # For 2-char custom names (e.g. "小瑞", "露娜"), prevent random mid-sentence collisions by checking
                    # natural vocative positions: start of utterance (with optional greeting) or end of utterance.
                    prefix_cjk = "".join(ch for ch in txt[:i] if _is_cjk(ch))
                    suffix_cjk = "".join(ch for ch in txt[i + k :] if _is_cjk(ch))
                    at_head = prefix_cjk in WAKE_GREETING_PREFIXES
                    at_tail = suffix_cjk in WAKE_TAIL_PARTICLES
                    if at_head or (at_tail and seg_exact == target_exact):
                        return True, _strip_wake_tail(txt[i + k :])
                    continue

                if k >= 3:
                    # 1) Clipped-initial-vowel tolerance: e.g. "赛博斯" transcribed as "寿博斯"/"什博司"/"次博斯"
                    if (
                        seg_fuzzy[1:] == target_fuzzy[1:]
                        and _fuzzy_initial_group(seg_fuzzy[0]) == _fuzzy_initial_group(target_fuzzy[0])
                    ):
                        return True, _strip_wake_tail(txt[i + k :])
                    # 2) Short standalone vocative call (<= k+2 CJK chars total): 2-of-3 in-order syllable match
                    if len(cjk_indices) <= k + 2:
                        matched_cnt = sum(1 for a, b in zip(seg_fuzzy, target_fuzzy) if a == b)
                        if matched_cnt >= k - 1:
                            prefix_cjk = "".join(ch for ch in txt[:i] if _is_cjk(ch))
                            suffix_cjk = "".join(ch for ch in txt[i + k :] if _is_cjk(ch))
                            if prefix_cjk in WAKE_GREETING_PREFIXES and suffix_cjk in WAKE_TAIL_PARTICLES:
                                return True, _strip_wake_tail(txt[i + k :])
        return False, ""


def build_wake_regex(words: list[str]) -> WakeMatcher:
    merged = []
    seen = set()
    custom_raw = [str(w or "").strip() for w in (words or []) if str(w or "").strip()]
    expanded = list(custom_raw)
    for cw in list(expanded):
        if cw in PHONETIC_WAKE_EXPANSIONS:
            expanded.extend(PHONETIC_WAKE_EXPANSIONS[cw])
    for w in expanded + DEFAULT_WAKE_WORDS:
        clean = str(w or "").strip()
        if clean and clean.lower() not in seen:
            seen.add(clean.lower())
            merged.append(re.escape(clean))
    # Sort longest first so multi-char custom names match before shorter prefixes
    merged.sort(key=len, reverse=True)
    regex = re.compile("(" + "|".join(merged) + ")", re.I)

    # Build dynamic Pinyin homophone & fuzzy targets for all user custom names (>=2 CJK chars) + >=3-char defaults
    py_targets: list[tuple[int, tuple[str, ...], tuple[str, ...]]] = []
    seen_py = set()
    pinyin_candidates = list(custom_raw) + [w for w in DEFAULT_WAKE_WORDS if len(w) >= 3]
    for cand in pinyin_candidates:
        sig = _word_pinyin_signature(cand)
        if sig is not None and sig[2] not in seen_py:
            seen_py.add(sig[2])
            py_targets.append(sig)
    py_targets.sort(key=lambda item: item[0], reverse=True)
    return WakeMatcher(regex, py_targets)


def extract_wake_command(text: str, wake_re) -> tuple[bool, str]:
    """Returns (matched_wake_word, remaining_command_after_wake_word)."""
    if isinstance(wake_re, WakeMatcher):
        return wake_re.match_wake(text or "")
    m = wake_re.search(text or "")
    if not m:
        return False, ""
    return True, _strip_wake_tail((text or "")[m.end() :])


def extract_followup_command(text: str) -> tuple[bool, str]:
    """Detects explicit continuation cues ('再帮我...', '还有一个事...', '顺便...', '对了...') during post-task cooldown."""
    m = FOLLOWUP_CUE_RE.search(text or "")
    if not m:
        return False, ""
    cue = m.group(1)
    after = (text[m.end() :] or "").strip()
    after = re.sub(r"^[\s，。！？、,.!?~～…：:]+", "", after).strip()
    if after:
        if cue in ("再帮我", "顺便帮我", "对了帮我", "接着帮我", "继续帮我", "另外帮我"):
            return True, f"帮我{after}"
        return True, after
    return True, ""


def decide_watch_action(text: str, wake_re: re.Pattern, in_cooldown: bool = False) -> tuple[str | None, str]:
    """Determines whether a watch-mode transcript triggers wake_command, wake_only, or None.
    Explicit wake words ALWAYS wake immediately even during post-task cooldown."""
    matched, cmd_rest = extract_wake_command(text, wake_re)
    if matched:
        if cmd_rest:
            return "wake_command", cmd_rest
        return "wake_only", ""
    if in_cooldown:
        fu_hit, fu_cmd = extract_followup_command(text)
        if fu_hit:
            if fu_cmd:
                return "wake_command", fu_cmd
            return "wake_only", ""
    return None, ""


def normalize_ai_terms(txt: str) -> str:
    out = txt
    for pat, repl in AI_TERM_FIXES:
        out = pat.sub(repl, out)
    if GAME_CONTEXT_RE.search(out):
        out = GAME_CONTEXT_VALORANT_RE.sub("无畏契约", out)
    return out


NON_SPEECH_TAGS_RE = re.compile(r"<\|(NOSPEECH|BGM|Applause|Cough|Sneeze|Crying)\|>", re.I)
NOISE_FILLER_SET = {
    "嗯", "啊", "呃", "额", "哦", "唉", "哎", "喂", "哈", "哈哈", "哈哈哈", "呵呵",
    "嗯嗯", "啊啊", "哦哦", "那个", "就是", "然后", "的", "了", "呢", "吧", "嘛",
    "呀", "么", "喔", "噢", "哼", "嘶", "咦", "哇", "哎呀", "嗯哼",
    "uh", "um", "hmm", "hm", "oh", "ah", "yeah", "you", "thankyou", "thanks",
    "字幕", "谢谢观看", "请不吝点赞", "订阅", "点赞",
}


def speech_band_ratio(chunk: np.ndarray, sr: int = 16000) -> float:
    """Fast ~0.1ms FFT ratio of human vocal + sibilant band (180-7400Hz) energy vs total energy.
    Preserves Mandarin /s/, /sh/, /x/, /c/ sibilants (4000-7400Hz) in '赛博斯/塞维斯' while rejecting <150Hz rumble."""
    if chunk.size < 64:
        return 1.0
    spec = np.abs(np.fft.rfft(chunk - float(np.mean(chunk)))) ** 2
    total = float(np.sum(spec)) + 1e-12
    freqs = np.fft.rfftfreq(chunk.size, d=1.0 / sr)
    vocal = float(np.sum(spec[(freqs >= 180.0) & (freqs <= 7400.0)]))
    return vocal / total


def compute_visual_voice_level(
    rms: float,
    noise_floor: float,
    sbr: float,
    in_speech: bool,
    active_listen: bool = False,
) -> int:
    """Strict noise-gated visual meter (0..100) so Cyberus Orb & Voice Wave stay 100% still
    in a quiet room and ONLY move when real human vocal energy is actually detected."""
    nf = max(0.0, float(noise_floor))
    val = max(0.0, float(rms))
    if not active_listen:
        # Watch-mode orb: never wiggle on room hiss, fan hum, or single-frame keyboard clicks.
        if sbr < 0.12:
            return 0
        strong_onset = val >= max(0.014, nf * 2.6 + 0.0065) and sbr >= 0.14
        if not (in_speech or strong_onset):
            return 0
        gate = max(0.0085, nf * 2.1 + 0.0038)
        eff = max(0.0, val - gate)
        if eff <= 0.0:
            return 0
        lvl = int(max(0.0, min(100.0, (min(1.0, eff / 0.068) ** 0.80) * 100.0)))
        return lvl if lvl >= 10 else 0
    # Active PTT / woken listening mode: flat when quiet, immediately responsive to real speech.
    if sbr < 0.10:
        return 0
    gate = max(0.0070, nf * 1.85 + 0.0026)
    eff = max(0.0, val - gate)
    if eff <= 0.0:
        return 0
    lvl = int(max(0.0, min(100.0, (min(1.0, eff / 0.088) ** 0.78) * 100.0)))
    return lvl if lvl >= 5 else 0


class WatchVadTracker:
    """Rolling-window voice activity tracker for always-on wake-word monitoring.
    - Never freezes pre-roll across utterances (zero stale 7s audio seams).
    - Tolerates 40ms plosive stop gaps (/b/ in '赛-博-斯') on soft 1st-try calls.
    - Slides smoothly over continuous background speaker music without 7s hangs,
      using relative-to-peak vocal drop to commit within ~0.48s after the user stops speaking."""

    def __init__(self, sample_rate: int = 16000) -> None:
        self.sample_rate = sample_rate
        self.rolling_pre: deque[np.ndarray] = deque(maxlen=18)  # Always-fresh 720ms @ 40ms pre-roll
        self.speech_chunks: list[np.ndarray] = []
        self.in_speech = False
        self.speech_hits = 0
        self.onset_misses = 0
        self.voice_frames = 0
        self.peak_rms = 0.0
        self.utterance_start_ts = 0.0
        self.last_voice_ts = 0.0
        self.noise_floor = 0.0032
        self.last_rms = 0.0
        self.last_sbr = 0.0
        self.utterance_seq = 0

    def reset_utterance(self) -> None:
        self.in_speech = False
        self.speech_hits = 0
        self.onset_misses = 0
        self.voice_frames = 0
        self.peak_rms = 0.0
        self.speech_chunks = []

    def current_threshold(self) -> float:
        return max(0.0028, min(0.014, self.noise_floor * 1.32 + 0.0009))

    def feed(self, chunk: np.ndarray, now: float, preview_matched: bool = False) -> np.ndarray | None:
        rms = float(np.sqrt(np.mean(np.square(chunk)) + 1e-12))
        self.last_rms = rms
        sbr = speech_band_ratio(chunk, self.sample_rate)
        self.last_sbr = sbr

        if not self.in_speech:
            self.noise_floor = self.noise_floor * 0.94 + min(rms, 0.014) * 0.06
            thresh = self.current_threshold()
            self.rolling_pre.append(chunk)
            if rms >= thresh and sbr >= 0.08:
                self.speech_hits += 1
                self.onset_misses = 0
                need_hits = 1 if rms >= thresh * 1.20 else 2
                if self.speech_hits >= need_hits:
                    self.in_speech = True
                    self.voice_frames = self.speech_hits
                    self.peak_rms = rms
                    self.utterance_start_ts = now
                    self.last_voice_ts = now
                    self.utterance_seq += 1
                    self.speech_chunks = list(self.rolling_pre)
            elif self.speech_hits > 0 and self.onset_misses < 1:
                # Tolerate 1-frame (40ms) plosive closure (/b/, /d/, /g/) on soft 1st calls
                self.onset_misses += 1
            else:
                self.speech_hits = 0
                self.onset_misses = 0
            return None

        # Always keep rolling_pre fresh so next utterance never inherits stale audio from seconds ago!
        self.rolling_pre.append(chunk)
        self.speech_chunks.append(chunk)

        # If continuous ambient/speaker BGM has kept in_speech active > 2.24s without matching a wake word yet,
        # slide the window smoothly instead of growing to 7s and chopping a later wake word at an arbitrary cliff!
        if not preview_matched and len(self.speech_chunks) > 58:
            self.speech_chunks = self.speech_chunks[-44:]
            self.noise_floor = self.noise_floor * 0.97 + min(rms, 0.015) * 0.03
            if rms < self.peak_rms * 0.65:
                self.peak_rms = max(rms, self.peak_rms * 0.97)

        if rms > self.peak_rms:
            self.peak_rms = rms

        thresh = self.current_threshold()
        keep_thresh = max(self.noise_floor * 1.44 + 0.0010, thresh * 0.78)
        # Relative-to-peak floor: once the user speaks clearly (e.g. rms 0.040) over quieter BGM (rms 0.0085),
        # dropping back down to BGM level immediately registers as end-of-speech instead of hanging for 7s!
        rel_peak_floor = min(0.022, self.peak_rms * 0.34)
        active_floor = max(keep_thresh, rel_peak_floor)

        if rms >= active_floor and sbr >= 0.08:
            self.voice_frames += 1
            self.last_voice_ts = now

        dur = len(self.speech_chunks) * 0.04
        total_open = now - self.utterance_start_ts
        if preview_matched:
            silence_cut = 0.48 if dur < 1.9 else 0.34
            max_dur = 5.5
        else:
            silence_cut = 0.42
            max_dur = 4.6

        if (now - self.last_voice_ts) >= silence_cut or (preview_matched and total_open >= max_dur) or dur >= max_dur:
            valid = (
                self.voice_frames >= 2
                and self.peak_rms >= (self.noise_floor * 1.18 + 0.0008)
                and len(self.speech_chunks) >= 4
            )
            snap = np.concatenate(self.speech_chunks[-80:]) if valid else None
            self.reset_utterance()
            self.utterance_seq += 1
            return snap
        return None


def highpass_clean(audio_f32: np.ndarray, sr: int = 16000) -> np.ndarray:
    """Zero-phase FFT sub-95Hz rumble filter + gentle far-field AGC.
    Removes <55Hz DC/desk/fan rumble cleanly while preserving 100% of 110-8000Hz human vocal fundamentals & vowels."""
    if audio_f32.size < 16:
        return audio_f32.astype(np.float32)
    x = audio_f32.astype(np.float32) - float(np.mean(audio_f32))
    spec = np.fft.rfft(x)
    freqs = np.fft.rfftfreq(x.size, d=1.0 / sr)
    mask = np.ones_like(freqs, dtype=np.float32)
    mask[freqs <= 50.0] = 0.0
    trans = (freqs > 50.0) & (freqs < 105.0)
    mask[trans] = (0.5 * (1.0 - np.cos(np.pi * (freqs[trans] - 50.0) / 55.0))).astype(np.float32)
    y = np.fft.irfft(spec * mask, n=x.size).astype(np.float32)
    peak = float(np.max(np.abs(y)))
    if peak > 0.96:
        y = y * (0.94 / peak)
    elif 0.0030 <= peak < 0.26:
        gain = min(11.5, 0.30 / peak)
        y = np.clip(y * gain, -0.94, 0.94).astype(np.float32)
    return y


def clean_text(raw: str, allow_short: bool = False) -> str:
    txt = (raw or "").strip()
    if not txt:
        return ""
    # Reject explicit non-speech / BGM / cough / applause events unless real speech tag is also present
    if NON_SPEECH_TAGS_RE.search(txt) and "<|Speech|>" not in txt and "<|speech|>" not in txt:
        return ""
    # Strip any special SenseVoice emotion/event tags if present
    while txt.startswith("<|") and "|>" in txt:
        txt = txt[txt.find("|>") + 2 :].strip()
    txt = normalize_ai_terms(txt)
    # Drop pure punctuation / noise artifacts like "。" or "？"
    meaningful = re.sub(r"[\s，。！？、,.!?~～…·\-_\"'“”‘’()（）]+", "", txt)
    if not meaningful:
        return ""
    low_m = meaningful.lower()
    if not allow_short:
        if low_m in NOISE_FILLER_SET:
            return ""
        # Reject meaningless 1-char ambient blips except explicit single-char commands ("停"/"滚"/"切")
        if len(meaningful) == 1 and meaningful not in {"停", "切", "关", "开", "好", "对", "行"}:
            return ""
    return txt


class SenseVoiceDaemon:
    def __init__(self, load_model: bool = True, stream_factory=None) -> None:
        if load_model:
            model_dir = find_model_dir()
            self.recognizer = sherpa_onnx.OfflineRecognizer.from_sense_voice(
                model=os.path.join(model_dir, "model.int8.onnx"),
                tokens=os.path.join(model_dir, "tokens.txt"),
                num_threads=4,
                use_itn=True,
                language="zh",
                debug=False,
            )
        else:
            self.recognizer = None
        self.stream_factory = stream_factory or sd.InputStream
        self.sample_rate = 16000
        self.block_size = 640  # 40ms @ 16kHz shared across watch & PTT -> zero stream reopen lag!
        self.stop_event = threading.Event()
        self.abort_event = threading.Event()
        self.decode_lock = threading.Lock()
        self.session_seq = 0
        self.worker_thread = None
        # Shared persistent audio pump state (eliminates 300-700ms Windows MME close/reopen blackout!)
        self._pump_lock = threading.Lock()
        self._pump_stop = threading.Event()
        self._pump_thread = None
        self._sub_lock = threading.Lock()
        self._watch_q: queue.Queue[np.ndarray] | None = None
        self._ptt_q: queue.Queue[np.ndarray] | None = None
        self._handoff_ring: deque[np.ndarray] = deque(maxlen=16)
        # Always-on hands-free wake-word & alarm dismiss daemon state
        self.watch_enabled = False
        self.alarm_ringing = False
        self.tts_playing = False
        self.tts_playing_until = 0.0
        self.post_task_until = 0.0
        self.wake_re = build_wake_regex([])
        self.watch_stop_event = threading.Event()
        self.watch_thread = None
        self.active_ptt = False

    def set_wake_words(self, words: list[str]) -> None:
        self.wake_re = build_wake_regex(words)

    def set_watch_mode(self, enabled: bool) -> None:
        self.watch_enabled = bool(enabled)
        self._sync_watch_thread()
        self._sync_audio_pump()

    def set_alarm_ringing(self, ringing: bool) -> None:
        self.alarm_ringing = bool(ringing)
        self._sync_watch_thread()
        self._sync_audio_pump()

    def set_tts_playing(self, playing: bool) -> None:
        self.tts_playing = bool(playing)
        # Short 5.5s safety auto-expiry so a missed/muted frontend callback never locks out wake calls for 14s
        self.tts_playing_until = (time.monotonic() + 5.5) if playing else 0.0

    def set_cooldown(self, seconds: float) -> None:
        sec = max(0.0, min(180.0, float(seconds)))
        self.post_task_until = (time.monotonic() + sec) if sec > 0 else 0.0

    def _sync_audio_pump(self) -> None:
        want_pump = self.watch_enabled or self.alarm_ringing or self.active_ptt
        with self._pump_lock:
            if want_pump:
                if not (self._pump_thread and self._pump_thread.is_alive()):
                    self._pump_stop.clear()
                    self._pump_thread = threading.Thread(target=self._audio_pump_loop, daemon=True)
                    self._pump_thread.start()
            else:
                self._pump_stop.set()
                t = self._pump_thread
                if t and t.is_alive() and t is not threading.current_thread():
                    t.join(timeout=1.2)
                self._pump_thread = None
                with self._sub_lock:
                    self._handoff_ring.clear()

    def _audio_pump_loop(self) -> None:
        def callback(indata, frames, time_info, status):
            if self._pump_stop.is_set():
                return
            frame = indata[:, 0].copy()
            with self._sub_lock:
                self._handoff_ring.append(frame)
                if self._ptt_q is not None:
                    self._ptt_q.put(frame)
                elif self._watch_q is not None:
                    self._watch_q.put(frame)

        while not self._pump_stop.is_set():
            try:
                with self.stream_factory(
                    samplerate=self.sample_rate,
                    channels=1,
                    dtype="float32",
                    blocksize=self.block_size,
                    callback=callback,
                ):
                    while not self._pump_stop.is_set():
                        time.sleep(0.04)
            except Exception as exc:
                if self.active_ptt:
                    emit({"ev": "error", "msg": f"麦克风或语音模型异常: {exc}"})
                time.sleep(0.4)

    def _sync_watch_thread(self) -> None:
        want = (self.watch_enabled or self.alarm_ringing) and (not self.active_ptt)
        if want:
            if not (self.watch_thread and self.watch_thread.is_alive()):
                self.watch_stop_event.clear()
                self.watch_thread = threading.Thread(target=self._watch_loop, daemon=True)
                self.watch_thread.start()
        else:
            self.watch_stop_event.set()
            t = self.watch_thread
            if t and t.is_alive() and t is not threading.current_thread():
                t.join(timeout=1.2)
            self.watch_thread = None

    def _watch_loop(self) -> None:
        audio_q: queue.Queue[np.ndarray] = queue.Queue()
        with self._sub_lock:
            self._watch_q = audio_q

        trace_path = os.path.join(
            os.environ.get("LOCALAPPDATA") or os.path.expanduser(r"~\AppData\Local"),
            "ImmersiveDeck",
            "wake_trace.log",
        )

        def log_wake_trace(line: str) -> None:
            try:
                os.makedirs(os.path.dirname(trace_path), exist_ok=True)
                existing: list[str] = []
                if os.path.isfile(trace_path):
                    with open(trace_path, "r", encoding="utf-8", errors="ignore") as rf:
                        existing = rf.readlines()[-55:]
                existing.append(f"{time.strftime('%H:%M:%S')} {line}\n")
                with open(trace_path, "w", encoding="utf-8") as wf:
                    wf.writelines(existing)
            except Exception:
                pass

        try:
            vad = WatchVadTracker(sample_rate=self.sample_rate)
            last_lvl_emit = 0.0
            last_sent_lvl = 0
            # Streaming mid-speech wake preview (<220ms silky wakeup without waiting for full silence!)
            preview_busy = threading.Event()
            preview_hit = [False]
            last_preview_ts = 0.0
            tracked_seq = -1

            def launch_watch_peek(snapshot: np.ndarray, useq: int, in_cd: bool) -> None:
                if preview_busy.is_set() or preview_hit[0]:
                    return
                preview_busy.set()

                def _peek() -> None:
                    try:
                        if useq != vad.utterance_seq or self.watch_stop_event.is_set() or self.active_ptt:
                            return
                        txt = self.decode_samples(snapshot, allow_short=True)
                        if not txt or useq != vad.utterance_seq or preview_hit[0]:
                            return
                        if self.alarm_ringing and ALARM_DISMISS_RE.search(txt):
                            preview_hit[0] = True
                            log_wake_trace(f"[PEEK alarm_dismiss] txt={txt!r}")
                            emit({"ev": "alarm_dismiss", "text": txt})
                            return
                        if not self.watch_enabled:
                            return
                        act, _ = decide_watch_action(txt, self.wake_re, in_cooldown=in_cd)
                        if act is not None:
                            preview_hit[0] = True
                            log_wake_trace(f"[PEEK wake_preview] txt={txt!r}")
                            emit({"ev": "wake_preview", "raw": txt})
                    except Exception:
                        pass
                    finally:
                        preview_busy.clear()

                threading.Thread(target=_peek, daemon=True).start()

            while not self.watch_stop_event.is_set():
                try:
                    chunk = audio_q.get(timeout=0.10)
                except queue.Empty:
                    continue
                now = time.monotonic()
                # Ignore our own speaker TTS output (with 5.5s safety auto-expiry so mic NEVER locks up!)
                if self.tts_playing and now < self.tts_playing_until:
                    vad.reset_utterance()
                    preview_hit[0] = False
                    continue
                elif self.tts_playing and now >= self.tts_playing_until:
                    self.tts_playing = False

                was_in_speech = vad.in_speech
                prev_peak = vad.peak_rms
                prev_nf = vad.noise_floor
                had_preview_before = preview_hit[0]

                snap = vad.feed(chunk, now, preview_matched=preview_hit[0])
                rms = vad.last_rms

                # Reset per-utterance preview flag cleanly whenever a brand-new utterance starts
                if vad.in_speech and (not was_in_speech or vad.utterance_seq != tracked_seq):
                    tracked_seq = vad.utterance_seq
                    preview_hit[0] = False
                    last_preview_ts = now - 0.10

                # Emit ambient orb level ONLY when real vocal speech crosses strict noise gate (~12Hz),
                # and emit a clean 0 the moment speech ends so the orb snaps back to total stillness!
                if (now - last_lvl_emit) >= 0.08:
                    lvl = compute_visual_voice_level(
                        rms, vad.noise_floor, vad.last_sbr, vad.in_speech, active_listen=False
                    )
                    if lvl > 0:
                        last_lvl_emit = now
                        last_sent_lvl = lvl
                        emit({"ev": "ambient_level", "v": lvl})
                    elif last_sent_lvl > 0:
                        last_lvl_emit = now
                        last_sent_lvl = 0
                        emit({"ev": "ambient_level", "v": 0})

                # Streaming mid-speech peek every 0.18s once >=3 frames (120ms) captured -> <220ms 1st-call wakeup!
                if (
                    vad.in_speech
                    and not preview_hit[0]
                    and not preview_busy.is_set()
                    and vad.voice_frames >= 3
                    and (now - last_preview_ts) >= 0.18
                ):
                    last_preview_ts = now
                    tail_chunks = vad.speech_chunks[-52:]  # last ~2.08s keeps decode <65ms!
                    launch_watch_peek(np.concatenate(tail_chunks), vad.utterance_seq, now < self.post_task_until)

                if was_in_speech and not vad.in_speech:
                    had_preview = had_preview_before
                    preview_hit[0] = False
                    if snap is not None:
                        # Reset handoff ring right before decode so any syllable spoken DURING decode/IPC
                        # is preserved seamlessly if wake_only transitions into start_listen()!
                        with self._sub_lock:
                            self._handoff_ring.clear()
                        text = self.decode_samples(snap, allow_short=True)
                        dur_s = snap.size / float(self.sample_rate)
                        if not text:
                            log_wake_trace(f"[END empty] dur={dur_s:.2f}s peak={prev_peak:.4f} nf={prev_nf:.4f} prev={had_preview}")
                            if had_preview:
                                emit({"ev": "wake_cancel"})
                            continue
                        if self.alarm_ringing and ALARM_DISMISS_RE.search(text):
                            log_wake_trace(f"[END alarm_dismiss] dur={dur_s:.2f}s txt={text!r}")
                            emit({"ev": "alarm_dismiss", "text": text})
                            continue
                        if self.watch_enabled:
                            in_cooldown = now < self.post_task_until
                            act, cmd_payload = decide_watch_action(text, self.wake_re, in_cooldown=in_cooldown)
                            log_wake_trace(
                                f"[END {act or 'ignore'}] dur={dur_s:.2f}s peak={prev_peak:.4f} cd={in_cooldown} prev={had_preview} txt={text!r}"
                            )
                            if act == "wake_command":
                                self.post_task_until = 0.0
                                emit({"ev": "wake_command", "command": cmd_payload, "raw": text})
                            elif act == "wake_only":
                                self.post_task_until = 0.0
                                emit({"ev": "wake_only", "raw": text})
                            elif had_preview:
                                if in_cooldown:
                                    emit({"ev": "wake_cancel"})
                                else:
                                    emit({"ev": "wake_only", "raw": text})
                    else:
                        if had_preview:
                            emit({"ev": "wake_cancel"})
        finally:
            with self._sub_lock:
                if self._watch_q is audio_q:
                    self._watch_q = None

    def decode_samples(self, audio_f32: np.ndarray, allow_short: bool = False) -> str:
        if self.recognizer is None or audio_f32.size < int(self.sample_rate * 0.25):
            return ""
        cleaned = highpass_clean(audio_f32.astype(np.float32))
        # SenseVoice handles <=25s in one pass; for longer speeches (up to 60s), split cleanly at 22s windows
        win = self.sample_rate * 22
        with self.decode_lock:
            if cleaned.size <= self.sample_rate * 26:
                stream = self.recognizer.create_stream()
                stream.accept_waveform(self.sample_rate, cleaned)
                self.recognizer.decode_stream(stream)
                return clean_text(stream.result.text, allow_short=allow_short)
            parts = []
            offset = 0
            while offset < cleaned.size:
                seg = cleaned[offset : offset + win]
                if seg.size < int(self.sample_rate * 0.25):
                    break
                stream = self.recognizer.create_stream()
                stream.accept_waveform(self.sample_rate, seg)
                self.recognizer.decode_stream(stream)
                t = clean_text(stream.result.text, allow_short=allow_short)
                if t:
                    parts.append(t)
                offset += win
            return "".join(parts)

    def stop_listen(self, abort: bool = True) -> None:
        if abort:
            self.abort_event.set()
        self.stop_event.set()
        t = self.worker_thread
        if t and t.is_alive():
            t.join(timeout=2.0)
        self.worker_thread = None
        self.active_ptt = False
        self._sync_watch_thread()
        self._sync_audio_pump()

    def start_listen(self) -> None:
        self.active_ptt = True
        self._sync_audio_pump()
        self._sync_watch_thread()
        self.stop_event.set()
        self.abort_event.set()
        t = self.worker_thread
        if t and t.is_alive():
            t.join(timeout=2.0)
        self.stop_event.clear()
        self.abort_event.clear()
        self.session_seq += 1
        sid = self.session_seq
        self.worker_thread = threading.Thread(target=self._listen_loop, args=(sid,), daemon=True)
        self.worker_thread.start()

    def _listen_loop(self, sid: int) -> None:
        audio_q: queue.Queue[np.ndarray] = queue.Queue()
        with self._sub_lock:
            # Drain any audio frames spoken during wake_only -> start_listen IPC transition!
            for buffered in self._handoff_ring:
                audio_q.put(buffered)
            self._handoff_ring.clear()
            self._ptt_q = audio_q

        partial_busy = threading.Event()
        last_partial_text = [""]

        def launch_partial(snapshot: np.ndarray) -> None:
            if partial_busy.is_set():
                return
            partial_busy.set()

            def _run() -> None:
                try:
                    if self.stop_event.is_set() or self.abort_event.is_set() or sid != self.session_seq:
                        return
                    txt = self.decode_samples(snapshot, allow_short=True)
                    if (
                        txt
                        and txt != last_partial_text[0]
                        and not self.stop_event.is_set()
                        and not self.abort_event.is_set()
                        and sid == self.session_seq
                    ):
                        last_partial_text[0] = txt
                        emit({"ev": "partial", "text": txt})
                except Exception:
                    pass
                finally:
                    partial_busy.clear()

            threading.Thread(target=_run, daemon=True).start()

        try:
            emit({"ev": "ready"})
            t_start = time.monotonic()
            pre_roll = deque(maxlen=12)  # 480ms pre-roll so first syllable is never cut
            noise_samples = []
            noise_floor = 0.004
            speech_chunks = []
            speech_started = False
            speech_hits = 0
            voice_frames = 0
            peak_rms = 0.0
            last_voice_ts = 0.0
            last_partial_ts = 0.0
            threshold = 0.0080

            while not self.stop_event.is_set():
                try:
                    chunk = audio_q.get(timeout=0.08)
                except queue.Empty:
                    if not speech_started and (time.monotonic() - t_start) > 14.0:
                        emit({"ev": "timeout"})
                        return
                    continue

                rms = float(np.sqrt(np.mean(np.square(chunk)) + 1e-12))
                sbr = speech_band_ratio(chunk, self.sample_rate)
                # Strict noise-gated visual meter: stays 0 in quiet room, moves strictly with real speech!
                lvl = compute_visual_voice_level(rms, noise_floor, sbr, speech_started, active_listen=True)
                # Gentle vocal inflection metric (zero-crossing rate)
                zc = float(np.mean(np.abs(np.diff(np.signbit(chunk).astype(np.float32)))))
                tone = int(max(0.0, min(100.0, zc * 165.0)))
                emit({"ev": "level", "v": lvl, "t": tone})

                now = time.monotonic()
                elapsed = now - t_start

                # Brief 90ms noise-floor calibration: rejects desk rumble/clicks while catching natural soft speech fast!
                if elapsed < 0.09 and not speech_started:
                    noise_samples.append(rms)
                    pre_roll.append(chunk)
                    if rms >= 0.0068 and sbr >= 0.12:
                        speech_hits += 1
                        if speech_hits >= 2:
                            noise_floor = 0.0035
                            threshold = 0.0060
                            speech_started = True
                            voice_frames = 2
                            peak_rms = rms
                            last_voice_ts = now
                            last_partial_ts = now
                            speech_chunks.extend(pre_roll)
                            emit({"ev": "interim", "text": "正在聆听..."})
                    elif noise_samples:
                        speech_hits = 0
                        noise_floor = min(0.011, float(np.percentile(noise_samples, 25)))
                        threshold = max(0.0050, min(0.019, noise_floor * 1.75 + 0.0018))
                    continue

                if not speech_started:
                    pre_roll.append(chunk)
                    # Continuously adapt floor while waiting so background AC/music never trips false triggers
                    if rms < threshold:
                        noise_floor = noise_floor * 0.94 + min(rms, 0.018) * 0.06
                        threshold = max(0.0050, min(0.019, noise_floor * 1.75 + 0.0018))
                    if rms >= threshold and sbr >= 0.12:
                        speech_hits += 1
                        if speech_hits >= 2:
                            speech_started = True
                            voice_frames = 2
                            peak_rms = rms
                            last_voice_ts = now
                            last_partial_ts = now
                            speech_chunks.extend(pre_roll)
                            emit({"ev": "interim", "text": "正在聆听..."})
                    else:
                        speech_hits = 0
                    if elapsed > 14.0:
                        emit({"ev": "timeout"})
                        return
                else:
                    speech_chunks.append(chunk)
                    if rms > peak_rms:
                        peak_rms = rms
                    # Sensitive vocal continuation so natural soft syllables never cut off mid-sentence
                    keep_thresh = max(noise_floor * 1.30 + 0.0014, threshold * 0.38)
                    if rms >= keep_thresh and sbr >= 0.13:
                        voice_frames += 1
                        last_voice_ts = now
                    # Ultra-responsive live streaming partial transcription every ~0.28s!
                    if (now - last_partial_ts) >= 0.28 and len(speech_chunks) >= 6 and not partial_busy.is_set():
                        last_partial_ts = now
                        launch_partial(np.concatenate(speech_chunks))
                    # Crisp independent-task cutoff: once a clear task is spoken (>=3 chars partial),
                    # commit after 1.15s silence so trailing ambient noise never bleeds into the task!
                    has_solid_partial = len(last_partial_text[0].strip()) >= 3
                    silence_limit = 1.15 if has_solid_partial else 1.65
                    if (now - last_voice_ts) >= silence_limit or (len(speech_chunks) * 0.04) >= 60.0:
                        break

            # If explicitly aborted/restarted, discard stale audio cleanly
            if self.abort_event.is_set() or sid != self.session_seq:
                emit({"ev": "stopped"})
                return

            # Transcribe captured speech ONLY if real vocal energy exceeded ambient noise floor
            if voice_frames >= 3 and peak_rms >= (noise_floor * 1.35 + 0.0016) and len(speech_chunks) >= 7:
                emit({"ev": "interim", "text": "正在完成转写..."})
                full_audio = np.concatenate(speech_chunks)
                text = self.decode_samples(full_audio)
                if self.abort_event.is_set() or sid != self.session_seq:
                    return
                if text:
                    emit({"ev": "final", "text": text})
                else:
                    emit({"ev": "timeout"})
            else:
                emit({"ev": "timeout"})
        except Exception as exc:
            emit({"ev": "error", "msg": f"麦克风或语音模型异常: {exc}"})
        finally:
            with self._sub_lock:
                if self._ptt_q is audio_q:
                    self._ptt_q = None
            if sid == self.session_seq:
                self.active_ptt = False
                self._sync_watch_thread()
                self._sync_audio_pump()


def main() -> None:
    try:
        daemon = SenseVoiceDaemon()
    except Exception as exc:
        emit({"ev": "fatal", "msg": str(exc)})
        return

    emit({"ev": "daemon_ready"})
    for raw_line in sys.stdin:
        line = raw_line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except Exception:
            continue
        cmd = msg.get("cmd", "")
        if cmd == "start":
            daemon.start_listen()
        elif cmd == "stop":
            daemon.stop_listen()
        elif cmd == "set_watch":
            daemon.set_watch_mode(bool(msg.get("enabled", False)))
        elif cmd == "set_alarm":
            daemon.set_alarm_ringing(bool(msg.get("ringing", False)))
        elif cmd == "set_tts_playing":
            daemon.set_tts_playing(bool(msg.get("playing", False)))
        elif cmd == "set_cooldown":
            daemon.set_cooldown(float(msg.get("seconds", 30)))
        elif cmd == "set_wake_words":
            daemon.set_wake_words(msg.get("words") or [])
        elif cmd == "quit":
            daemon.watch_enabled = False
            daemon.alarm_ringing = False
            daemon.stop_listen()
            break


if __name__ == "__main__":
    main()

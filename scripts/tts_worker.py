import asyncio
import hashlib
import json
import os
import sys
import threading
import urllib.error
import urllib.request

import edge_tts

sys.stdout.reconfigure(encoding="utf-8")
sys.stdin.reconfigure(encoding="utf-8")

OUT_LOCK = threading.Lock()


def emit(obj: dict) -> None:
    with OUT_LOCK:
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()


def cache_path_for(
    cache_dir: str,
    voice: str,
    rate: str,
    pitch: str,
    text: str,
    provider: str = "edge",
    model: str = "",
    ref_id: str = "",
) -> str:
    # Include gain profile tag for SiliconFlow so quiet v1 (-24 dBFS) caches auto-upgrade to broadcast loudness
    gain_tag = "g7.0" if provider == "siliconflow" else "g0"
    sig = f"{provider}|{model}|{ref_id}|{gain_tag}|{voice}|{rate}|{pitch}|{text}"
    digest = hashlib.sha1(sig.encode("utf-8")).hexdigest()[:20]
    return os.path.join(cache_dir, f"tts_{digest}.mp3")


def _http_tts_fetch(provider: str, api_key: str, model: str, ref_id: str, text: str) -> tuple[bytes | None, str]:
    """Synthesizes expressive MP3 audio via Fish Audio (supports free `s3-pro-free`!) or SiliconFlow CosyVoice2/IndexTTS."""
    try:
        if provider == "fish":
            url = "https://api.fish.audio/v1/tts"
            use_model = (model or "s3-pro-free").strip() or "s3-pro-free"
            body_obj = {
                "text": text,
                "format": "mp3",
                "mp3_bitrate": 128,
                "latency": "balanced",
            }
            if ref_id:
                body_obj["reference_id"] = ref_id
            headers = {
                "Authorization": f"Bearer {api_key}",
                "Content-Type": "application/json",
                "model": use_model,
                "User-Agent": "ImmersiveDeck/1.0",
            }
            req = urllib.request.Request(
                url,
                data=json.dumps(body_obj, ensure_ascii=False).encode("utf-8"),
                headers=headers,
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=14) as resp:
                data = resp.read()
                if data and len(data) > 256:
                    return data, ""
                return None, "Fish Audio 返回音频为空"
        elif provider == "siliconflow":
            url = "https://api.siliconflow.cn/v1/audio/speech"
            use_model = (model or "FunAudioLLM/CosyVoice2-0.5B").strip() or "FunAudioLLM/CosyVoice2-0.5B"
            use_voice = (ref_id or f"{use_model}:bella").strip()
            if ":" not in use_voice and not use_voice.startswith("speech:"):
                use_voice = f"{use_model}:{use_voice}"
            body_obj = {
                "model": use_model,
                "input": text,
                "voice": use_voice,
                "response_format": "mp3",
                "speed": 1.0,
                "gain": 7.0,
            }
            headers = {
                "Authorization": f"Bearer {api_key}",
                "Content-Type": "application/json",
                "User-Agent": "ImmersiveDeck/1.0",
            }
            req = urllib.request.Request(
                url,
                data=json.dumps(body_obj, ensure_ascii=False).encode("utf-8"),
                headers=headers,
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=14) as resp:
                data = resp.read()
                if data and len(data) > 256:
                    return data, ""
                return None, "硅基流动返回音频为空"
    except urllib.error.HTTPError as e:
        detail = ""
        try:
            detail = e.read().decode("utf-8", errors="ignore")[:120]
        except Exception:
            pass
        return None, f"{provider} HTTP {e.code}: {detail}"
    except Exception as e:
        return None, f"{provider} 网络异常: {str(e)[:100]}"
    return None, ""


async def synthesize_file(
    cache_dir: str,
    text: str,
    voice: str,
    rate: str,
    pitch: str,
    tag: str,
    provider: str = "edge",
    api_key: str = "",
    model: str = "",
    ref_id: str = "",
) -> str | None:
    os.makedirs(cache_dir, exist_ok=True)
    use_cloud = provider in ("fish", "siliconflow") and bool(api_key.strip())
    eff_provider = provider if use_cloud else "edge"
    out_mp3 = cache_path_for(cache_dir, voice, rate, pitch, text, eff_provider, model, ref_id)
    if os.path.isfile(out_mp3) and os.path.getsize(out_mp3) > 256:
        return out_mp3

    tmp_mp3 = out_mp3 + f".{tag}.tmp"
    if use_cloud:
        audio_bytes, err = await asyncio.to_thread(_http_tts_fetch, provider, api_key.strip(), model, ref_id, text)
        if audio_bytes:
            try:
                with open(tmp_mp3, "wb") as f:
                    f.write(audio_bytes)
                try:
                    os.replace(tmp_mp3, out_mp3)
                except Exception:
                    out_mp3 = tmp_mp3
                return out_mp3
            except Exception:
                pass
        elif err:
            emit({"ev": "provider_warn", "msg": err})
        # Seamless fallback to free edge-tts so Cyberus NEVER goes silent!
        out_mp3 = cache_path_for(cache_dir, voice, rate, pitch, text, "edge", "", "")
        if os.path.isfile(out_mp3) and os.path.getsize(out_mp3) > 256:
            return out_mp3
        tmp_mp3 = out_mp3 + f".{tag}.fb.tmp"

    try:
        kwargs = {"text": text, "voice": voice, "rate": rate}
        if pitch and pitch != "+0Hz" and pitch != "0Hz":
            kwargs["pitch"] = pitch
        comm = edge_tts.Communicate(**kwargs)
        await comm.save(tmp_mp3)
        if os.path.isfile(tmp_mp3) and os.path.getsize(tmp_mp3) > 256:
            try:
                os.replace(tmp_mp3, out_mp3)
            except Exception:
                out_mp3 = tmp_mp3
            return out_mp3
    except Exception:
        pass
    try:
        if os.path.isfile(tmp_mp3):
            os.remove(tmp_mp3)
    except Exception:
        pass
    return None


def split_first_clause(text: str) -> tuple[str, str]:
    """Splits long replies (>18 chars) at the first natural punctuation clause so clause 1
    starts playing in ~350ms while clause 2 synthesizes concurrently in parallel!"""
    s = (text or "").strip()
    if len(s) <= 18:
        return s, ""
    for i, ch in enumerate(s):
        if i >= 6 and ch in "，。！？；,.!?;":
            head = s[: i + 1].strip()
            tail = s[i + 1 :].strip()
            if len(tail) >= 4:
                return head, tail
    return s, ""


async def synthesize_one(cache_dir: str, req: dict, latest_seq: list[int], my_seq: int) -> None:
    gen = int(req.get("gen", 0) or 0)
    text = str(req.get("text", "")).strip()
    voice = str(req.get("voice", "zh-CN-YunyangNeural")).strip() or "zh-CN-YunyangNeural"
    rate = str(req.get("rate", "+10%")).strip() or "+10%"
    pitch = str(req.get("pitch", "+0Hz")).strip() or "+0Hz"
    provider = str(req.get("provider", "edge")).strip().lower() or "edge"
    api_key = str(req.get("api_key", "")).strip()
    model = str(req.get("model", "")).strip()
    ref_id = str(req.get("ref_id", "")).strip()
    if not text:
        return

    # Cloud emotional TTS engines sound far more natural with full-sentence prosody (no mid-sentence split!)
    head, tail = ("", "") if provider in ("fish", "siliconflow") and api_key else split_first_clause(text)
    if tail:
        t_head = asyncio.create_task(synthesize_file(cache_dir, head, voice, rate, pitch, f"{my_seq}_a", provider, api_key, model, ref_id))
        t_tail = asyncio.create_task(synthesize_file(cache_dir, tail, voice, rate, pitch, f"{my_seq}_b", provider, api_key, model, ref_id))
        p_head = await t_head
        if my_seq < latest_seq[0]:
            t_tail.cancel()
            return
        if p_head:
            emit({"ev": "ready", "gen": gen, "path": p_head})
            p_tail = await t_tail
            if p_tail and my_seq >= latest_seq[0]:
                emit({"ev": "ready_next", "gen": gen, "path": p_tail})
            return
        t_tail.cancel()

    out_mp3 = await synthesize_file(cache_dir, text, voice, rate, pitch, str(my_seq), provider, api_key, model, ref_id)
    if my_seq < latest_seq[0]:
        return
    if out_mp3:
        emit({"ev": "ready", "gen": gen, "path": out_mp3})
        # Prune old loose cache files above 160 entries (keep voice packs intact)
        try:
            files = [
                os.path.join(cache_dir, f)
                for f in os.listdir(cache_dir)
                if f.startswith("tts_") and f.endswith(".mp3")
            ]
            if len(files) > 160:
                files.sort(key=lambda p: os.path.getmtime(p))
                for old in files[:-120]:
                    try:
                        os.remove(old)
                    except Exception:
                        pass
        except Exception:
            pass
    else:
        emit({"ev": "fallback", "gen": gen, "text": text})


async def download_voice_pack(cache_dir: str, req: dict) -> None:
    pack_id = str(req.get("pack_id", "")).strip()
    voice = str(req.get("voice", "zh-CN-YunyangNeural")).strip()
    rate = str(req.get("rate", "+10%")).strip()
    pitch = str(req.get("pitch", "+0Hz")).strip()
    phrases = [str(p).strip() for p in (req.get("phrases") or []) if str(p).strip()]
    if not pack_id or not phrases:
        return

    pack_dir = os.path.join(cache_dir, "packs", pack_id)
    os.makedirs(pack_dir, exist_ok=True)
    ok_count = 0
    total = len(phrases)
    for idx, phrase in enumerate(phrases, start=1):
        res = await synthesize_file(cache_dir, phrase, voice, rate, pitch, f"pack_{pack_id}_{idx}")
        if res:
            ok_count += 1
        emit({"ev": "pack_progress", "pack_id": pack_id, "done": idx, "total": total, "ok": ok_count})

    marker = os.path.join(pack_dir, "ready.json")
    try:
        with open(marker, "w", encoding="utf-8") as f:
            json.dump({"pack_id": pack_id, "voice": voice, "cached_phrases": ok_count}, f, ensure_ascii=False)
    except Exception:
        pass
    emit({"ev": "pack_ready", "pack_id": pack_id, "cached_phrases": ok_count, "total": total})


async def main_async(cache_dir: str) -> None:
    loop = asyncio.get_running_loop()
    queue: asyncio.Queue = asyncio.Queue()
    latest_seq = [0]

    def stdin_reader() -> None:
        for raw in sys.stdin:
            line = raw.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except Exception:
                continue
            if msg.get("cmd") == "quit":
                loop.call_soon_threadsafe(queue.put_nowait, None)
                return
            if msg.get("cmd") not in ("download_pack", "prewarm"):
                latest_seq[0] += 1
                msg["_seq"] = latest_seq[0]
            loop.call_soon_threadsafe(queue.put_nowait, msg)
        loop.call_soon_threadsafe(queue.put_nowait, None)

    threading.Thread(target=stdin_reader, daemon=True).start()
    emit({"ev": "daemon_ready"})

    while True:
        item = await queue.get()
        if item is None:
            break
        cmd = item.get("cmd")
        if cmd == "download_pack":
            await download_voice_pack(cache_dir, item)
            continue
        if cmd == "prewarm":
            phrases = [str(p).strip() for p in (item.get("phrases") or []) if str(p).strip()]
            voice = str(item.get("voice", "zh-CN-YunyangNeural")).strip() or "zh-CN-YunyangNeural"
            rate = str(item.get("rate", "+10%")).strip() or "+10%"
            pitch = str(item.get("pitch", "+0Hz")).strip() or "+0Hz"
            provider = str(item.get("provider", "edge")).strip().lower() or "edge"
            api_key = str(item.get("api_key", "")).strip()
            model = str(item.get("model", "")).strip()
            ref_id = str(item.get("ref_id", "")).strip()
            if phrases:
                await asyncio.gather(
                    *(
                        synthesize_file(
                            cache_dir, p, voice, rate, pitch, f"warm_{idx}", provider, api_key, model, ref_id
                        )
                        for idx, p in enumerate(phrases)
                    ),
                    return_exceptions=True,
                )
            continue
        my_seq = int(item.get("_seq", 0) or 0)
        if my_seq < latest_seq[0]:
            continue
        await synthesize_one(cache_dir, item, latest_seq, my_seq)


def main() -> None:
    cache_dir = (
        sys.argv[1]
        if len(sys.argv) > 1 and sys.argv[1]
        else os.path.join(os.environ.get("LOCALAPPDATA", "."), "ImmersiveDeck", "assets", "tts_cache")
    )
    asyncio.run(main_async(cache_dir))


if __name__ == "__main__":
    main()

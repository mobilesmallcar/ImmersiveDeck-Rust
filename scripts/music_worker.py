import json
import re
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request

sys.stdout.reconfigure(encoding="utf-8")

PS_SMTC_LOOP = r"""[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$cachedSess = $null
$cachedTitle = ''
$cachedArtist = ''
$cachedAppId = ''
$lastPlaying = $null
$tick = 0
while ($true) {
    $isPlaying = $false
    $emitted = $false
    $tick = ($tick + 1) % 60
    try {
        # Fast path (<0.5ms synchronous!) on cached session to detect Spacebar Play/Pause in <=100ms!
        $needFullScan = ($null -eq $cachedSess) -or (($tick % 4) -eq 0)
        if (-not $needFullScan) {
            try {
                $infFast = $cachedSess.GetPlaybackInfo()
                $nowPlaying = ($infFast.PlaybackStatus.ToString() -eq 'Playing')
                if ($nowPlaying -ne $lastPlaying -or ($tick % 2) -eq 0) {
                    $tl = $cachedSess.GetTimelineProperties()
                    $pos = $tl.Position.TotalSeconds
                    $dur = $tl.EndTime.TotalSeconds
                    if ($nowPlaying -and $tl.LastUpdatedTime.Year -gt 2000) {
                        $drift = ([DateTimeOffset]::UtcNow - $tl.LastUpdatedTime).TotalSeconds
                        if ($drift -gt 0 -and $drift -lt 12) { $pos = $pos + $drift }
                    }
                    if ($dur -gt 0 -and $pos -gt $dur) { $pos = $dur }
                    $lastPlaying = $nowPlaying
                    $isPlaying = $nowPlaying
                    $obj = @{
                        active = $true
                        title = $cachedTitle
                        artist = $cachedArtist
                        playing = $nowPlaying
                        pos = [Math]::Round($pos, 3)
                        dur = [Math]::Round($dur, 2)
                    }
                    Write-Output ($obj | ConvertTo-Json -Compress)
                    [Console]::Out.Flush()
                    Start-Sleep -Milliseconds 100
                    continue
                }
                Start-Sleep -Milliseconds 100
                continue
            } catch {
                $cachedSess = $null
                $needFullScan = $true
            }
        }

        $bestSess = $null
        $bestProps = $null
        $bestInfo = $null
        $bestScore = -1
        $curSess = $null
        try { $curSess = $mgr.GetCurrentSession() } catch {}
        $all = @()
        try { $all = @($mgr.GetSessions()) } catch {}
        if ($all.Count -eq 0 -and $curSess) { $all = @($curSess) }

        foreach ($s in $all) {
            if (-not $s) { continue }
            try {
                $appId = [string]$s.SourceAppUserModelId
                # Never treat ImmersiveDeck / WebView2 TTS announcements as a music track!
                if ($appId -match 'ImmersiveDeck|msedgewebview2') { continue }
                $p = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
                $t = [string]$p.Title
                if ([string]::IsNullOrWhiteSpace($t) -or $t.Trim() -eq 'ImmersiveDeck') { continue }
                $inf = $s.GetPlaybackInfo()
                $playingNow = ($inf.PlaybackStatus.ToString() -eq 'Playing')
                $score = 10
                if ($playingNow) { $score += 100 }
                if ($appId -match 'QQMusic|CloudMusic|Spotify|KuGou|KuWo|AppleMusic|NetEase|Music') { $score += 25 }
                if ($curSess -and $s.SourceAppUserModelId -eq $curSess.SourceAppUserModelId) { $score += 8 }
                if ($score -gt $bestScore) {
                    $bestScore = $score
                    $bestSess = $s
                    $bestProps = $p
                    $bestInfo = $inf
                }
            } catch {}
        }

        if ($bestSess -and $bestProps) {
            $cachedSess = $bestSess
            $cachedTitle = [string]$bestProps.Title
            $cachedArtist = [string]$bestProps.Artist
            $cachedAppId = [string]$bestSess.SourceAppUserModelId
            $tl = $bestSess.GetTimelineProperties()
            $isPlaying = ($bestInfo.PlaybackStatus.ToString() -eq 'Playing')
            $lastPlaying = $isPlaying
            $pos = $tl.Position.TotalSeconds
            $dur = $tl.EndTime.TotalSeconds
            if ($isPlaying -and $tl.LastUpdatedTime.Year -gt 2000) {
                $drift = ([DateTimeOffset]::UtcNow - $tl.LastUpdatedTime).TotalSeconds
                if ($drift -gt 0 -and $drift -lt 12) {
                    $pos = $pos + $drift
                }
            }
            if ($dur -gt 0 -and $pos -gt $dur) { $pos = $dur }
            $obj = @{
                active = $true
                title = $cachedTitle
                artist = $cachedArtist
                playing = $isPlaying
                pos = [Math]::Round($pos, 3)
                dur = [Math]::Round($dur, 2)
            }
            Write-Output ($obj | ConvertTo-Json -Compress)
            $emitted = $true
        } else {
            $cachedSess = $null
        }

        # Fallback: if SMTC temporarily misses QQMusic/CloudMusic after relaunch, read player window title
        if (-not $emitted) {
            $mp = Get-Process -Name QQMusic,cloudmusic,Spotify,KuGou -ErrorAction SilentlyContinue | Where-Object { -not [string]::IsNullOrWhiteSpace($_.MainWindowTitle) } | Select-Object -First 1
            if ($mp) {
                $wt = [string]$mp.MainWindowTitle
                if ($wt -and $wt -notmatch '^(QQ音乐|网易云音乐|Spotify|酷狗音乐)$') {
                    $parts = $wt -split '\s+-\s+', 2
                    $ft = $parts[0].Trim()
                    $fa = if ($parts.Count -gt 1) { $parts[1].Trim() } else { '' }
                    $obj = @{
                        active = $true
                        title = $ft
                        artist = $fa
                        playing = $true
                        pos = 0
                        dur = 0
                    }
                    Write-Output ($obj | ConvertTo-Json -Compress)
                    $emitted = $true
                }
            }
        }

        if (-not $emitted) {
            Write-Output '{"active":false}'
        }
    } catch {
        $cachedSess = $null
        Write-Output '{"active":false}'
    }
    [Console]::Out.Flush()
    Start-Sleep -Milliseconds $(if ($emitted) { if ($isPlaying) { 120 } else { 450 } } else { 1500 })
}
"""

# Entry shape: { "lines": list[dict], "album_pic": str, "comments": list[dict] }
LRC_CACHE: dict[str, dict] = {}
LRC_LOCK = threading.Lock()
LRC_INFLIGHT: set[str] = set()

LRC_LINE_RE = re.compile(r"\[(\d+):(\d+(?:\.\d+)?)\]")
YRC_LINE_RE = re.compile(r"^\[(\d+),(\d+)\](.*)$")
YRC_WORD_RE = re.compile(r"\((\d+),(\d+),\d+\)([^(\r\n]*)")
WORD_SPLIT_RE = re.compile(
    r"[A-Za-z0-9]+(?:['’\-][A-Za-z0-9]+)*[,.!?;:~…]*|[\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af][，。！？、；：~…]*|\S+"
)

META_PREFIXES = ("作词", "作曲", "编曲", "制作人", "词：", "曲：", "编曲：", "混音", "母带")


def normalize_spaces(text: str) -> str:
    return re.sub(r"\s{2,}", " ", (text or "").strip())


def estimate_token_weight(tok: str) -> float:
    clean = re.sub(r"[^\w\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af]", "", tok)
    if not clean:
        return 0.35
    # CJK character: crisp single syllable
    if any("\u4e00" <= ch <= "\u9fff" for ch in clean):
        return max(1.0, len(clean) * 1.05)
    # English/Latin word: approximate syllable weight so long words stay highlighted longer
    vowels = len(re.findall(r"[aeiouyAEIOUY]+", clean))
    return max(0.85, min(3.4, 0.55 + vowels * 0.58 + len(clean) * 0.08))


def synthesize_word_timings(text: str, start: float, end: float) -> list[dict]:
    clean = normalize_spaces(text)
    if not clean:
        return []
    tokens = WORD_SPLIT_RE.findall(clean)
    if not tokens:
        return [{"t": clean, "s": round(start, 3), "e": round(max(start + 0.6, end), 3)}]

    span = max(0.65, min(9.5, end - start))
    # Leave a tiny natural breath at the end of long phrases
    active_span = span * (0.91 if span > 1.8 else 0.96)
    weights = [estimate_token_weight(t) for t in tokens]
    total_w = sum(weights) or 1.0

    # Preserve spacing hint between Latin/ASCII words
    out: list[dict] = []
    cur = start
    for idx, (tok, w) in enumerate(zip(tokens, weights)):
        dur = active_span * (w / total_w)
        nxt = cur + dur
        is_cjk = any("\u4e00" <= ch <= "\u9fff" for ch in tok)
        need_space = (
            idx + 1 < len(tokens)
            and not is_cjk
            and not any("\u4e00" <= ch <= "\u9fff" for ch in tokens[idx + 1])
        )
        out.append(
            {
                "t": tok + (" " if need_space else ""),
                "s": round(cur, 3),
                "e": round(nxt, 3),
            }
        )
        cur = nxt
    return out


def parse_yrc(raw: str) -> list[dict]:
    out: list[dict] = []
    for line in (raw or "").splitlines():
        line = line.strip()
        if not line or line.startswith("{"):
            continue
        m = YRC_LINE_RE.match(line)
        if not m:
            continue
        l_start = int(m.group(1)) / 1000.0
        l_dur = max(0.3, int(m.group(2)) / 1000.0)
        body = m.group(3)
        words: list[dict] = []
        parts: list[str] = []
        for wm in YRC_WORD_RE.finditer(body):
            ws = int(wm.group(1)) / 1000.0
            wd = max(0.06, int(wm.group(2)) / 1000.0)
            wt = wm.group(3)
            if not wt:
                continue
            parts.append(wt)
            words.append({"t": wt, "s": round(ws, 3), "e": round(ws + wd, 3)})
        full_txt = normalize_spaces("".join(parts))
        if not full_txt or full_txt.startswith(META_PREFIXES):
            continue
        out.append(
            {
                "ts": l_start,
                "end": l_start + l_dur,
                "text": full_txt,
                "words": words,
                "exact": True,
            }
        )
    out.sort(key=lambda x: x["ts"])
    return out


def parse_lrc(raw: str) -> list[dict]:
    raw_lines: list[tuple[float, str]] = []
    for line in (raw or "").splitlines():
        tags = LRC_LINE_RE.findall(line)
        if not tags:
            continue
        txt = normalize_spaces(LRC_LINE_RE.sub("", line))
        if not txt or txt.startswith(META_PREFIXES):
            continue
        for m, s in tags:
            ts = int(m) * 60 + float(s)
            raw_lines.append((ts, txt))
    raw_lines.sort(key=lambda x: x[0])

    out: list[dict] = []
    for i, (ts, txt) in enumerate(raw_lines):
        if i + 1 < len(raw_lines):
            nxt_ts = raw_lines[i + 1][0]
            end_ts = min(nxt_ts, ts + 8.5)
            if end_ts <= ts + 0.35:
                end_ts = ts + 2.4
        else:
            end_ts = ts + 4.5
        out.append(
            {
                "ts": ts,
                "end": end_ts,
                "text": txt,
                "words": synthesize_word_timings(txt, ts, end_ts),
                "exact": False,
            }
        )
    return out


def fetch_lrc_for_track(key: str, title: str, artist: str) -> None:
    try:
        lines: list[dict] = []
        album_pic = ""
        comments: list[dict] = []
        # 1. NetEase Cloud public search + lyric + album cover + real hot comments
        try:
            q = urllib.parse.quote(f"{title} {artist}".strip())
            s_url = f"https://music.163.com/api/search/get/web?s={q}&type=1&limit=5"
            req = urllib.request.Request(
                s_url,
                headers={"User-Agent": "Mozilla/5.0", "Referer": "https://music.163.com/"},
            )
            with urllib.request.urlopen(req, timeout=4) as r:
                sdata = json.loads(r.read().decode("utf-8", errors="replace"))
            songs = (sdata.get("result") or {}).get("songs") or []
            if songs:
                sid = songs[0].get("id")
                if sid:
                    l_url = f"https://music.163.com/api/song/lyric?id={sid}&lv=1&kv=1&yv=1&tv=-1"
                    lreq = urllib.request.Request(
                        l_url,
                        headers={"User-Agent": "Mozilla/5.0", "Referer": "https://music.163.com/"},
                    )
                    with urllib.request.urlopen(lreq, timeout=4) as lr:
                        ldata = json.loads(lr.read().decode("utf-8", errors="replace"))
                    raw_yrc = ((ldata.get("yrc") or {}).get("lyric")) or ""
                    if raw_yrc:
                        lines = parse_yrc(raw_yrc)
                    if not lines:
                        raw_lrc = ((ldata.get("lrc") or {}).get("lyric")) or ""
                        lines = parse_lrc(raw_lrc)

                    # Fetch HD album cover art
                    try:
                        d_url = f"https://music.163.com/api/song/detail/?id={sid}&ids=[{sid}]"
                        dreq = urllib.request.Request(
                            d_url,
                            headers={"User-Agent": "Mozilla/5.0", "Referer": "https://music.163.com/"},
                        )
                        with urllib.request.urlopen(dreq, timeout=3) as dr:
                            dd = json.loads(dr.read().decode("utf-8", errors="replace"))
                        album_pic = str((((dd.get("songs") or [{}])[0].get("album") or {}).get("picUrl")) or "")
                    except Exception:
                        pass

                    # Fetch real NetEase Cloud Music listener comments (try top 2 matching song IDs for richest hotComments)
                    for cand in songs[:2]:
                        csid = cand.get("id")
                        if not csid:
                            continue
                        try:
                            c_url = f"https://music.163.com/api/v1/resource/comments/R_SO_4_{csid}?limit=12&offset=0"
                            creq = urllib.request.Request(
                                c_url,
                                headers={"User-Agent": "Mozilla/5.0", "Referer": "https://music.163.com/"},
                            )
                            with urllib.request.urlopen(creq, timeout=3.5) as cr:
                                cd = json.loads(cr.read().decode("utf-8", errors="replace"))
                            pool = (cd.get("hotComments") or []) + (cd.get("comments") or [])
                            seen_txt: set[str] = set()
                            for c in pool:
                                txt = normalize_spaces(str(c.get("content") or "").replace("\n", " "))
                                if len(txt) < 8 or len(txt) > 84 or txt in seen_txt:
                                    continue
                                if any(bad in txt for bad in ("互粉", "广告", "加v", "微信号", "签到")):
                                    continue
                                seen_txt.add(txt)
                                user = str(((c.get("user") or {}).get("nickname")) or "云村听友")[:14]
                                likes = int(c.get("likedCount") or 0)
                                comments.append({"user": user, "text": txt, "likes": likes})
                                if len(comments) >= 5:
                                    break
                            if len(comments) >= 3:
                                break
                        except Exception:
                            pass
        except Exception:
            pass

        # 2. Fallback to lrclib.net (international & indie catalog)
        if not lines:
            try:
                url = (
                    "https://lrclib.net/api/search?track_name="
                    + urllib.parse.quote(title)
                    + "&artist_name="
                    + urllib.parse.quote(artist)
                )
                req = urllib.request.Request(url, headers={"User-Agent": "ImmersiveDeck/2.0"})
                with urllib.request.urlopen(req, timeout=4) as r:
                    arr = json.loads(r.read().decode("utf-8", errors="replace"))
                if isinstance(arr, list):
                    for item in arr:
                        sl = item.get("syncedLyrics") or ""
                        if sl:
                            lines = parse_lrc(sl)
                            if lines:
                                break
            except Exception:
                pass

        with LRC_LOCK:
            LRC_CACHE[key] = {"lines": lines, "album_pic": album_pic, "comments": comments}
    finally:
        with LRC_LOCK:
            LRC_INFLIGHT.discard(key)


def lookup_lyric(key: str, title: str, artist: str, pos: float) -> dict:
    with LRC_LOCK:
        entry = LRC_CACHE.get(key)
        if entry is None and key not in LRC_INFLIGHT and title:
            LRC_INFLIGHT.add(key)
            threading.Thread(
                target=fetch_lrc_for_track, args=(key, title, artist), daemon=True
            ).start()
            return {"prev": "", "cur": "", "next": "", "start": 0.0, "end": 0.0, "words": [], "exact": False, "album_pic": "", "comments": []}
    if not entry:
        return {"prev": "", "cur": "", "next": "", "start": 0.0, "end": 0.0, "words": [], "exact": False, "album_pic": "", "comments": []}
    cached = entry.get("lines") or []
    album_pic = entry.get("album_pic") or ""
    comments = entry.get("comments") or []
    if not cached:
        return {"prev": "", "cur": "", "next": "", "start": 0.0, "end": 0.0, "words": [], "exact": False, "album_pic": album_pic, "comments": comments}
    idx = -1
    for i, item in enumerate(cached):
        if item["ts"] <= pos + 0.18:
            idx = i
        else:
            break
    if idx < 0:
        return {
            "prev": "",
            "cur": "",
            "next": cached[0]["text"] if cached else "",
            "start": 0.0,
            "end": cached[0]["ts"] if cached else 0.0,
            "words": [],
            "exact": False,
            "album_pic": album_pic,
            "comments": comments,
        }
    cur_item = cached[idx]
    prv = cached[idx - 1]["text"] if idx - 1 >= 0 else ""
    nxt = cached[idx + 1]["text"] if idx + 1 < len(cached) else ""
    return {
        "prev": prv,
        "cur": cur_item["text"],
        "next": nxt,
        "start": round(cur_item["ts"], 3),
        "end": round(cur_item["end"], 3),
        "words": cur_item["words"],
        "exact": cur_item["exact"],
        "album_pic": album_pic,
        "comments": comments,
    }


def main() -> None:
    CREATE_NO_WINDOW = 0x08000000
    proc = subprocess.Popen(
        ["powershell.exe", "-NoProfile", "-WindowStyle", "Hidden", "-Command", PS_SMTC_LOOP],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        creationflags=CREATE_NO_WINDOW,
    )
    last_sig = ""
    last_sync_emit = 0.0
    try:
        assert proc.stdout is not None
        for raw in proc.stdout:
            line = raw.strip()
            if not line or not line.startswith("{"):
                continue
            try:
                st = json.loads(line)
            except Exception:
                continue
            if not st.get("active") or not str(st.get("title", "")).strip():
                sig = "inactive"
                if sig != last_sig:
                    last_sig = sig
                    sys.stdout.write('{"active":false}\n')
                    sys.stdout.flush()
                continue

            title = str(st.get("title", "")).strip()
            artist = str(st.get("artist", "")).strip()
            playing = bool(st.get("playing", False))
            pos = float(st.get("pos", 0.0) or 0.0)
            dur = float(st.get("dur", 0.0) or 0.0)
            key = f"{title}||{artist}".lower()
            info = lookup_lyric(key, title, artist, pos)

            # Emit immediately on lyric/track/playing state change, every 0.65s when playing,
            # or every 2.5s when paused so a freshly loaded UI always mounts immediately.
            now = time.monotonic()
            sig = f"{key}|{playing}|{info['start']}|{info['cur']}|{info['next']}|{len(info['comments'])}|{bool(info['album_pic'])}"
            reemit_interval = 0.65 if playing else 2.5
            if sig != last_sig or (now - last_sync_emit) >= reemit_interval:
                last_sig = sig
                last_sync_emit = now
                payload = {
                    "active": True,
                    "title": title,
                    "artist": artist,
                    "playing": playing,
                    "pos": pos,
                    "dur": dur,
                    "prev_lyric": info["prev"],
                    "lyric": info["cur"],
                    "next_lyric": info["next"],
                    "line_start": info["start"],
                    "line_end": info["end"],
                    "words": info["words"],
                    "exact_words": info["exact"],
                    "album_pic": info["album_pic"],
                    "comments": info["comments"],
                }
                sys.stdout.write(json.dumps(payload, ensure_ascii=False) + "\n")
                sys.stdout.flush()
    finally:
        try:
            proc.terminate()
        except Exception:
            pass


if __name__ == "__main__":
    main()

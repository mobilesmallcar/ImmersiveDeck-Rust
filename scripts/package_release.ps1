<#
.SYNOPSIS
  Packages a streamlined, zero-bloat, redistributable ImmersiveDeck Windows x64 folder (`dist\ImmersiveDeck\`)
  and zip archive (`dist\ImmersiveDeck-v1.1.0-Windows-x64.zip`) with ZERO personal configs or secrets!

  Clean Root Layout:
    ImmersiveDeck/
    ├── ImmersiveDeck.exe              # Double-click to run immediately
    ├── WebView2Loader.dll             # Official WebView2 loader
    ├── 一键安装语音环境(可选).bat      # Optional offline Cyberus voice environment installer
    ├── 一键恢复原生Windows.bat         # 1-click full restore of native Windows taskbar/shortcuts & clean exit
    ├── 使用说明.txt                   # Quick-start & uninstall guide
    └── runtime/                       # Tidy subfolder for deck-alttab.exe & companion scripts

.PARAMETER SkipBuild
  Reuse existing `target\release\` binaries instead of recompiling.

.PARAMETER FullModels
  Bundle the ~155 MB `models\sense-voice` offline ASR weights inside `runtime\models\sense-voice`
  (omitted by default so the release zip stays ~2.5 MB and downloads on demand via `一键安装语音环境(可选).bat`).

.PARAMETER Version
  Version tag used in the zip filename (defaults to `v1.1.0`).
#>
param(
    [switch]$SkipBuild,
    [switch]$FullModels,
    [string]$Version = "v1.1.3"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DistBase = Join-Path $RepoRoot "dist"
$DistRoot = Join-Path $DistBase "ImmersiveDeck"
$RuntimeDir = Join-Path $DistRoot "runtime"
$RuntimeScripts = Join-Path $RuntimeDir "scripts"
$ZipPath = Join-Path $DistBase "ImmersiveDeck-$Version-Windows-x64.zip"

if (-not $SkipBuild) {
    Write-Host "[1/4] Building ImmersiveDeck & deck-alttab release binaries..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        cargo build --release --bins
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release --bins failed" }
    } finally {
        Pop-Location
    }
}

Write-Host "[2/4] Assembling streamlined portable layout: $DistRoot" -ForegroundColor Cyan
if (Test-Path $DistRoot) { Remove-Item -Recurse -Force $DistRoot }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Force -Path $RuntimeScripts | Out-Null

# 1. Main executable in root
$ExeSrc = @(
    (Join-Path $RepoRoot "target\release\immersive-deck.exe"),
    (Join-Path $RepoRoot "target\release\ImmersiveDeck.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $ExeSrc) { throw "Missing release binary under target\release\ (run cargo build --release --bins first)" }
Copy-Item $ExeSrc (Join-Path $DistRoot "ImmersiveDeck.exe")

# 2. WebView2Loader.dll next to main executable ONLY if binary dynamically imports it (e.g. local gnullvm build).
# Official MSVC Release builds statically embed WebView2LoaderStatic.lib (ZERO external DLLs needed!).
$ExeBytes = [System.IO.File]::ReadAllBytes($ExeSrc)
$NeedsLoaderDll = ([System.Text.Encoding]::ASCII.GetString($ExeBytes).IndexOf("WebView2Loader.dll", [System.StringComparison]::OrdinalIgnoreCase) -ge 0)
if ($NeedsLoaderDll) {
    $LoaderCandidates = @(
        (Join-Path $RepoRoot "target\release\WebView2Loader.dll")
    )
    $BuildLoaders = Get-ChildItem -Path (Join-Path $RepoRoot "target\release\build") -Recurse -Filter "WebView2Loader.dll" -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\WebView2Loader\.dll$' } |
        Select-Object -ExpandProperty FullName
    if ($BuildLoaders) { $LoaderCandidates += $BuildLoaders }
    if ($env:IMDECK_INSTALL_DIR) {
        $LoaderCandidates += (Join-Path $env:IMDECK_INSTALL_DIR "WebView2Loader.dll")
    }
    foreach ($lc in $LoaderCandidates) {
        if ($lc -and (Test-Path $lc)) {
            Copy-Item $lc (Join-Path $DistRoot "WebView2Loader.dll")
            break
        }
    }
} else {
    Write-Host "      Detected static MSVC build: WebView2LoaderStatic.lib baked in (0 external DLLs)!" -ForegroundColor Green
}

# 3. Clean-room Alt+Tab micro-bridge neatly placed in runtime\deck-alttab.exe
$BridgeSrc = @(
    (Join-Path $RepoRoot "target\release\deck-alttab.exe"),
    (Join-Path $RepoRoot "target\release\deck_alttab.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($BridgeSrc) {
    Copy-Item $BridgeSrc (Join-Path $RuntimeDir "deck-alttab.exe")
}

# 4. Companion Python workers & Studio cockpits neatly placed in runtime\scripts\
Write-Host "[3/4] Packing companion scripts into runtime\scripts\..." -ForegroundColor Cyan
foreach ($f in @("sensevoice_worker.py", "tts_worker.py", "music_worker.py", "cua_agent.py", "gui_agent.py", "cyberus_guardian.py", "elevate_imdeck.ps1", "restore_windows.ps1", "requirements.txt")) {
    $src = Join-Path $RepoRoot "scripts\$f"
    if (Test-Path $src) { Copy-Item $src (Join-Path $RuntimeScripts $f) }
}
foreach ($pkg in @("org_studio", "creator_studio")) {
    $pkgSrc = Join-Path $RepoRoot "scripts\$pkg"
    if (Test-Path $pkgSrc) {
        $pkgDst = Join-Path $RuntimeScripts $pkg
        New-Item -ItemType Directory -Force -Path $pkgDst | Out-Null
        Get-ChildItem -Path $pkgSrc -Recurse -File | Where-Object {
            $_.FullName -notmatch "__pycache__" -and $_.Extension -ne ".pyc" -and $_.Name -notlike "test_*.py"
        } | ForEach-Object {
            $rel = $_.FullName.Substring($pkgSrc.Length).TrimStart('\', '/')
            $outFile = Join-Path $pkgDst $rel
            $outDir = Split-Path -Parent $outFile
            if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Force -Path $outDir | Out-Null }
            Copy-Item $_.FullName $outFile -Force
        }
    }
}

if ($FullModels) {
    $ModelCandidates = @(
        (Join-Path $RepoRoot "models\sense-voice"),
        (Join-Path $env:LOCALAPPDATA "ImmersiveDeck\models\sense-voice")
    )
    if ($env:IMDECK_INSTALL_DIR) {
        $ModelCandidates += (Join-Path $env:IMDECK_INSTALL_DIR "models\sense-voice")
    }
    $ModelSrc = $ModelCandidates | Where-Object { $_ -and (Test-Path (Join-Path $_ "model.int8.onnx")) } | Select-Object -First 1
    if ($ModelSrc) {
        $ModelDst = Join-Path $RuntimeDir "models\sense-voice"
        New-Item -ItemType Directory -Force -Path $ModelDst | Out-Null
        Copy-Item (Join-Path $ModelSrc "*") $ModelDst -Recurse
    }
}

# 5. Generate setup_env.ps1 inside runtime\scripts\ + clean 1-click root .bat launchers & 使用说明.txt
Write-Host "[4/4] Generating root launchers, native restore script & zip archive..." -ForegroundColor Cyan
$SetupPs1 = @'
$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = Split-Path -Parent (Split-Path -Parent $ScriptDir)
Set-Location $RootDir

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  ImmersiveDeck · 可选离线语音与伴生环境一键安装器" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

function Find-PythonExe {
    $candidates = @(
        (Join-Path $RootDir "python\python.exe"),
        (Join-Path $RootDir "venv\Scripts\python.exe")
    )
    foreach ($ver in @("Python313", "Python312", "Python311", "Python310")) {
        $candidates += (Join-Path $env:LOCALAPPDATA "Programs\Python\$ver\python.exe")
        $candidates += "C:\$ver\python.exe"
        $candidates += "C:\Program Files\$ver\python.exe"
        $candidates += "D:\$ver\python.exe"
    }
    $cmd = Get-Command python -ErrorAction SilentlyContinue
    if ($cmd -and $cmd.Source -notmatch "WindowsApps") {
        $candidates = @($cmd.Source) + $candidates
    }
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c) -and ($c -notmatch "WindowsApps")) {
            return $c
        }
    }
    return $null
}

$Py = Find-PythonExe
if (-not $Py) {
    Write-Host "[!] 未检测到本机 Python 3.10~3.13。" -ForegroundColor Yellow
    Write-Host "    • 不装 Python 也不影响！直接双击根目录 ImmersiveDeck.exe 即可使用全部核心桌面功能。" -ForegroundColor Green
    Write-Host "    • 若需开启「赛博斯」离线语音唤醒，请前往 https://www.python.org/downloads/ 安装 Python 后重跑本脚本。"
    exit 1
}

$ReqFile = Join-Path $ScriptDir "requirements.txt"
Write-Host "[1/2] 已定位 Python: $Py" -ForegroundColor Green
Write-Host "      正在安装离线语音识别 / TTS / 动态歌词依赖..." -ForegroundColor Cyan
& $Py -m pip install -r $ReqFile -i https://pypi.tuna.tsinghua.edu.cn/simple
if ($LASTEXITCODE -ne 0) {
    Write-Host "      镜像连接波动，正在自动切换官方 PyPI 源..." -ForegroundColor Yellow
    & $Py -m pip install -r $ReqFile
}

$ModelDir = Join-Path $RootDir "runtime\models\sense-voice"
$ModelOnnx = Join-Path $ModelDir "model.int8.onnx"
if (Test-Path $ModelOnnx) {
    Write-Host "[2/2] 离线 SenseVoice 中文语音模型已就绪！" -ForegroundColor Green
} else {
    Write-Host "[2/2] 正在自动下载并解压离线 SenseVoice 语音模型 (~155MB)..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Force -Path $ModelDir | Out-Null
    $Archive = Join-Path $env:TEMP "sherpa-sense-voice.tar.bz2"
    $Urls = @(
        "https://ghfast.top/https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17.tar.bz2",
        "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17.tar.bz2"
    )
    $Downloaded = $false
    foreach ($u in $Urls) {
        try {
            curl.exe -L --fail --connect-timeout 12 -o $Archive $u
            if ($LASTEXITCODE -eq 0 -and (Test-Path $Archive)) { $Downloaded = $true; break }
        } catch {}
    }
    if ($Downloaded) {
        $ExtractTmp = Join-Path $env:TEMP "sherpa-sense-voice-extract"
        if (Test-Path $ExtractTmp) { Remove-Item -Recurse -Force $ExtractTmp }
        New-Item -ItemType Directory -Force -Path $ExtractTmp | Out-Null
        tar.exe -xjf $Archive -C $ExtractTmp
        $SubDir = Join-Path $ExtractTmp "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17"
        if (Test-Path (Join-Path $SubDir "model.int8.onnx")) {
            Copy-Item (Join-Path $SubDir "model.int8.onnx") $ModelDir -Force
            Copy-Item (Join-Path $SubDir "tokens.txt") $ModelDir -Force
            Write-Host "      [✓] 离线 SenseVoice 模型自动部署成功！" -ForegroundColor Green
        }
        Remove-Item -Force $Archive -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force $ExtractTmp -ErrorAction SilentlyContinue
    } else {
        Write-Host "      [!] 模型下载超时，可稍后重新双击本脚本重试。" -ForegroundColor Yellow
    }
}

Write-Host ""
Write-Host "✅ 语音环境安装完毕！现在双击 ImmersiveDeck.exe 即可体验离线语音唤醒。" -ForegroundColor Green
'@
[System.IO.File]::WriteAllText((Join-Path $RuntimeScripts "setup_env.ps1"), $SetupPs1, [System.Text.UTF8Encoding]::new($false))

$InstallBat = @'
@echo off
chcp 65001 >nul
title ImmersiveDeck · 可选离线语音环境安装器
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0runtime\scripts\setup_env.ps1"
echo.
pause
'@
[System.IO.File]::WriteAllText((Join-Path $DistRoot "一键安装语音环境(可选).bat"), $InstallBat, [System.Text.UTF8Encoding]::new($false))

$RestoreBat = @'
@echo off
chcp 65001 >nul
title ImmersiveDeck · 一键退出并恢复原生 Windows
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0runtime\scripts\restore_windows.ps1"
echo.
pause
'@
[System.IO.File]::WriteAllText((Join-Path $DistRoot "一键恢复原生Windows.bat"), $RestoreBat, [System.Text.UTF8Encoding]::new($false))

$ReadmeTxt = @'
============================================================
  ImmersiveDeck (Windows 10/11 空间桌面主舱 · 绿色免安装版)
============================================================

【一、开箱即用 vs 100% 满血全功能解锁】
  1. 零配置直接用（85%+ 核心功能无需装 Python、无需填 API Key）：
     • 直接双击「ImmersiveDeck.exe」即可启动！
     • 立即可用：4K 60fps 动态视频壁纸引擎、Steam Wallpaper Engine 本地创意工坊壁纸自动直读、
       Alt+1/2/3 多桌面秒切、反作弊安全 Alt+Tab / Win+Tab 空间切窗、显示器 DDC/CI 硬件调光与双模高刷秒切、
       Alt+G 系统监控与 WASAPI 分应用混音器、Alt+E 极速文件台、Alt+W 分屏、Alt+A 标注长截图、Alt+V 液态剪贴板与无痕浏览器。

  2. 2 分钟解锁 100% 满血全功能（按需选配）：
     • 【离线语音唤醒 + 居中逐字同步歌词 + 多部门工作台】：先安装 Python 3.10~3.13（勾选 Add Python to PATH），
       再双击「一键安装语音环境(可选).bat」，自动装好依赖并拉取 SenseVoice 离线中文语音模型。
     • 【AI 工坊（Gemini 4 对话 + Nano Banana 2K/4K 生图一键设壁纸 + 3.8 配音）】：无需 Python！
       点击顶栏「✦ AI 工坊」，在左上角填入你在 Google AI Studio 申请的 Gemini API Key 即可。
     • 【赛博斯大模型多步智能规划】：按 Tab 打开设置 ->「赛博斯中台」，填入 DeepSeek / Gemini / OpenAI 兼容 Key。

【二、不想用了？如何 100% 退回原生 Windows】
  支持三种零残留退出还原方式（任选其一）：
  1. 主舱内右上角点击「⏻」电源图标 -> 点击「彻底退回原生 Windows」（或普通「退出主舱」）；
  2. 系统托盘右键 ImmersiveDeck 图标 -> 点击「退出」；
  3. 随时双击本目录下的「一键恢复原生Windows.bat」（哪怕主程序没启动或被任务管理器强杀，也能 1 秒强制恢复 Windows 原生任务栏、原生 Alt+Tab / Win+Tab 快捷键、清理开机自启并可选清空本地缓存，之后直接删除本文件夹即彻底卸载）。

【三、核心快捷键速查】
  • Alt + Q              呼出 / 隐藏空间主舱
  • Win / Ctrl + K       Spotlight 全局搜索（运行窗口 / 游戏 / 追剧历史 / 本地文件）
  • Alt + 1 / 2 / 3      多桌面空间秒切（日常 / 游戏 / 专注）
  • Alt + Tab            3D 液态环形切窗（全屏游戏内自动零延迟退让给原生系统）
  • Win + Tab            空间全景窗口总览
  • Alt + G              系统监控 + WASAPI 分应用音量混音 + 开机自启 + 端口查杀
  • Alt + E              极速文件台（按空格键 Space 秒预览图文/视频/代码 · 磁盘雷达）
  • Alt + W              14 种 4K 窗口分屏吸附面板
  • Alt + A              原生区域标注/贴图/滚动长截图
  • Alt + V / Win + V    液态玻璃剪贴板（UTF-16 零乱码 · 可拖拽固定 · 拼接发送 · 热梗与表情包）
  • Alt + S              呼出离线语音助手（或直接语音喊「赛博斯」，支持语音开关无痕浏览器）
  • Tab（主舱内）        打开设置中心（显示器 DDC/CI 硬件调光 / 高刷切换 / 壁纸库 / 无痕浏览器 / 快捷键）

【四、合规与隐私说明】
  • 纯绿色本地软件：无遥测上传，所有个人配置与自行填写的 API Key 仅保存在本机 %LOCALAPPDATA%\ImmersiveDeck\。
  • 游戏反作弊安全：主进程零全局低级键盘钩子、零 DLL 注入，全屏游戏自动 0% CPU/GPU 休眠。
'@
[System.IO.File]::WriteAllText((Join-Path $DistRoot "使用说明.txt"), $ReadmeTxt, [System.Text.UTF8Encoding]::new($false))

# Security check: verify zero personal secrets leaked into dist!
foreach ($forbidden in @("ai_secret.json", "tts_secret.json", "gemini_secret.json", "config.json", "alarms.json", "favorite_songs.json")) {
    $found = Get-ChildItem -Path $DistRoot -Recurse -Filter $forbidden -ErrorAction SilentlyContinue
    if ($found) { throw "SECURITY ABORT: personal file found in dist: $($found.FullName)" }
}

# Normalize file timestamps to valid DOS/ZIP range (Cargo unpacks WebView2Loader.dll with Unix epoch 1970/1979)
$SafeStamp = Get-Date
if ($SafeStamp.Year -lt 1981) { $SafeStamp = [datetime]"2026-01-01T12:00:00" }
if ($SafeStamp.Year -gt 2099) { $SafeStamp = [datetime]"2026-01-01T12:00:00" }
Get-ChildItem -Path $DistRoot -Recurse -Force | ForEach-Object {
    try { $_.LastWriteTime = $SafeStamp } catch {}
}

Compress-Archive -Path "$DistRoot\*" -DestinationPath $ZipPath -CompressionLevel Optimal -Force

$FolderMb = [math]::Round(((Get-ChildItem -Recurse -File $DistRoot | Measure-Object Length -Sum).Sum / 1MB), 2)
$ZipMb = [math]::Round(((Get-Item $ZipPath).Length / 1MB), 2)
Write-Host ""
Write-Host "[✓] Streamlined portable folder: $DistRoot ($FolderMb MB)" -ForegroundColor Green
Write-Host "[✓] GitHub Release zip ready   : $ZipPath ($ZipMb MB)" -ForegroundColor Green

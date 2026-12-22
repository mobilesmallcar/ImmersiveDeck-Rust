# ImmersiveDeck 架构设计文档 (ARCHITECTURE)

本文档介绍 **ImmersiveDeck** 的多进程职责边界、Win32 与 WebView2 协同模型、反作弊安全切窗协议、硬件控制链路以及性能预算规范。

---

## 1. 总体架构概览

```text
┌────────────────────────────────────────────────────────────────────────────┐
│                         ImmersiveDeck.exe (Rust 主进程)                     │
│  • tao Win32 事件循环 + wry / Edge WebView2 液态玻璃渲染层 (ui/*)            │
│  • 零 WH_KEYBOARD_LL / 零 DLL 注入（100% 反作弊安全）                        │
│  • 本地 127.0.0.1 HTTP Range 媒体流服务 (4K 动态壁纸 / QuickLook 秒预览)     │
│  • Win32 原生能力模块：                                                     │
│      ├─ window_mgr.rs      SetWinEventHook 10ms 事件同步、DWM 缩略快照、多桌面隔离、14 种分屏 │
│      ├─ display_ctrl.rs    dxva2 DDC/CI 硬件调光 + SetDisplayConfig 秒切    │
│      ├─ sys_monitor.rs     PrivateWorkingSet 进程树 + nvml.dll GPU 遥测     │
│      ├─ audio_meter.rs     WASAPI 分应用峰值电平 + 单线程合并混音队列        │
│      ├─ file_hub.rs        极速目录/空格预览/有界文件秒搜/公平配额磁盘雷达   │
│      ├─ control_center.rs  powrprof 电源覆盖模式 + 硬件闭麦 + Wi-Fi/蓝牙    │
│      ├─ notifications.rs   wpndatabase.db 串行影子拷贝通知中心              │
│      ├─ screenshot.rs      原生 GDI/DWM 截图 + 贴图 + 自动滚动长截图拼接     │
│      ├─ clipboard_mgr.rs   AddClipboardFormatListener 图文剪贴板历史与原生 CF_UNICODETEXT 写入  │
│      ├─ lan_share.rs       Token 鉴权 + 双超时保护的手机扫码局域网快传       │
│      └─ gemini_studio.rs   WinHTTP 原生 Google Gemini 4 / Banana / 3.8 TTS  │
└───────────────▲─────────────────────────────────────────▲──────────────────┘
                │ WM_DECK_ALTTAB_BRIDGE (0x8041)          │ JSON Lines / HTTP
┌───────────────┴───────────────────┐     ┌───────────────┴──────────────────┐
│   deck-alttab.exe (可选微桥接)     │     │   scripts/* (可选 Python 伴生集)  │
│  • 独立 ~300 KB 纯 Win32 进程      │     │  • sensevoice_worker.py (离线ASR) │
│  • 仅拦截桌面态 Alt+Tab 转发给主舱 │     │  • tts_worker.py / music_worker   │
│  • 全屏游戏内 0ms 自动放行原生系统 │     │  • org_studio/ & creator_studio/  │
└───────────────────────────────────┘     └──────────────────────────────────┘
```

---

## 2. 核心模块职责与关键设计

### 2.1 反作弊安全 `Alt+Tab` 进程隔离 (`src/alttab_bridge.rs` & `src/bin/deck_alttab.rs`)
- **设计动机**：战术竞技类反作弊系统（如 Riot Vanguard、ACE）对常驻大体积 GUI 进程挂载全局低级键盘钩子较为敏感，且一旦 WebView2 主线程忙碌，同进程低级钩子可能触发 Windows `LowLevelHooksTimeout` 导致按键卡顿。
- **解决方案**：
  1. `ImmersiveDeck.exe` 主进程完全不调用 `SetWindowsHookExW(WH_KEYBOARD_LL)`。
  2. 独立编译超轻量无 UI 二进制 `deck-alttab.exe`（无 WebView2、无网络、常驻内存 `<8 MB`），由 `DeckAltTabSupervisor` 按用户开关动态托管，并通过 `WaitForSingleObject(SYNCHRONIZE)` 监听父进程句柄，父进程退出时毫秒级自毁零残留。
  3. 钩子回调内执行 `is_fullscreen_app_active()` 快速矩形判定：一旦前台处于全屏游戏，钩子在微秒级直接 `CallNextHookEx` 原样放行；仅在普通桌面态通过 `PostMessageW(deck_hwnd, WM_DECK_ALTTAB_BRIDGE, action, 0)` 异步通知主舱推进 3D 环形卡片并在松开 `Alt` 时切换焦点。

### 2.2 零后台打扰与游戏模式休眠机制
- **前端渲染挂起 (`window.__deckPause`)**：当外部应用激活或进入全屏游戏时，主舱自动压入桌面底层（`HWND_BOTTOM`），暂停 `<video>` 动态壁纸、QuickLook 预览音视频、WebView2 CSS 动画与所有 `requestAnimationFrame` / `setInterval` 轮询。
- **后端守护静默**：
  - `wpndatabase.db` 通知观察线程在 `is_fullscreen_game_active()` 期间直接跳过文件检查与子进程拉起；
  - `WM_INPUT` 辅助快捷键（`Alt+E` 极速文件台、`Alt+W` 分屏吸附、`Win+Tab` 等）在全屏游戏内自动抑制，防止游戏内组合键误触切出桌面；
  - GPU 遥测优先通过 `LoadLibraryW("nvml.dll")` 内存 FFI 读取（`<0.3ms`），彻底消除周期性 `nvidia-smi.exe` 子进程帧时间抖动。

### 2.3 进程树聚合与安全退出 (`src/sys_monitor.rs`)
- **采样隔离**：区分 `ProcSampleMode::PathsOnly`（供后台托盘图标轻量刷新，绝不触碰 `GetProcessTimes` 与全局 `PREV_PROC_CPU` 基线）与 `ProcSampleMode::FullMetrics`（仅在打开 `Alt+G` 监控台时采样）。
- **私有工作集内存**：优先调用 `PROCESS_MEMORY_COUNTERS_EX2`（Win11 `PrivateWorkingSetSize`），避免 Edge / 微信 `WeChatAppEx` / Electron 多进程共享 DLL 页重复累加导致内存读数虚高。
- **两段式温和退出**：默认向目标进程关联窗口投递 `WM_CLOSE` 等待优雅保存退出；若退出本地代理软件后检测到 `127.0.0.1` 代理端口已关闭，自动复位 `HKCU\...\Internet Settings\ProxyEnable` 防止系统断网。

### 2.4 本地安全媒体流与工作室架构 (`src/media_server.rs`, `src/gemini_studio.rs`, `scripts/`)
- **本地流媒体服务**：绑定 `127.0.0.1:<随机端口>`，强制校验随机一次性 `token` 与 `allow_roots` 白名单目录（防止任意本地文件读取），支持完整 HTTP `206 Partial Content` 视频拖动与 `image/gif` 预热海报。
- **本机数据与密钥隔离**：运行时配置、缓存图标、截图缩略图及 `*_secret.json` 统一存放在 `%LOCALAPPDATA%\ImmersiveDeck\`，与代码及程序安装目录彻底分离。
- **Org Studio & Creator Studio**：共享单个按需拉起、退出自动回收的本地 `127.0.0.1:18765` 纯标准库 HTTP 服务（`scripts/org_studio/server.py`），在主舱内通过统一 VisionOS 液态玻璃工作台承载多组织提示词维护（`/`）与 5 部门创作排障看板（`/creator`）。

### 2.5 事件驱动窗口生命周期与无痕浏览器隔离 (`src/window_mgr.rs`, `src/main.rs`)
- **零轮询 10ms 级窗口状态同步**：由独立消息泵线程挂载 `SetWinEventHook`（`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`，零 DLL 注入，兼容反作弊），订阅 `EVENT_OBJECT_CREATE/DESTROY/SHOW/HIDE/CLOAKED/UNCLOAKED`、`EVENT_SYSTEM_MINIMIZESTART/END` 与 `EVENT_SYSTEM_MOVESIZESTART/END`。采用「0ms 前缘瞬发 + `Condvar` 22ms 尾缘补齐」加「顶栏窗口列表与全机托盘进程扫描两段式推送」，关闭窗口 10ms 内即可同步消失，同时精准识别管理员提权应用（如 WeGame）拖拽动作以杜绝闪屏。
- **WebView2 原生 `InPrivateMode` 无痕浏览器**：通过 `WebViewBuilder::with_incognito(true)` 在独立内存会话中运行无痕窗口（零落盘 Cookie / LocalStorage / 缓存，关窗即毁），并在 `ContentIpc` 与 `sync_last_open_webs` 全链路阻断 `recent_visits` 与 `last_url` 持久化；Edge 独立影院窗同步支持 `--inprivate` 标志。

---

## 3. 目录结构说明

```text
immersive-deck/
├── Cargo.toml                 # Rust 包配置（双二进制：immersive-deck + deck-alttab）
├── build.rs                   # Windows 应用图标资源嵌入
├── assets/                    # 应用图标资源 (.ico / .png)
├── src/
│   ├── main.rs                # Win32 事件循环、多 WebView2 编排与 IPC 路由中枢
│   ├── lib.rs                 # 库模块导出（供集成测试与独立二进制复用）
│   ├── alttab_bridge.rs       # 纯自研 Alt+Tab 状态机、MRU 排序与子进程监管器
│   ├── bin/deck_alttab.rs     # 独立 ~300KB Alt+Tab 键盘微桥接可执行程序
│   ├── window_mgr.rs          # Win32 窗口管理、DWM 快照、多桌面切换与 14 种分屏布局
│   ├── display_ctrl.rs        # DDC/CI 物理显示器 VCP 控制与分辨率/高刷双模切换
│   ├── sys_monitor.rs         # 系统硬件遥测 (NVML/CPU/Net)、进程树、托盘与开机自启
│   ├── audio_meter.rs         # WASAPI 音频会话枚举与防抖单线程音量混音控制
│   ├── net_ports.rs           # IPv4 / IPv6 TCP & UDP 端口监听枚举
│   ├── file_hub.rs            # 极速文件台、空格秒预览、有界搜索与公平配额磁盘雷达
│   ├── control_center.rs      # Windows 电源模式、硬件麦克风静音、Wi-Fi 与蓝牙电量
│   ├── notifications.rs       # Windows 系统通知影子读取与免打扰过滤
│   ├── lan_share.rs           # 手机局域网扫码双向快传服务
│   ├── screenshot.rs          # 原生截图、贴图、剪贴板 DIB/图像复制与滚动长截图拼接
│   ├── clipboard_mgr.rs       # 剪贴板监听与图文历史持久化
│   ├── gemini_studio.rs       # Google Gemini Interactions API 原生客户端与 RIFF WAV 封装
│   ├── ai_copilot.rs          # 赛博斯离线语音控制、本地快筛路由、QQ音乐与大模型编排
│   ├── vpn_ctrl.rs            # 本地 Mihomo / Clash API 节点测速与代理开关控制
│   ├── media_server.rs        # 本地鉴权 HTTP Range 媒体服务器
│   ├── config.rs              # 配置数据模型、多桌面空间与平滑迁移逻辑
│   └── scanners/              # Steam / WeGame / Wallpaper Engine / 书签 / 本地软件扫描器
├── ui/                        # 内嵌 VisionOS 液态玻璃前端（编译期打包进二进制，零外部散落文件）
│   ├── index.html / style.css / app.js / deck.js / island.js / interstellar_lock.js
│   └── screenshot_studio.html / clipboard_studio.html / pin_window.html / voice_overlay.html ...
├── scripts/
│   ├── package_release.ps1    # 一键生成零个人配置泄露的便携发行包
│   ├── requirements.txt       # 可选 Python 语音/TTS/歌词伴生依赖清单
│   ├── sensevoice_worker.py   # 离线 SenseVoice 语音识别 + pypinyin 动态同音唤醒引擎
│   ├── tts_worker.py          # 神经网络流式语音合成服务
│   ├── music_worker.py        # Windows SMTC 系统媒体会话与逐字动态歌词同步
│   ├── cyberus_guardian.py    # 轻量级任务栏托盘保护与进程守护脚本
│   ├── org_studio/            # 多组织部门协作、活边界与 Prompt 维护可视化系统
│   └── creator_studio/        # 5 部门短视频/图文流水线、NVENC 硬编与故障定位看板
└── tests/                     # Python 守护与同音唤醒回归测试套件
```

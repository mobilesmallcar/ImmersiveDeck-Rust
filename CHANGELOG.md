# Changelog

All notable changes to **ImmersiveDeck** are documented in this file.

## [v1.1.3] - 2026-12-24

### ✨ New Features
- **🛡️ 单文件内置「一键最高权限自启（免 UAC 弹窗）」开关**：
  - 无需外部脚本或命令行！在主舱按 `Tab` 打开设置中心 → 常用动作，点击 **「🛡️ 开启最高权限自启（适配无畏契约）」**（实时显示当前权限状态，开启后显示 `🛡️ 最高权限运行中 (0x3000) · 点此退回`）。
  - 点击后由 `ImmersiveDeck.exe` 原生调用系统标准 UAC 授权（仅需点一次「是」），自动用当前 `exe` 路径注册 `RunLevel=Highest` 的 `ImmersiveDeck_CyberusService` 计划任务、清理普通权限 `HKCU\Run` 竞争项并立刻重启为 `0x3000` 同级运行——以后每次开机永久免 UAC 弹窗，彻底打通 WeGame / 无畏契约等管理员游戏的 `Alt+Tab` / `Win+Tab` / `Alt+1/2/3` 焦点切换；并支持随时一键退回普通权限。
- **📦 便携包同步收录 `runtime/scripts/elevate_imdeck.ps1`** 便于高级用户按需手工管理。

## [v1.1.2] - 2026-12-24

### ✨ New Features
- **📅 VisionOS 万年历与身份证公历/农历生日管家 (`src/lunar_cal.rs`)**
  - 内置 1900–2100 完整纯 Rust 农历/公历双向引擎、二十四节气、传统与公历节日、干支生肖标注。
  - 支持直接粘贴 18 位身份证号自动提取出生年月日并**立即抹除原号码不落盘**；指定「公历」或「农历」后自动换算今年对应的公历与农历双标注日期（自动处理闰月与农历小月 29/30 回退）。
  - 点击顶栏时钟、快捷日历图标或 `Win` 全局搜「生日 / 过生 / 纪念日 / 日历 / 姓名」即可秒看近期倒计时，并按提前提醒天数自动同步至每日待办清单与右上角任务悬浮窗。
- **🤖 赛博斯自然语言直达反重力与日历工具**
  - 支持「调起反重力 / 交给反重力 / 让反重力……」等自然表达 0ms 零确认直连 Antigravity 执行编码与自动化任务；新增原生 `calendar_action` 工具，支持语音/文字直接打开日历、查询近期生日或快速添加公历/农历生日提醒。
- **🛡️ 管理员同级最高权限自启脚本 (`scripts/elevate_imdeck.ps1`)**
  - 为以管理员权限（`0x3000`）启动的电竞游戏与启动器（如 WeGame、无畏契约）提供一键计划任务 `RunLevel=Highest` 提权脚本，彻底打通 Windows UIPI 焦点壁垒且以后每次开机免 UAC 弹窗。

### 🐛 Bug Fixes & Performance
- **🎮 电竞游戏零侵入切窗（修复无畏契约切换卡顿/失焦/切不过去）**
  - 禁止对游戏进程（`VALORANT-Win64-Shipping`、`League of Legends`、Unreal Shipping 等）调用 `AttachThreadInput`、`SW_MINIMIZE / WM_SYSCOMMAND(SC_MINIMIZE)`、`TOPMOST` 双切和 220ms 后的 `PrintWindow` 截屏；
  - 修复 `Alt+Tab` 从普通窗口（如 Antigravity）切向游戏时因缺少 `AllowSetForegroundWindow` 与普通 `HWND_TOP` Z 序提级导致的切窗失败；
  - 彻底静默游戏前台期间每 4 秒的 `BitBlt` 取色与悬浮层 `TOPMOST` 重置，并修复鼠标停在屏幕边缘导致主舱不让出焦点的问题。
- **🎬 根治超大高码率（250MB / 50Mbps）2 号桌面动态壁纸偶发消失与冷切卡顿**
  - 移除会打断正在加载视频流的 `700ms` 自杀式 `load()` 看门狗与 `desktop_fast_switch` 重复重入；
  - 后台槽位采用 `preload="metadata"` 轻量预读，切过去直接复用已解析头继续 `play()` 零重建，并为 `media_server.rs` 视频流开放式 `Range` 加入 `16 MiB` 分片限窗（跳过 `120ms` TCP drain）。
- **🚀 强保障开机必自启**：退出当前会话不再禁用 `ImmersiveDeck_CyberusService` 或关闭 `auto_start`；守护进程 `cyberus_guardian.py` 通过 `GetTickCount64` 自动清理上一次开机前的残留 `manual_quit.flag`，确保每次重启必定自动启动且不与普通权限 `HKCU\Run` 抢跑。

## [v1.1.1] - 2026-12-23

### 🚀 Distribution & Zero-DLL Single-EXE
- **零 DLL 单文件直启 (`ImmersiveDeck.exe`)**：新增 GitHub Actions MSVC 静态发布流水线（`WebView2LoaderStatic.lib` + `+crt-static` + 内嵌 `deck-alttab.exe` 自动释放），彻底消除部分用户直接运行报「缺少 `WebView2Loader.dll` / `VCRUNTIME140.dll`」问题，下载单个 `.exe` 双击即跑、无需任何命令行或 PowerToys。
- **精简版 Win10 WebView2 友好检测**：启动前检测系统 Edge WebView2 Runtime，缺失时弹窗清晰引导官方安装地址而非静默闪退。

### 🐛 Bug Fixes
- **`Win+D` 双向无缝切换（含远程桌面支持）**：`deck-alttab.exe` 原生接管 `Win+D`（兼容实体键盘与 ToDesk/RDP 远程输入，自动放行全屏游戏与 `Ctrl+Win+D`），第 1 下快照全部打开窗口并进入纯净桌面，第 2 下先彻底卸除主舱 `WS_EX_TOPMOST` 再整组恢复刚才的应用。
- **修复右侧 3D 悬浮卡片点击失灵与偶发沉底**：升级 `pointerdown` + `pointerup` + `click` 三重防丢点击与跨线程强前台拉起，点击后稳保置顶，收紧左侧透明留白，无运行窗口时自动回退显示常驻卡片。

## [v1.1.0] - 2026-12-22

### ✨ New Features
- **🕶 真·无痕浏览器（全链路隐私保护）**
  - 内置极速浏览器接入 WebView2 原生 `InPrivateMode`（`.with_incognito(true)`），Cookie、登录态与缓存仅存内存、关窗即毁，全程拦截 `recent_visits`、`last_open_webs` 与卡片 `last_url` 落盘。
  - Edge 4K 独立影院窗同步支持 `--inprivate` 无痕启动（WebHID 外设驱动不受影响）。
  - 设置中心（`Tab` → 快捷与系统）新增 **`🕶 无痕浏览：开/关`** 与 **`🕶 立即开无痕窗`**，`Win` 全局搜索支持直接搜「无痕」开关/秒开。
  - 赛博斯语音与文字全面联动：支持「开启/关闭无痕模式」「打开无痕浏览器」「用无痕打开 B 站/抖音/百度」，开启全局无痕后赛博斯打开的任意网页自动进入无痕模式；无痕窗口配备专属紫曜石悬浮岛标识。
- **⚡ `Win` 全局搜索双层模糊引擎（0ms 本地纠错 + AI 语义联想）**
  - 自动后台索引本机开始菜单与桌面已安装软件（85+ 应用，含微信/Steam/QQ/Chrome 等）。
  - 本地 0ms Damerau-Levenshtein 拼写容错与首字母缩写（如 `stean → Steam`、`chorme → Chrome`、`wecaht → 微信`）。
  - AI 语义兜底（兼容 DeepSeek / OpenAI 等任意标准 BYOK 接口，如搜「画3d」直出 Blender、搜「改鼠标」出外设 WebHID 驱动），带 40 条本地缓存。
  - 正在运行栏支持 `📌` 置顶固定与两排收起/展开，移除冗余非管理员 CMD/PowerShell 入口。
- **📋 `Alt+V` / `Win+V` 液态玻璃剪贴板工作台全面重塑**
  - 彻底替换为 Win32 原生 UTF-16 (`CF_UNICODETEXT`) 写入，根治中文/Emoji/颜文字乱码。
  - 新增标题栏自由拖动、`📌 固定` 位置持久化、聚焦按 `ESC` 优雅关闭、**多条文本拼接发送器**（紧连/空格/换行 + `Ctrl+Enter` 直发）。
  - 内置网络热梗 / AI 圈 / 无畏契约短语库与本地表情包直发支持。
  - 快捷键优化：`Alt+S` 专用于呼出赛博斯语音助手，`Alt+V`（兼容 `Win+V`）专用于液态玻璃剪贴板。
- **⚡ 10ms 级 OS 事件驱动窗口同步（`SetWinEventHook`）**
  - 彻底移除窗口计数轮询，改由 `SetWinEventHook`（`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`，零 DLL 注入）+ `Condvar` 0ms 前缘直推 + 22ms 尾缘补齐驱动。
  - 顶栏窗口列表与全机托盘进程扫描拆分为两段式推送，关闭/打开窗口 `<10ms` 即时同步。
- **✅ 每日 10 条精选待办清单**：按日自动刷新，超出 10 条时优先平滑动效消除已完成待办。
- **🎨 Edge `--app` Win11 沉浸暗黑标题栏**：外设 WebHID 驱动、Gemini Ultra 与 Edge 4K 影院独立窗自动应用 `#0B0E12` DWM 暗黑沉浸标题栏。

### 🐛 Bug Fixes & Polish
- **修复多应用同屏共存**：`Alt+Tab`、侧边卡与顶栏切换应用不再自动最小化其他普通窗口。
- **修复 `Alt+Tab` 连续按 Tab 闪烁重载**：切窗期间锁定后台周期刷新，避免选窗中途消失重弹；并消除主页 `Alt+Tab` 侧边卡灰边（补齐 `WS_EX_LAYERED` + `DWMSBT_NONE`）。
- **修复 WeGame 等管理员提权窗口拖动闪屏**：结合 `EVENT_SYSTEM_MOVESIZESTART/END`、`GetWindowRect` 实时位移与 `GUI_INMOVESIZE` 跨权限检测拖拽，杜绝 UIPI 下误判与 15s 工作区刷新干扰。
- **修复 `Alt+1/2/3` 切换桌面壁纸空白**：备用桌面视频预热池升级为 `preload='auto'`，解码完成前保留静态/动图底图并在快切时强制续播。
- **修复 `Alt+A` 截图交互**：选区外单击即刻复制关闭，拖拽 `>=8px` 重新框选；修复截图偶发被普通窗口遮挡问题。
- **修复设置中心「浏览足迹」横向滚动条溢出**。

## [v1.0.0] - 2026-12-22

- Initial public open-source release of ImmersiveDeck for Windows 10/11 (x64).

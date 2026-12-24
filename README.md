# ImmersiveDeck

<p align="center">
  <strong>面向 Windows 10 / 11 的 VisionOS 液态玻璃 4K 空间桌面主舱、反作弊安全切窗引擎、DDC/CI 显示器中控与离线语音 AI 工作台</strong>
</p>

<p align="center">
  <a href="https://github.com/mobilesmallcar/ImmersiveDeck-Rust/releases/latest"><img src="https://img.shields.io/badge/%E2%AC%87%20%E7%AB%8B%E5%8D%B3%E4%B8%8B%E8%BD%BD-Windows%20x64%20%E9%9B%B6DLL%E5%8D%95%E6%96%87%E4%BB%B6%20%2F%20%E4%BE%BF%E6%90%BA%E5%8C%85-0ea5e9?style=for-the-badge&logo=windows" alt="Download Windows Single-EXE & Portable" /></a>
  &nbsp;
  <a href="https://github.com/mobilesmallcar/ImmersiveDeck-Rust/releases/download/v1.0.0/ImmersiveDeck-Demo-1080p.mp4"><img src="https://img.shields.io/badge/%F0%9F%8E%AC%20%E9%AB%98%E6%B8%85%E6%BC%94%E7%A4%BA-1080P%2060FPS%20%E5%AE%9E%E6%9C%BA%E8%A7%86%E9%A2%91%20(.mp4)-8b5cf6?style=for-the-badge" alt="Watch 1080p60 Demo Video" /></a>
</p>

<p align="center">
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-38bdf8.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-818cf8.svg" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Core-Rust%20%2B%20Win32%20%2B%20WebView2-34d399.svg" alt="Rust + Win32 + WebView2" />
  <img src="https://img.shields.io/badge/Anti--Cheat-Vanguard%20%2F%20ACE%20Safe-10b981.svg" alt="Anti-Cheat Safe" />
  <img src="https://img.shields.io/badge/Restore-1--Click%20Native%20Windows-f59e0b.svg" alt="1-Click Restore Native Windows" />
</p>

<p align="center">
  <a href="https://github.com/mobilesmallcar/ImmersiveDeck-Rust/releases/download/v1.0.0/ImmersiveDeck-Demo-1080p.mp4">
    <img src="./assets/showcase/immersive-deck-demo.gif" width="96%" alt="ImmersiveDeck Live Cockpit Showcase" />
  </a>
  <br />
  <sub>👆 自动轮播实机预览（点击上方动图或顶部紫色徽章即可观看 / 下载 <strong>1080P 60FPS 完整高清演示视频</strong>）</sub>
</p>

---

**ImmersiveDeck** 是一款 100% 纯自研的 Windows 原生空间桌面主舱与系统效率中枢。底层采用 **Rust + Win32 原生 API + Edge WebView2** 构建，无需安装 Python 或配置任何 API Key 即可双击运行核心桌面功能；针对全屏电竞游戏做了严格的**零钩子反作弊安全隔离**与**后台 0% CPU/GPU 自动休眠**，并内置**一键 100% 退回原生 Windows** 恢复机制，敢装敢卸零残留。

---

## 🖼️ 实机效果图画廊（点击图片查看 1920×1080 原图）

<table>
  <tr>
    <td width="50%" align="center">
      <a href="./assets/showcase/01-spatial-home.png"><img src="./assets/showcase/01-spatial-home.png" alt="4K 沉浸空间壁纸桌面与居中律动歌词" /></a>
      <br />
      <strong>🌌 4K 沉浸空间壁纸桌面 · 居中音调律动歌词舞台与杂志时钟</strong><br />
      <sub>Nano Banana 4K 壁纸 · 居中逐字高光歌词 · 顶栏 <code>4K·160Hz</code> 与多桌面胶囊栏</sub>
    </td>
    <td width="50%" align="center">
      <a href="./assets/showcase/02-arc-game-hall.png"><img src="./assets/showcase/02-arc-game-hall.png" alt="空间弧形应用大厅 Arc Deck" /></a>
      <br />
      <strong>🎮 空间弧形应用大厅 (<code>Arc Deck</code>) · 游戏与无边框 4K 院线</strong><br />
      <sub>自动扫描 Steam / WeGame 游戏库 · 弧形卡片流与沉浸海报光效联动</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="./assets/showcase/03-spatial-overview.png"><img src="./assets/showcase/03-spatial-overview.png" alt="空间全景多桌面切窗总览" /></a>
      <br />
      <strong>🪟 反作弊安全空间切窗 (<code>Alt+Tab</code> / <code>Win+Tab</code>)</strong><br />
      <sub>独立微桥接零注入 · 真实窗口实时缩略画面 · 底部 <code>Alt+1/2/3</code> 多桌面独立壁纸归属</sub>
    </td>
    <td width="50%" align="center">
      <a href="./assets/showcase/04-spotlight-command.png"><img src="./assets/showcase/04-spotlight-command.png" alt="Spotlight 全局指挥台" /></a>
      <br />
      <strong>⚡ Spotlight 全局指挥台 (<code>Win</code> / <code>Ctrl+K</code>)</strong><br />
      <sub>秒搜运行中窗口、本地文件、WebHID 磁轴键盘/无线鼠标网页驱动与影视海报</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="./assets/showcase/09-wallpaper-engine-hub.png"><img src="./assets/showcase/09-wallpaper-engine-hub.png" alt="Wallpaper Engine 创意工坊接管与多桌面 4K 动态壁纸库" /></a>
      <br />
      <strong>🎬 Wallpaper Engine 创意工坊直读 & 多桌面 4K 动态壁纸库</strong><br />
      <sub>自动扫描 Steam 创意工坊 <code>431960</code> · 每个桌面/模式/沉浸锁屏独立绑定 4K 60fps 视频壁纸</sub>
    </td>
    <td width="50%" align="center">
      <a href="./assets/showcase/06-display-ddcci.png"><img src="./assets/showcase/06-display-ddcci.png" alt="DDC/CI 显示器硬件中控与双模高刷秒切" /></a>
      <br />
      <strong>🖥️ 显示器 DDC/CI 硬件调光与双模高刷秒切 (<code>Tab</code>)</strong><br />
      <sub><code>4K 160Hz</code> ⇄ <code>1080P 320Hz</code> 双模直切 · 硬件级亮度/对比度/RGB 与风格预设</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="./assets/showcase/05-sysmon-mixer.png"><img src="./assets/showcase/05-sysmon-mixer.png" alt="系统监控与 WASAPI 分应用混音台" /></a>
      <br />
      <strong>🎚️ 系统监控、进程树与 WASAPI 分应用混音台 (<code>Alt+G</code>)</strong><br />
      <sub>CPU / 真实私有内存 / NVML 显卡零开销波形 · 单应用独立音量推子与托盘收纳</sub>
    </td>
    <td width="50%" align="center">
      <a href="./assets/showcase/07-ai-gemini-studio.png"><img src="./assets/showcase/07-ai-gemini-studio.png" alt="VisionOS 液态玻璃 AI 工坊" /></a>
      <br />
      <strong>✨ VisionOS 液态玻璃 AI 工坊 (Gemini 4 & Nano Banana 2K)</strong><br />
      <sub>多轮深度创作 · Nano Banana 2K/4K 生图一键设壁纸 · Gemini 3.8 多风格配音</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <a href="./assets/showcase/08-org-creator-studio.png"><img src="./assets/showcase/08-org-creator-studio.png" width="82%" alt="Org Studio 多部门协作与 Creator Studio 五部门流水线" /></a>
      <br />
      <strong>🏛️ Org Studio 多部门智能体协同 & Creator Studio 5 部门流水线</strong><br />
      <sub>可视化组织架构、部门上下游交接标准、员工职责活边界与 Prompt 维护系统</sub>
    </td>
  </tr>
</table>

---

## ✨ 核心特性矩阵

### 1. 🎬 Wallpaper Engine 创意工坊无缝接管 & 多桌面 4K 60FPS 动态壁纸引擎 (`Alt+1/2/3` / `Alt+L`)
- **Steam `Wallpaper Engine` 创意工坊原生直读**：自动扫描所有磁盘 Steam 库下的 `steamapps/workshop/content/431960`，自动解析 `project.json` 标题、壁纸类型（`Video` / `Web` / `Image` / `Scene`）与 `preview.gif` 动态缩略图——**甚至无需后台常驻 `wallpaper32/64.exe` 进程**即可由主舱原生接管播放视频/网页/高清壁纸；同时也支持任意本地 `4K/8K .mp4 / .webm / .mov / .png / .jpg / .webp` 一键导入，或将 **Nano Banana AI 生图** 一键直设为当前桌面壁纸。
- **多桌面独立壁纸与零黑帧秒切 (`Alt+1` 日常 / `Alt+2` 游戏 / `Alt+3` 专注)**：内置本地 HTTP Range 流媒体服务与 `preload='auto'` 视频预热池，每个桌面空间、每个场景模式、乃至 `Alt+L` 沉浸锁屏均可独立绑定不同动态视频壁纸，切换桌面 0ms 无黑屏闪烁。
- **多应用同屏共存 & 10ms 级事件驱动同步**：移除旧版窗口计数轮询，改由 `SetWinEventHook`（`WINEVENT_OUTOFCONTEXT`，零 DLL 注入）+ `Condvar` 前缘 0ms 瞬发与两段式异步刷新驱动顶栏与运行态同步；切换或打开应用不再误最小化其他窗口，拖动管理员权限窗口（如 WeGame）零闪屏。
- **内置无边框 4K 浏览器 & 🕶 真·无痕浏览模式**：基于 WebView2 原生 `InPrivateMode`（内存独立会话，关窗即毁）与 Edge `--inprivate` 独立窗，支持在设置中心（`Tab`）一键开启全局无痕、`Win` 搜「无痕」秒开，以及赛博斯语音/文字全面接管（「开启无痕模式」「用无痕打开 B 站」），全程不写浏览足迹、Cookie 与缓存。
- **自动游戏与软件库发现**：自动识别本机 Steam、WeGame 游戏库、开始菜单/桌面已安装软件、浏览器书签与本地高光录像馆。

### 2. 🪟 纯自研反作弊安全 `Alt+Tab` 与 `Win+Tab` 空间切窗
- **`deck-alttab.exe` 独立微桥接 (`~300 KB`, `<8 MB` RAM)**：主进程 `ImmersiveDeck.exe` 坚持**零 `WH_KEYBOARD_LL` 全局键盘钩子**（100% 兼容 Riot Vanguard / 腾讯 ACE 反作弊）；可选子进程 `deck-alttab.exe` 仅在非全屏游戏桌面下将 `Alt+Tab` / `Alt+Shift+Tab` 零闪烁桥接至主舱 3D 液态环形切窗器，进入全屏游戏瞬间自动透传给原生系统。
- **`Win+Tab` 空间全景总览**：支持单击 `Tab` 步进、长按极速循环、`Shift` 反向切换、松开 `Win` 键即刻激活目标窗口，以及 `Win+D` 干净显示主舱桌面（自动压制置顶残留启动器）。

### 3. 🖥️ 显示器 DDC/CI 硬件中控与双模刷新率秒切 (`Tab` → 显示器)
- **原生 Win32 `dxva2.dll` + `SetDisplayConfig` 硬件直连**：实时显示当前物理分辨率与刷新率，支持亮度、对比度、锐度、色温 / RGB 增益硬件级调节（零伽马遮罩伪调光）。
- **双模高刷显示器智能适配**：自动记忆 4K 高清与 1080P 超高刷（如 4K 160Hz ⇄ 1080P 320Hz）物理模式，支持自定义视觉风格预设与语音直切。

### 4. 🎚️ 系统监控、WASAPI 分应用混音、自启与端口台 (`Alt+G`)
- **精准低开销遥测**：采用 Win11 `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` 统计多进程真实私有内存，直连 `nvml.dll` FFI（单次 `<0.3ms`、零子进程）读取 NVIDIA GPU 负载/温度/显存。
- **单工作线程防抖 WASAPI 混音器**：实时显示每个发声应用的音量电平滑块、一键单独静音与输出设备秒切。
- **温和退出与防断网保护**：默认发送 `WM_CLOSE` 温和关闭进程，若退出代理工具（如 Clash）自动检测并清理残留失效的 `127.0.0.1` 系统代理防止断网；内置一键安全重启 `explorer.exe`。
- **开机自启 & IPv4/IPv6 网络端口查杀 & WebHID 外设驱动助手**：同步 Windows 任务管理器 `StartupApproved` 启停状态；毫秒级枚举 TCP/UDP（含 IPv6 `[::]:3000`）监听端口；自动识别 USB 键鼠 WebHID 网页驱动并检测本地驱动独占冲突。

### 5. 📁 极速文件台、分屏吸附、控制中心、通知中心与局域网快传
- **极速文件台 (`Alt+E`)**：仿 macOS `Space` 空格键秒预览图片/视频/音频/PDF/代码、650ms 有界极速搜文件、公平配额磁盘空间雷达、安全移入系统回收站。
- **14 种 4K 窗口分屏吸附 (`Alt+W`)**：左右半屏、70/30 主副屏、三列、80% 居中专注、四象限与画中画小窗，支持数字键 `1-9` / `0` 秒吸附。
- **快捷控制中心 & 系统通知中心 & 手机局域网快传**：毫秒级硬件闭麦与 Windows 11 电源性能模式切换、蓝牙外设电量查看、游戏桌面自动免打扰通知收纳、手机扫码零压缩局域网双向传文件/剪贴板。
- **原生截图与液态玻璃剪贴板工作台 (`Alt+A` / `Alt+V` / `Win+V`)**：
  - **`Alt+A` 原生截图**：区域截图、箭头/马赛克/文字标注、屏幕置顶贴图、自动滚动拼接长截图，选区外单击即刻复制关闭、拖拽即刻重选。
  - **`Alt+V` / `Win+V` 液态玻璃剪贴板**：纯 Win32 原生 UTF-16 (`CF_UNICODETEXT`) 零乱码写入、支持自由拖拽与 `📌 固定` 悬停窗口、**多条内容拼接发送器**（支持紧连/空格/换行一键拼接回填）、内置网络热梗 / AI 圈 / 无畏契约短语库与本地表情包直发、`1-9` 数字键秒贴。
- **📅 万年历与身份证公历/农历生日管家**：内置 1900–2100 纯 Rust 农历/节气/干支引擎；支持粘贴 18 位身份证号秒提生日（提取后立即丢弃原号，隐私零落盘），按公历/农历自动换算今年双标注日期，支持 `Win` 搜「生日 / 过生 / 人名」秒查倒计时并自动同步至右上角待办提醒。
- **⚡ Spotlight 双层智能模糊搜索 (`Win` / `Ctrl+K`)**：内置 0ms 本地拼写容错与首字母缩写（如 `stean → Steam`、`chorme → Chrome`）+ **AI 语义联想兜底**（支持 DeepSeek / OpenAI 等任意兼容 BYOK 接口，如搜「画3d」直出 Blender、搜「改鼠标」出外设 WebHID 驱动），支持正在运行应用置顶固定与两排收起/展开。

### 6. 🎙️ 赛博斯离线语音助手 & ✨ AI 工坊 / Org Studio / Creator Studio
- **赛博斯 (`Alt+S` 或语音呼唤)**：基于本地 `sherpa-onnx` SenseVoice 离线语音识别 + `pypinyin` 动态同音/模糊音唤醒引擎，即使断网或不填任何 API Key 也能语音切桌面、调亮度、放音乐、定闹钟、开关无痕浏览器；填入兼容 LLM API Key 后解锁多步智能规划。
- **AI 工坊 (Google Gemini Studio)**：原生支持 Gemini 语言多模态创作、Nano Banana 生图/连续修图与一键设壁纸、Gemini 3.8 TTS 多风格无损 WAV 配音，以及 Edge 暗黑独立窗直连 Gemini Ultra 网页版。
- **每日 10 条精选待办清单**：自动按日刷新并保留最新 10 条，超出时优先对已完成项执行平滑动效消除。
- **Org Studio & Creator Studio 可视化工作台**：零第三方依赖的多业务组织架构、部门上下游交接标准、员工职责活边界与 Prompt 维护系统，以及 5 部门短视频/图文流水线与红灯故障定位看板。

---

## 🚀 开箱即用 vs 100% 满血全功能解锁清单

ImmersiveDeck 采用 **「纯 Rust 原生内核零依赖启动 + 可选模块渐进式满血解锁」** 架构——不装任何环境就能直接跑核心桌面，想玩 100% 满血形态也只需 2 分钟按表解锁：

### 阶段一：🟢 零安装 · 单文件双击即用（零 DLL 报错、零命令行、无需 PowerToys）
只要是 **Windows 10 / 11 (x64)**（Win11 系统自带 Edge WebView2），前往 **[GitHub Releases](https://github.com/mobilesmallcar/ImmersiveDeck-Rust/releases/latest)**：
- **极简单文件**：直接下载 **`ImmersiveDeck.exe`**（已静态打包 `WebView2LoaderStatic`、`CRT` 及 `deck-alttab` 切窗微桥接，**零外部 DLL 依赖**），放任意目录**双击即可运行**，开机自启在设置中心（`Tab`）一键开启即可，**无需执行任何命令行、无需安装 PowerToys 或 Python**！
- **完整便携包**：如需可选的离线语音与 1 秒应急恢复脚本，可下载 **`ImmersiveDeck-v1.1.3-Windows-x64.zip`** 解压后运行。

双击打开后，以下核心能力 **100% 立即可用**：
- ✅ **4K 60FPS 动态视频 / 图片壁纸引擎 + Steam `Wallpaper Engine` 本地创意工坊壁纸库自动扫描直读** + `Alt+L` 动态壁纸锁屏
- ✅ **`Alt+1/2/3` 多桌面独立壁纸与场景隔离** + Steam / WeGame 游戏库、本机已安装应用、浏览器书签自动识别 + 内置无边框 4K 网页剧场与 **🕶 真·无痕浏览器**
- ✅ **反作弊安全 `Alt+Tab` / `Win+Tab` 空间全景切窗**（`runtime/deck-alttab.exe` 已内置，全屏游戏自动零延迟退让）
- ✅ **显示器 DDC/CI 硬件级调光 & 双模高刷秒切**（`4K 160Hz ⇄ 1080P 320Hz`、硬件亮度/对比度/RGB、视觉风格预设）
- ✅ **`Alt+G` 系统监控、进程树、WASAPI 分应用音量混音器、开机自启管理、端口查杀、WebHID 键鼠网页驱动（Edge 暗黑独立窗）**
- ✅ **`Alt+E` 极速文件台（`Space` 空格秒预览 + 磁盘空间雷达）** + **`Alt+W` 14 种 4K 分屏吸附** + **`Alt+A` 原生区域标注/贴图/滚动长截图** + **`Alt+V` / `Win+V` 液态玻璃剪贴板（可拖拽/固定/拼接/热梗表情包）** + **快捷控制中心 / 通知中心 / 手机扫码局域网双向快传** + **60fps WASAPI 实时音频频谱律动**

---

### 阶段二：🔥 100% 满血全功能解锁清单（按需选配，解锁全部隐藏大招）

| 想要解锁的满血能力 | 需要准备什么 | 怎么开启（仅需 1 步） |
| :--- | :--- | :--- |
| **1. 🎙️「赛博斯」常驻离线语音唤醒**<br/><sub>（支持任意中文改名同音唤醒，断网也能喊它切桌面/调亮度/调音量/开软件/定闹钟）</sub><br/>**2. 🎵 居中逐字高光卡拉 OK 同步歌词**<br/><sub>（自动同步 QQ 音乐 / 网易云 / Spotify / 浏览器播放进度与逐字歌词）</sub><br/>**3. 🏛️ Org Studio & Creator Studio 多部门工作台** | 安装 **Python 3.10 ~ 3.13**<br/><sub>（安装时勾选 `Add Python to PATH`）</sub> | 直接双击解压目录下的 **`一键安装语音环境(可选).bat`**<br/><sub>（脚本自动通过国内镜像装好 `sherpa-onnx` / `winsdk` / `pypinyin` / `edge-tts` 并自动部署 ~155MB SenseVoice 离线中文语音模型）</sub> |
| **4. ✨ AI 工坊：Gemini 4 多轮创作 + Nano Banana 2K/4K 生图（一键设桌面壁纸）+ Gemini 3.8 多风格配音** | **无需 Python！**（纯 Rust 原生直连）<br/>只需一个 **Google Gemini API Key** | 前往 [Google AI Studio](https://aistudio.google.com/apikey) 申请 Key，点击主舱顶栏 **`✦ AI 工坊`** → 左上角粘入保存（密钥仅存本机） |
| **5. 🧠 赛博斯大模型大脑（复杂多步指令规划 / 歌曲故事微语 / 自然对话）** | 任一兼容 **LLM API Key**<br/><sub>（DeepSeek / Gemini / OpenAI / SiliconFlow 均可）</sub> | 主舱按 **`Tab`** 打开设置中心 → **`赛博斯中台`** → 填入 API Base URL、模型名与 API Key |
| **6. 🎬 Steam `Wallpaper Engine` 海量创意工坊壁纸自动入库** | *(可选)* 本机 Steam 下载过 Wallpaper Engine 创意工坊壁纸 | **零配置自动识别**：主舱按 **`Tab`** → **`壁纸与锁屏`** 自动列出 `431960` 工坊全部壁纸；没装 WE 也可直接点 `选本地视频/图片` 导入任意 4K MP4 |
| **7. 🌐 顶栏 VPN 节点秒切 & 进游戏自动切直连降延迟** | *(可选)* 本机运行 **Clash Verge / Mihomo** | **零配置自动识别**：自动读取本机 Mihomo 控制端口，顶栏点击 `VPN` 胶囊即可切节点或开启「游戏模式自动直连」 |
| **8. 🎞️ Creator Studio 短视频自动合成渲染** | *(可选)* **FFmpeg** | 终端执行 `winget install Gyan.FFmpeg` 后即可在 5 部门流水线中一键合成音画视频 |

### 从源码编译（开发者）
1. 安装 [Rust 工具链](https://rustup.rs/)（推荐 `stable-x86_64-pc-windows-msvc` 或 `stable-x86_64-pc-windows-gnullvm`）。
2. 克隆仓库并编译双二进制（主程序 `immersive-deck.exe` + 切窗微桥接 `deck-alttab.exe`）：
   ```powershell
   git clone https://github.com/mobilesmallcar/ImmersiveDeck-Rust.git
   cd ImmersiveDeck-Rust

   # 运行全量 Rust 单元测试
   cargo test --lib

   # 编译 Release 产物
   cargo build --release --bins
   ```
3. *(可选)* 安装 Python 语音/歌词伴生依赖：
   ```powershell
   python -m pip install -r scripts/requirements.txt
   ```

---

## ⌨️ 全局快捷键一览

| 快捷键 | 功能说明 | 全屏游戏防误触 |
| :--- | :--- | :---: |
| `Alt + Q` | 呼出 / 隐藏 ImmersiveDeck 空间主舱 | ✅ 自动抑制 |
| `Win` / `Win + Q` / `Ctrl + K` | Spotlight 全局指挥台（搜运行窗口、游戏、追剧历史、本地文件、外设驱动） | ✅ 自动抑制 |
| `Alt + 1` / `Alt + 2` / `Alt + 3` | 秒切「日常桌面 / 游戏桌面 / 专注桌面」 | 按需瞬切 |
| `Alt + Tab` / `Alt + Shift + Tab` | `deck-alttab` 3D 液态环形切窗（可在设置中随时开关） | ✅ 游戏内零延迟透传原生 |
| `Win + Tab` | 空间全景窗口总览（单按步进、长按连切、松开 `Win` 激活） | ✅ 自动抑制 |
| `Alt + G` | 系统监控、WASAPI 分应用混音器、开机自启与端口查杀台 | 按需呼出 |
| `Alt + E` | 极速文件台（`Space` 空格秒预览 · 秒搜 · 磁盘雷达） | ✅ 自动抑制 |
| `Alt + W` | 14 种 4K 窗口分屏与画中画吸附面板 | ✅ 自动抑制 |
| `Alt + A` | 原生区域截图 · 标注 · 屏幕置顶贴图 · 滚动长截图 | 按需呼出 |
| `Alt + V` / `Win + V` | 液态玻璃剪贴板工作台（UTF-16 零乱码 · 可拖拽固定 · 拼接发送 · 热梗与表情包） | 按需呼出 |
| `Alt + S` / 喊「赛博斯」 | 呼出赛博斯悬浮声波语音助手（支持任意中文改名同音唤醒与无痕浏览器控制） | 游戏内自动静音休眠 |
| `Alt + L` | 纯净 4K 动态壁纸沉浸锁屏 | — |
| `Tab` *(主舱内)* | 打开设置中心（显示器 DDC/CI、壁纸库、VPN、语音包与快捷键） | — |

---

## 🛡️ 游戏性能、反作弊安全与最高权限切窗（WeGame / 无畏契约）

1. **主进程零全局钩子**：`ImmersiveDeck.exe` 绝不注册 `WH_KEYBOARD_LL` / `WH_MOUSE_LL`，绝不向任何外部进程注入 DLL、不做跨游戏线程 `AttachThreadInput`、不对运行中游戏强发 `SW_MINIMIZE / PrintWindow`，100% 兼容《无畏契约》(Vanguard)、《三角洲行动》/《英雄联盟》(ACE)、EasyAntiCheat 与 BattlEye。
2. **全屏/无边框游戏零后台开销**：当检测到全屏或无边框全屏游戏处于前台时，动态壁纸解码、WebView2 动画帧、每 4 秒取色/悬浮层置顶巡检、音频频谱采样、系统通知检查与监控轮询全部自动休眠，把 100% CPU/GPU/显存带宽留给游戏。
3. **管理员权限游戏（如 WeGame 启动的无畏契约）一键同级提权（免 UAC 弹窗开机自启）**：
   - WeGame 等启动器以管理员高权限（`0x3000`）运行游戏，若主舱停留在普通权限（`0x2000`），Windows 内核 UIPI 会限制跨权限焦点交接（导致 `Win+Tab` / `Alt+Tab` 切回游戏偶尔需要再点一下鼠标）。
   - **主舱内置一键切换（单文件 EXE 直接支持，零脚本/零命令行）**：在主舱按 `Tab` 打开设置中心 → 常用动作 → 点击 **「🛡️ 开启最高权限自启（适配无畏契约）」**，在弹出的系统 UAC 窗口点一次「是」，程序会自动为当前 `ImmersiveDeck.exe` 注册 `RunLevel=Highest` 计划任务、清理普通权限 `HKCU\Run` 竞争项并立刻以 `0x3000` 重启——**以后每次开机自动免 UAC 弹窗以最高权限运行**；再次点击同一按钮即可随时一键退回普通权限（开发者/便携包用户也可按需运行 [`scripts/elevate_imdeck.ps1`](./scripts/elevate_imdeck.ps1)）。
   - **游戏内防黑屏建议**：双显卡笔记本（如 RTX 5060 + 核显）建议在 NVIDIA 控制面板将「管理显示模式」设为 **仅限 NVIDIA GPU**，并在游戏内使用 **全屏窗口化**（与桌面分辨率/刷新率一致），即可实现 0 黑屏秒切。
4. **个人隐私零上传**：所有配置、浏览足迹与用户自行填写的 API 密钥均只保存在本机 `%LOCALAPPDATA%\ImmersiveDeck\` 目录，仓库与便携打包脚本内置防泄露校验。

---

## 🪟 随时退出与 100% 恢复原生 Windows 机制（敢装敢卸 · 零残留）

ImmersiveDeck 不修改任何 Windows 系统文件或注册表系统组件，任何时候不想使用都可以 **1 秒无损退回 100% 原生 Windows**：

1. **主舱内一键退回**：点击主舱右上角 `⏻` 电源菜单（或 `Tab` 设置中心 → 常用动作）→ 选择 **「彻底退回原生 Windows」**（或托盘右键点击 **「退出」**），程序会自动恢复 Windows 原生任务栏常驻显示、桌面工作区尺寸、原生 `Alt+Tab` 切窗、显示器初始基线、其他应用 100% 音量，并自动取消开机自启。
2. **独立应急/卸载脚本 (`一键恢复原生Windows.bat` / `scripts/restore_windows.ps1`)**：即使主程序未启动或被任务管理器强行结束，双击该脚本也能在 1 秒内关闭所有伴生进程、通过 Win32 API 强制唤回原生任务栏、还原快捷键映射、检查并清理失效本地代理，并支持按需一键清空 `%LOCALAPPDATA%\ImmersiveDeck` 配置缓存，随后直接删除软件目录即完成零痕迹卸载。

---

## ⚖️ 开源合规、第三方组件与商标声明

- **BYOK（自带密钥）客户端模式**：本项目不包含、不分发任何第三方厂商 API 密钥、闭源商业模型权重或破解接口。Google Gemini、DeepSeek、SiliconFlow、Fish Audio 等云端能力均由用户自行申请官方 API Key 并在本机直连官方公开接口。
- **可选语音组件说明**：离线语音识别基于 Apache-2.0 开源引擎 [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)（模型由用户运行脚本按需从官方开源仓库拉取）；内置语音风格预设均为原创角色提示词与语速/音高参数配置，不包含任何受版权保护的第三方配音录音样本。可选 Python 伴生依赖 `edge-tts` 仅供个人免费学习与非商业桌面辅助体验，如需商业用途请配置官方 Google Gemini 3.8 TTS、Azure Speech 或开源 CosyVoice 接口。
- **商标归属**：Windows、Microsoft Edge、WebView2、Google Gemini、DeepSeek、OpenAI、NVIDIA、Steam、Wallpaper Engine 等名称均为其各自权利人的注册商标或商标。本项目为独立开源客户端，与上述公司或产品不存在官方隶属、合作或背书关系。

---

## 📚 深入文档

- [更新日志 (CHANGELOG.md)](./CHANGELOG.md)
- [架构设计详解 (ARCHITECTURE.md)](./ARCHITECTURE.md)
- [开发与贡献指南 (CONTRIBUTING.md)](./CONTRIBUTING.md)
- [安全与隐私规范 (SECURITY.md)](./SECURITY.md)
- [Org Studio 部门协作与提示词系统](./scripts/org_studio/README.md)
- [Creator Studio 5 部门创作流水线](./scripts/creator_studio/README.md)

---

## 📄 开源许可

本项目基于 [MIT License](./LICENSE) 开源。

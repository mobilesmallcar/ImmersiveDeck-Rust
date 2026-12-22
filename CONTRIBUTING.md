# 贡献与开发指南 (CONTRIBUTING)

感谢你对 **ImmersiveDeck** 的关注与贡献！为保证主舱的**极致丝滑体验**、**反作弊安全性**与**零硬编码可移植性**，提交代码前请阅读以下开发规范。

---

## 1. 本地开发环境准备

- **操作系统**：Windows 10 (1903+) 或 Windows 11 (x64)
- **Rust 工具链**：Rust `1.80+`（支持 `stable-x86_64-pc-windows-msvc` 或 `stable-x86_64-pc-windows-gnullvm`）
- **WebView2**：Windows 11 已系统内置 Microsoft Edge WebView2 Runtime
- **Node.js *(可选)***：用于前端 `node --check ui/app.js` 快速语法校验
- **Python `3.10 ~ 3.13` *(可选)***：用于调试离线语音伴生脚本、`Org Studio`、`Creator Studio` 及运行 Python 回归单测

---

## 2. 编译与测试验证流程

每次提交 PR 前，请确保以下 4 项检查全部通过：

```powershell
# 1. Rust 全量单元测试（覆盖切窗状态机、DDC/CI、进程树、混音、文件台、Gemini 协议等）
cargo test --lib

# 2. Release 双二进制编译（immersive-deck.exe + deck-alttab.exe）
cargo build --release --bins

# 3. 前端主控制器语法检查
node --check ui/app.js

# 4. Python 单元测试（唤醒引擎、守护进程、Org Studio、Creator Studio）
python -m unittest discover -s tests -p "test_*.py"
python -m unittest discover -s scripts/org_studio -p "test_*.py"
python -m unittest discover -s scripts/creator_studio -p "test_*.py"
```

如需构建可分发的纯净便携包：
```powershell
powershell -ExecutionPolicy Bypass -File scripts/package_release.ps1
```

---

## 3. 核心架构与性能红线

1. **严禁在 `ImmersiveDeck.exe` 主进程注册 `WH_KEYBOARD_LL` / `WH_MOUSE_LL` 或注入外部进程**：
   - 任何低级键盘桥接逻辑必须严格限制在可选独立微进程 `src/bin/deck_alttab.rs` 中，且必须保留 `is_fullscreen_app_active()` 全屏游戏零延迟放行。
2. **严禁阻塞 `tao` Win32 主事件循环线程**：
   - 磁盘读写、进程枚举、WMI/注册表查询、`ShellExecuteW` 启动外部程序、网络请求及剪贴板大图解码必须放入后台工作线程或合并队列，再通过 `EventLoopProxy<UserEvent>` 回传 UI。
3. **全屏游戏零打扰**：
   - 新增任何定时轮询或后台观察器时，前端必须判断 `if (state.deckPaused) return;`，后端必须判断 `if is_fullscreen_game_active() { continue; }`。
4. **零本机硬编码路径**：
   - 严禁提交包含个人用户名（`C:\Users\<name>`）、私有盘符目录、`.cargo/config.toml` 本机链接器路径、`__pycache__/*.pyc` 或任何 `*_secret.json` 密钥文件的代码。所有动态路径一律通过 `%LOCALAPPDATA%`、`%USERPROFILE%`、注册表或相对 `std::env::current_exe()` 运行时解析。
5. **UI 视觉一致性**：
   - 所有弹窗与抽屉统一遵循 VisionOS 深色液态玻璃语言（`:root { color-scheme: dark; }`、半透明毛玻璃背景、细边框高光、`closeAllFloatingModals` 互斥层级与 `Escape` 键盘焦点隔离），避免使用原生白色 `window.prompt` / `window.alert`。

---

## 4. Commit 规范

推荐使用语义化 Conventional Commits：
- `feat:` 新增功能模块或交互能力
- `fix:` 修复 Bug、卡顿或焦点泄漏
- `perf:` 采样开销、内存占用或帧率优化
- `docs:` 文档与注释更新
- `chore:` 构建脚本、CI 或依赖整理

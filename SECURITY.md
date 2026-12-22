# 安全与隐私策略 (SECURITY)

## 1. 本地优先与隐私边界

**ImmersiveDeck** 遵循严格的 **Local-First（本地优先）** 原则：
- **无遥测、无账号强制绑定**：程序不包含任何第三方统计埋点或后台数据回传。
- **密钥本机隔离存储**：用户在界面中配置的任何 API Key（如 Google Gemini API Key、DeepSeek / OpenAI 兼容密钥、TTS 密钥）仅保存在用户本机 `%LOCALAPPDATA%\ImmersiveDeck\*_secret.json` 中，绝不写入项目源码目录或便携打包目录（`scripts/package_release.ps1` 内置敏感文件拦截校验）。
- **本地媒体服务鉴权**：内置 `127.0.0.1` 媒体服务器仅绑定回环网卡，且每个会话生成高熵随机 Token 并校验允许访问的目录白名单，防止跨站请求读取本机任意文件。
- **手机局域网快传安全**：局域网快传默认**关闭（端口零暴露）**；仅在用户手动点击开启时绑定随机临时端口并生成一次性会话 Token 二维码，请求行未通过 Token 校验前拒绝读取请求头与请求体，点击关闭后立即释放套接字。

## 2. 游戏反作弊与系统稳定性边界

- `ImmersiveDeck.exe` **绝不**向任何游戏或第三方进程注入 DLL、修改内存或安装内核驱动，**绝不**在主进程挂载全局 `WH_KEYBOARD_LL` / `WH_MOUSE_LL` 钩子。
- 系统进程管理模块内置关键系统进程保护白名单（`csrss`、`lsass`、`dwm`、`svchost`、`winlogon`、`explorer` 等），默认采用 `WM_CLOSE` 温和退出机制，并在极速文件台中采用 Windows 原生回收站（`FOF_ALLOWUNDO`）而非不可逆物理删除。

## 3. 安全漏洞反馈

如果你在本项目中发现了潜在的安全隐患（如本地服务越权访问、命令注入或敏感信息泄露风险），请勿在公开 Issue 中直接披露完整利用细节，优先通过 GitHub Security Advisories（**Report a vulnerability**）私密提交，我们将第一时间响应并修复。

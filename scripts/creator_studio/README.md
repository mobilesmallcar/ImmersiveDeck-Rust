# Creator Studio（5部门协作流水线 · 爆款拉片 · 剪映草稿 · NVENC硬编直出 · 小红书卡片）

一套「平时单总控零运维、随时可扩编多团队、任意环节红灯 3 秒定位」的本地创作流水线：

## 一、5 部门协作与故障定位（推荐日常入口）

```powershell
# 1. 初始化一个 5 工位标准项目（01_intel / 02_script / 03_audio / 04_media / 05_ops）
python scripts/creator_studio/studio.py init-project "AI剪辑提效实测" --root ./creator_projects --platform both

# 2. 全链路自动质检（检查违禁词、前3秒钩子、字幕行宽、画幅安全区、小红书20字标题红线）
python scripts/creator_studio/studio.py check ./creator_projects/20261222_AI剪辑提效实测

# 3. 哪一环出问题，只单独重跑那一环（前序成果 100% 复用）
python scripts/creator_studio/studio.py run-stage ./creator_projects/20261222_AI剪辑提效实测 --stage 04_media

# 4. 发后 24 小时流量数据自动定责归因（定位改封面、改钩子还是改正文）
python scripts/creator_studio/studio.py diagnose ./creator_projects/20261222_AI剪辑提效实测 ./metrics.json

# 5. 生成离线可视化 5 部门排障看板（浏览器直接打开）
python scripts/creator_studio/studio.py dashboard --root ./creator_projects
```

> 部门角色 SOP 卡片位于 `roles/`（`01_intel.md` ~ `06_critic.md` + `team_manifest.json`）：平时单人按卡全包，批量或红蓝对抗时一键派独立子 Agent 接单。

## 二、底层原子引擎命令

```powershell
# 环境体检（FFmpeg NVENC / yt-dlp / pyJianYingDraft / Edge / 剪映目录）
python scripts/creator_studio/studio.py doctor

# 爆款视频拉片拆解 -> blueprint.json + 分镜首帧 + report.html
python scripts/creator_studio/studio.py analyze "https://..." -o ./out/viral_01

# 路子 1：0.5 秒直写剪映专业版草稿
python scripts/creator_studio/studio.py jianying ./job_jianying.json

# 路子 1 补充：按爆款蓝图秒数预先裁切素材包（给剪映官方「剪同款」10秒替换）
python scripts/creator_studio/studio.py slice-slots ./out/viral_01/blueprint.json -o ./out/slots clip1.mp4 clip2.mp4

# 路子 2：不碰剪映，NVIDIA NVENC (h264_nvenc) 硬编直出 9:16 成片
python scripts/creator_studio/studio.py render ./job_render.json

# 路子 2：小红书 3:4 (1242x1660) 独家图文套图并行渲染（editorial/minimal/cyber/warm）
python scripts/creator_studio/studio.py xhs ./deck_xhs.json -o ./out/xhs_01
```

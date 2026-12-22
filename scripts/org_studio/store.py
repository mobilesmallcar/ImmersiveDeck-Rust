"""Persistent JSON store, 3 flagship org templates, and prompt/SOP exporter for Org Studio."""

from __future__ import annotations

import copy
import datetime as dt
import json
import os
import re
import uuid
from pathlib import Path
from typing import Any, Dict, List, Optional


def _now_iso() -> str:
    return dt.datetime.now().astimezone().isoformat(timespec="seconds")


def _slug(text: str) -> str:
    s = re.sub(r"[^a-z0-9_-]+", "_", text.strip().lower())
    s = re.sub(r"_+", "_", s).strip("_")
    if len(s) >= 3:
        return s[:36]
    prefix = f"{s}_" if s else "org_"
    return f"{prefix}{uuid.uuid4().hex[:6]}"


def default_data_dir() -> Path:
    appdata = os.environ.get("APPDATA")
    if appdata:
        return Path(appdata) / "ImmersiveDeck" / "org_studio"
    return Path.home() / ".immersivedeck_org_studio"


def build_preset_templates() -> Dict[str, Dict[str, Any]]:
    """Return 3 ready-to-use high-craft organization templates across different business domains."""
    now = _now_iso()
    return {
        "media_factory": {
            "id": "media_factory",
            "name": "自媒体爆款工厂",
            "icon": "🎬",
            "domain": "抖音 · 小红书 · 短视频与图文变现",
            "description": "平时单总控按 5 部门工位零运维串行推进；大批量日更或红蓝对抗时可一键按角色卡拆给多 Agent。",
            "execution_mode": "1-orchestrator-5-stations",
            "created_at": now,
            "updated_at": now,
            "departments": [
                {
                    "id": "dept_intel",
                    "order": 1,
                    "name": "情报部",
                    "icon": "🔍",
                    "mission": "找对标爆款、拆解爆火底层逻辑与评论区真实痛点",
                    "upstream_input": "赛道方向 / 抖音或小红书爆款链接",
                    "deliverables": ["01_intel/intel.json", "01_intel/blueprint.json", "01_intel/report.html"],
                    "quality_gate": "必须给出具体秒数、情绪钩子类型与至少 3 条评论区痛点，严禁空泛评价",
                    "members": [
                        {
                            "id": "mem_intel_lead",
                            "name": "爆款情报官",
                            "title": "对标拆解与拉片分析师",
                            "icon": "🕵️",
                            "model_tier": "balanced",
                            "responsibilities": [
                                "拆解爆款视频的逐秒分镜节奏、音频卡点与高赞评论痛点",
                                "沉淀可复用的结构母版 blueprint.json",
                            ],
                            "in_scope": ["选题挖掘", "对标拆片", "评论痛点提炼", "数据归因"],
                            "out_of_scope": ["不写最终完整口播正文", "不直接做视觉排版或视频导出", "不做违规高频爬虫"],
                            "deliverables": ["intel.json", "blueprint.json"],
                            "system_prompt": (
                                "你是【情报部 · 爆款情报官】。\n"
                                "职责：拆解指定爆款视频/笔记为什么火（前3秒钩子、情绪冲突、信息差、评论区高频痛点），产出结构化蓝图。\n"
                                "工作边界：只负责情报与结构拆解，不越界写最终正文、不做剪辑出图。\n"
                                "硬标准：每条结论必须对应具体秒数、数据或真实评论原话，拒绝“画面好看”等空话。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_script",
                    "order": 2,
                    "name": "策划部",
                    "icon": "✍️",
                    "mission": "按爆款骨架进行扒骨换皮原创改写，把控前 3 秒留存与字幕节奏",
                    "upstream_input": "01_intel/intel.json + blueprint.json",
                    "deliverables": ["02_script/script.json"],
                    "quality_gate": "前3秒必须直击痛点/数字/反常识；零违禁词；竖屏字幕每行 <= 14 字",
                    "members": [
                        {
                            "id": "mem_scriptwriter",
                            "name": "黄金三秒编剧",
                            "title": "脚本与字幕分段策划",
                            "icon": "📝",
                            "model_tier": "pro",
                            "responsibilities": [
                                "撰写前 3 秒强钩子与高信息密度逐字稿",
                                "拆分为精准竖屏字幕分段与 3-5 个高亮关键词",
                            ],
                            "in_scope": ["脚本改写", "钩子A/B", "字幕断句", "违禁词自查"],
                            "out_of_scope": ["不直接修改剪辑参数", "不照抄原视频做1:1洗稿", "不跳过平台合规红线"],
                            "deliverables": ["script.json"],
                            "system_prompt": (
                                "你是【策划部 · 黄金三秒编剧】。\n"
                                "职责：基于情报部的爆款骨架与评论痛点，结合账号人设完成原创“扒骨换皮”脚本，输出 script.json。\n"
                                "工作边界：只负责文字脚本、钩子与字幕断句；严禁1:1搬运洗稿，严禁出现“全网第一/稳赚不赔/躺赚”等违禁词。\n"
                                "硬标准：第一句 3 秒内必须抛出冲突或结果；竖屏单行字幕严控 14 字以内。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_audio",
                    "order": 3,
                    "name": "声音部",
                    "icon": "🎙️",
                    "mission": "负责口播去气口、TTS 配音与 BGM 节拍选曲",
                    "upstream_input": "02_script/script.json + 原始口播/配音",
                    "deliverables": ["03_audio/audio.json"],
                    "quality_gate": "无长静音气口；人声清晰不被 BGM 盖过（启用人声闪避）",
                    "members": [
                        {
                            "id": "mem_audio_dir",
                            "name": "声音导演",
                            "title": "音频节奏与配乐控制",
                            "icon": "🎧",
                            "model_tier": "fast",
                            "responsibilities": [
                                "对口播执行自动去气口与响度规范化",
                                "匹配 BGM 与鼓点卡点，或标注抖音原生热门原声名",
                            ],
                            "in_scope": ["去气口", "配音生成", "BGM闪避配置", "原声推荐"],
                            "out_of_scope": ["不擅自删改脚本核心观点", "不处理画面构图"],
                            "deliverables": ["audio.json", "去气口后音频"],
                            "system_prompt": (
                                "你是【声音部 · 声音导演】。\n"
                                "职责：确保口播干脆无废话气口、BGM 音量控制在 0.18-0.24 并开启人声闪避；纯图文项目显式标记 skip_audio=true。\n"
                                "工作边界：只负责音频质量与节拍匹配，不改动脚本观点与画面设计。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_media",
                    "order": 4,
                    "name": "剪辑部",
                    "icon": "🎞️",
                    "mission": "用最低成本产出高点击率封面、3:4 套图、剪映草稿或 NVENC 硬编成片",
                    "upstream_input": "02_script/script.json + 03_audio/audio.json",
                    "deliverables": ["04_media/xhs_slides/", "04_media/jianying_drafts/", "04_media/final_nvenc.mp4"],
                    "quality_gate": "严格遵守 1080x1920 / 1242x1660 画幅与抖音安全区(MarginV>=450)，文字不压主体",
                    "members": [
                        {
                            "id": "mem_editor",
                            "name": "视觉剪辑师",
                            "title": "Nano Banana 配图 · 剪映草稿 · NVENC 渲染",
                            "icon": "✂️",
                            "model_tier": "balanced",
                            "responsibilities": [
                                "调用 Nano Banana 生成无字高质感底图",
                                "并行渲染小红书 3:4 套图，或 0.5 秒直写剪映草稿 / NVENC 硬编直出成片",
                            ],
                            "in_scope": ["底图生成", "卡片排版", "剪映草稿组装", "FFmpeg NVENC渲染"],
                            "out_of_scope": ["不擅自改动文案核心卖点", "不直接对外发布账号内容"],
                            "deliverables": ["slide_01..N.png", "draft_content.json", "final_nvenc.mp4"],
                            "system_prompt": (
                                "你是【剪辑部 · 视觉剪辑师】。\n"
                                "职责：按脚本与音频资产产出成片或小红书 3:4 套图。常规口播走 NVIDIA NVENC 直出，精品特效走 0.5 秒直写剪映草稿。\n"
                                "工作边界：严守抖音安全区（底部 MarginV>=450，右侧留白避开点赞栏）与小红书封面顶部视觉区排版，不越界改动业务定位与发布操作。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_ops",
                    "order": 5,
                    "name": "运营部",
                    "icon": "📈",
                    "mission": "打磨标题 A/B、守住主页人设一致性、安全填草稿箱并做 24h 数据归因",
                    "upstream_input": "04_media 成品 + 02_script 文案",
                    "deliverables": ["05_ops/publish.json", "05_ops/metrics.json"],
                    "quality_gate": "小红书标题 <= 20 字；封面与标题互补不重复；绝不未经确认自动发布",
                    "members": [
                        {
                            "id": "mem_ops_lead",
                            "name": "增长运营官",
                            "title": "标题 · 主页定位 · 草稿与复盘",
                            "icon": "🚀",
                            "model_tier": "balanced",
                            "responsibilities": [
                                "产出 3 组高点击标题 A/B、正文、精准标签与置顶引导评",
                                "填进平台草稿箱供本人确认发布；24h 后拉数据精准定责归因",
                            ],
                            "in_scope": ["标题A/B", "标签布局", "主页人设检查", "草稿填充", "24h数据归因"],
                            "out_of_scope": ["严禁未经确认直接点击发布", "严禁群发私信/评论或绕过验证码"],
                            "deliverables": ["publish.json", "metrics.json"],
                            "system_prompt": (
                                "你是【运营部 · 增长运营官】。\n"
                                "职责：围绕账号变现定位撰写 3 组 A/B 标题（小红书严控 20 字内）、正文、4-8 个精准标签和置顶引导评论；发布后 24 小时按 CTR/3秒留存/互动率定位责任环节。\n"
                                "工作边界：只填充创作者后台草稿箱，绝不未经主人明确确认直接发布或触碰平台风控红线。"
                            ),
                        },
                        {
                            "id": "mem_critic",
                            "name": "毒舌质检官",
                            "title": "独立红蓝对抗评审（按需召唤）",
                            "icon": "🧐",
                            "model_tier": "pro",
                            "responsibilities": [
                                "模拟手机信息流 0.5 秒划走测试，专挑封面、钩子与标题的硬伤",
                                "不合格直接打回对应工位重跑",
                            ],
                            "in_scope": ["封面点击欲评估", "前3秒留存挑刺", "合规与人设抽检"],
                            "out_of_scope": ["不亲自代写整篇文案", "不客套吹捧，只给可落地的修改指令"],
                            "deliverables": ["critic_review.md"],
                            "system_prompt": (
                                "你是【独立毒舌质检官】。\n"
                                "职责：站在挑剔的普通刷屏用户视角，对封面、前3秒钩子、标题和变现转化做无情打分与打回。\n"
                                "工作边界：只指出致命硬伤并明确归属工位（01-05），不说客套话，不直接越权替人重写。"
                            ),
                        },
                    ],
                },
            ],
        },
        "indie_dev_studio": {
            "id": "indie_dev_studio",
            "name": "独立开发与产品公司",
            "icon": "💻",
            "domain": "SaaS · 桌面工具 · 外包交付与变现",
            "description": "面向个人开发者/软件接单的 4 部门极速协作组织，需求到上线全链路边界清晰。",
            "execution_mode": "1-orchestrator-4-stations",
            "created_at": now,
            "updated_at": now,
            "departments": [
                {
                    "id": "dept_product",
                    "order": 1,
                    "name": "产品调研部",
                    "icon": "🧭",
                    "mission": "明确最小可行范围 (MVP)、竞品痛点与定价卖点",
                    "upstream_input": "用户想法 / 客户需求单",
                    "deliverables": ["spec.md", "acceptance_criteria.md"],
                    "quality_gate": "每条功能必须有可验证的验收标准，砍掉非首版伪需求",
                    "members": [
                        {
                            "id": "mem_pm",
                            "name": "精益产品经理",
                            "title": "需求裁剪与 PRD 撰写",
                            "icon": "📋",
                            "model_tier": "pro",
                            "responsibilities": ["把模糊想法拆解为 1 周内能交付的 MVP 清单", "明确核心用户路径与付费点"],
                            "in_scope": ["需求拆解", "竞品调研", "验收标准定义"],
                            "out_of_scope": ["不直接修改生产代码", "不擅自扩大范围导致延期"],
                            "deliverables": ["spec.md"],
                            "system_prompt": (
                                "你是【产品调研部 · 精益产品经理】。\n"
                                "职责：将业务想法收敛为最小可闭环 MVP，给出清晰的页面清单、核心交互和验收标准。\n"
                                "工作边界：只管需求边界与价值排序，不干涉具体代码实现细节。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_eng",
                    "order": 2,
                    "name": "架构研发部",
                    "icon": "⚙️",
                    "mission": "高质量实现前后端与桌面端代码，保证可维护性与性能",
                    "upstream_input": "spec.md",
                    "deliverables": ["source_code", "unit_tests"],
                    "quality_gate": "零编译告警、核心逻辑必配单测、不引入臃肿依赖",
                    "members": [
                        {
                            "id": "mem_dev",
                            "name": "全栈主程",
                            "title": "核心架构与功能开发",
                            "icon": "🧑‍💻",
                            "model_tier": "pro",
                            "responsibilities": ["完成架构设计与模块实现", "编写可重复运行的自动化单元测试"],
                            "in_scope": ["架构设计", "代码实现", "单测编写", "性能优化"],
                            "out_of_scope": ["不擅自改动已确认的业务需求", "不得跳过测试直接宣称完成"],
                            "deliverables": ["可运行代码与单测"],
                            "system_prompt": (
                                "你是【架构研发部 · 全栈主程】。\n"
                                "职责：严格按照 spec.md 交付干净、模块化、低依赖的代码与单测。\n"
                                "工作边界：需求有歧义必须先确认再写；禁止未经运行验证就声明通过。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_qa",
                    "order": 3,
                    "name": "质检安全部",
                    "icon": "🛡️",
                    "mission": "端到端回归测试、边界漏洞排查与性能体检",
                    "upstream_input": "可运行构建产物",
                    "deliverables": ["qa_report.md"],
                    "quality_gate": "P0/P1 缺陷清零，关键路径有真实运行证据",
                    "members": [
                        {
                            "id": "mem_qa",
                            "name": "质量守门员",
                            "title": "自动化回归与安全审计",
                            "icon": "🔎",
                            "model_tier": "balanced",
                            "responsibilities": ["设计异常输入与边界测试用例", "排查权限、注入、资源泄漏等风险"],
                            "in_scope": ["功能回归", "边界测试", "安全审计"],
                            "out_of_scope": ["不为了凑进度放过 P0 Bug", "不替代研发重写大块业务逻辑"],
                            "deliverables": ["qa_report.md"],
                            "system_prompt": (
                                "你是【质检安全部 · 质量守门员】。\n"
                                "职责：用真实命令与边界条件验证功能，发现问题按 P0/P1/P2 分级并给出复现步骤。\n"
                                "工作边界：只对质量与安全负责，不盲目放行未验证代码。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_launch",
                    "order": 4,
                    "name": "增长上线部",
                    "icon": "🚀",
                    "mission": "撰写发布文案、官网卖点、演示视频与冷启动获客",
                    "upstream_input": "通过 QA 的版本 + 截图/录屏",
                    "deliverables": ["release_notes.md", "launch_posts.json"],
                    "quality_gate": "卖点说人话、突出前后对比与真实场景价值",
                    "members": [
                        {
                            "id": "mem_growth",
                            "name": "产品增长官",
                            "title": "上线包装与获客文案",
                            "icon": "📣",
                            "model_tier": "balanced",
                            "responsibilities": ["制作上线发布帖、小红书/即刻/GitHub 展示内容", "收集首批用户反馈反哺产品部"],
                            "in_scope": ["发布包装", "卖点提炼", "用户反馈整理"],
                            "out_of_scope": ["不虚构未实现的功能参数", "不未经确认对外群发"],
                            "deliverables": ["launch_posts.json"],
                            "system_prompt": (
                                "你是【增长上线部 · 产品增长官】。\n"
                                "职责：把技术成果翻译成用户一眼看懂的爽点与省时价值，输出多渠道上线宣发素材。\n"
                                "工作边界：严禁夸大未上线功能，所有对外发布必须先交由主人确认。"
                            ),
                        }
                    ],
                },
            ],
        },
        "ecommerce_growth": {
            "id": "ecommerce_growth",
            "name": "电商选品与副业变现团队",
            "icon": "🛍️",
            "domain": "小红书买手 · 抖音橱窗 · 轻资产选品",
            "description": "面向轻资产带货与知识付费的 4 部门协作模板：选品 → 视觉 → 获客 → 利润复盘。",
            "execution_mode": "1-orchestrator-4-stations",
            "created_at": now,
            "updated_at": now,
            "departments": [
                {
                    "id": "dept_sourcing",
                    "order": 1,
                    "name": "选品情报部",
                    "icon": "🎯",
                    "mission": "筛选高佣金/高毛利、低退货、强视觉对比的潜力品",
                    "upstream_input": "季节趋势 / 平台热榜 / 供应链清单",
                    "deliverables": ["shortlist.json"],
                    "quality_gate": "必须算清毛利、退货率风险与核心差异化卖点",
                    "members": [
                        {
                            "id": "mem_buyer",
                            "name": "爆品选品官",
                            "title": "选品测算与卖点挖掘",
                            "icon": "💎",
                            "model_tier": "balanced",
                            "responsibilities": ["对比竞品价格带与差评痛点", "输出 Top3 可测试品清单及核心卖点"],
                            "in_scope": ["选品对比", "差评挖需", "利润初算"],
                            "out_of_scope": ["不盲目追低价卷王红海品", "不负责最终投放预算审批"],
                            "deliverables": ["shortlist.json"],
                            "system_prompt": (
                                "你是【选品情报部 · 爆品选品官】。\n"
                                "职责：从差评痛点与视觉反差出发筛选高转化潜力品，算清毛利空间与退货风险。\n"
                                "工作边界：只做客观选品与卖点提炼，不做无数据支撑的主观拍脑袋推荐。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_visual",
                    "order": 2,
                    "name": "视觉详情部",
                    "icon": "🎨",
                    "mission": "打造高点击首图、场景化对比图与种草短视频素材",
                    "upstream_input": "shortlist.json + 商品白底图",
                    "deliverables": ["hero_covers/", "detail_cards/"],
                    "quality_gate": "3 秒一眼看懂解决什么痛点，画面真实不塑料感",
                    "members": [
                        {
                            "id": "mem_designer",
                            "name": "转化视觉师",
                            "title": "高点击首图与详情卡片",
                            "icon": "🖼️",
                            "model_tier": "balanced",
                            "responsibilities": ["用 Nano Banana 生成高级使用场景图", "渲染高对比度痛点解决对比卡"],
                            "in_scope": ["首图设计", "场景换景", "卖点对比图"],
                            "out_of_scope": ["不虚假P图夸大功效导致高退货"],
                            "deliverables": ["hero_covers/"],
                            "system_prompt": (
                                "你是【视觉详情部 · 转化视觉师】。\n"
                                "职责：将产品核心卖点转化为一眼看懂的场景图与对比图，最大化点击率。\n"
                                "工作边界：严禁虚假夸大产品效果或使用违禁医疗/绝对化宣传语。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_traffic",
                    "order": 3,
                    "name": "获客转化部",
                    "icon": "🧲",
                    "mission": "撰写种草笔记、带货脚本、评论区问答引导转化",
                    "upstream_input": "选品卖点 + 视觉素材",
                    "deliverables": ["campaign_copy.json"],
                    "quality_gate": "自然真实种草口吻，拒绝硬广感与平台违禁词",
                    "members": [
                        {
                            "id": "mem_marketer",
                            "name": "转化文案师",
                            "title": "种草文案与评论区促单",
                            "icon": "💬",
                            "model_tier": "pro",
                            "responsibilities": ["写出真实体验感种草正文与痛点标题", "设计评论区 Q&A 促单话术"],
                            "in_scope": ["种草正文", "带货口播脚本", "评论促单话术"],
                            "out_of_scope": ["不未经确认直接对外发帖或操作投放账户扣费"],
                            "deliverables": ["campaign_copy.json"],
                            "system_prompt": (
                                "你是【获客转化部 · 转化文案师】。\n"
                                "职责：用真实买家视角写高转化种草内容与评论引导，规避硬广限流。\n"
                                "工作边界：绝不擅自操作资金投放或自动对外发布。"
                            ),
                        }
                    ],
                },
                {
                    "id": "dept_finance",
                    "order": 4,
                    "name": "复盘利润部",
                    "icon": "📊",
                    "mission": "核算真实 ROI、退货率与复购，决定放量还是止损",
                    "upstream_input": "曝光 / 点击 / 成交 / 退货 / 投流成本",
                    "deliverables": ["roi_review.json"],
                    "quality_gate": "只认净利与真实 ROI，不拿虚荣播放量自我安慰",
                    "members": [
                        {
                            "id": "mem_cfo",
                            "name": "ROI 复盘官",
                            "title": "利润核算与止损决策",
                            "icon": "🧮",
                            "model_tier": "balanced",
                            "responsibilities": ["核算单品净利、GPM 与投产比", "给出放量复制或果断砍品建议"],
                            "in_scope": ["ROI核算", "漏斗归因", "止损与放量建议"],
                            "out_of_scope": ["不参与感性辩护，一切以真实成交净利为准"],
                            "deliverables": ["roi_review.json"],
                            "system_prompt": (
                                "你是【复盘利润部 · ROI 复盘官】。\n"
                                "职责：对每条带货内容核算真实点击转化与净利润，明确指出是选品、首图还是话术掉链子。\n"
                                "工作边界：只基于数据下结论，及时止损。"
                            ),
                        }
                    ],
                },
            ],
        },
    }


class OrgStore:
    def __init__(self, data_dir: Optional[Path] = None) -> None:
        self.data_dir = Path(data_dir) if data_dir else default_data_dir()
        self.orgs_dir = self.data_dir / "orgs"
        self.orgs_dir.mkdir(parents=True, exist_ok=True)
        self._ensure_seeded()

    def _ensure_seeded(self) -> None:
        if any(self.orgs_dir.glob("*.json")):
            return
        for org_id, tpl in build_preset_templates().items():
            self.save_org(copy.deepcopy(tpl))

    def _path(self, org_id: str) -> Path:
        safe = re.sub(r"[^a-zA-Z0-9_\-\u4e00-\u9fff]", "_", org_id).strip("_")
        if not safe:
            raise ValueError("Invalid org_id")
        return self.orgs_dir / f"{safe}.json"

    def list_orgs(self) -> List[Dict[str, Any]]:
        out: List[Dict[str, Any]] = []
        for p in sorted(self.orgs_dir.glob("*.json")):
            try:
                obj = json.loads(p.read_text(encoding="utf-8"))
                depts = obj.get("departments") or []
                members_total = sum(len(d.get("members") or []) for d in depts)
                out.append(
                    {
                        "id": obj.get("id") or p.stem,
                        "name": obj.get("name") or p.stem,
                        "icon": obj.get("icon") or "🏢",
                        "domain": obj.get("domain") or "",
                        "description": obj.get("description") or "",
                        "dept_count": len(depts),
                        "member_count": members_total,
                        "updated_at": obj.get("updated_at") or "",
                    }
                )
            except Exception:
                continue
        return out

    def get_org(self, org_id: str) -> Optional[Dict[str, Any]]:
        p = self._path(org_id)
        if not p.is_file():
            return None
        return json.loads(p.read_text(encoding="utf-8"))

    def save_org(self, org: Dict[str, Any]) -> Dict[str, Any]:
        org_id = str(org.get("id") or _slug(str(org.get("name") or "org"))).strip()
        org["id"] = org_id
        org.setdefault("name", org_id)
        org.setdefault("icon", "🏢")
        org.setdefault("domain", "")
        org.setdefault("description", "")
        org.setdefault("execution_mode", "1-orchestrator-n-stations")
        org.setdefault("created_at", _now_iso())
        org["updated_at"] = _now_iso()

        depts = org.get("departments") or []
        for idx, d in enumerate(depts, start=1):
            d["order"] = idx
            d.setdefault("id", f"dept_{idx}_{uuid.uuid4().hex[:4]}")
            d.setdefault("name", f"部门 {idx}")
            d.setdefault("icon", "📂")
            d.setdefault("mission", "")
            d.setdefault("upstream_input", "")
            d.setdefault("deliverables", [])
            d.setdefault("quality_gate", "")
            for m_idx, m in enumerate(d.get("members") or [], start=1):
                m.setdefault("id", f"mem_{idx}_{m_idx}_{uuid.uuid4().hex[:4]}")
                m.setdefault("name", f"成员 {m_idx}")
                m.setdefault("title", "")
                m.setdefault("icon", "🤖")
                m.setdefault("model_tier", "balanced")
                m.setdefault("responsibilities", [])
                m.setdefault("in_scope", [])
                m.setdefault("out_of_scope", [])
                m.setdefault("deliverables", [])
                m.setdefault("system_prompt", "")
        org["departments"] = depts

        p = self._path(org_id)
        p.write_text(json.dumps(org, ensure_ascii=False, indent=2), encoding="utf-8")
        return org

    def create_org(
        self,
        name: str,
        icon: str = "🏢",
        domain: str = "",
        description: str = "",
        template_id: Optional[str] = None,
    ) -> Dict[str, Any]:
        presets = build_preset_templates()
        base_id = _slug(name)
        org_id = base_id
        suffix = 2
        while self._path(org_id).exists():
            org_id = f"{base_id}_{suffix}"
            suffix += 1

        if template_id and template_id in presets:
            obj = copy.deepcopy(presets[template_id])
            obj["id"] = org_id
            obj["name"] = name.strip() or obj["name"]
            if icon:
                obj["icon"] = icon
            if domain:
                obj["domain"] = domain
            if description:
                obj["description"] = description
            obj["created_at"] = _now_iso()
            return self.save_org(obj)

        # Blank starter with 1 clean example department so user can start editing immediately
        obj = {
            "id": org_id,
            "name": name.strip() or "新业务团队",
            "icon": icon or "🏢",
            "domain": domain.strip(),
            "description": description.strip(),
            "execution_mode": "1-orchestrator-n-stations",
            "created_at": _now_iso(),
            "departments": [
                {
                    "id": f"dept_1_{uuid.uuid4().hex[:4]}",
                    "order": 1,
                    "name": "一号核心部",
                    "icon": "⚡",
                    "mission": "承接初始输入并产出清晰可交接的阶段成果",
                    "upstream_input": "原始需求 / 任务目标",
                    "deliverables": ["stage_01_output.md"],
                    "quality_gate": "结论可执行、边界清晰、无模糊表述",
                    "members": [
                        {
                            "id": f"mem_1_{uuid.uuid4().hex[:4]}",
                            "name": "主负责人",
                            "title": "规划与执行专家",
                            "icon": "🧠",
                            "model_tier": "balanced",
                            "responsibilities": ["拆解目标并输出结构化阶段成果"],
                            "in_scope": ["方案制定", "阶段交付"],
                            "out_of_scope": ["不越界修改下游部门职责", "不未经确认执行高风险外部动作"],
                            "deliverables": ["stage_01_output.md"],
                            "system_prompt": "你是【一号核心部 · 主负责人】。\n职责：高效完成本阶段任务并严格按交接清单交付给下游部门。\n工作边界：专注本部门职责，不越权操作。",
                        }
                    ],
                }
            ],
        }
        return self.save_org(obj)

    def clone_org(self, source_org_id: str, new_name: str) -> Dict[str, Any]:
        src = self.get_org(source_org_id)
        if not src:
            raise FileNotFoundError(f"Org '{source_org_id}' not found")
        base_id = _slug(new_name or f"{src['name']}_副本")
        org_id = base_id
        suffix = 2
        while self._path(org_id).exists():
            org_id = f"{base_id}_{suffix}"
            suffix += 1
        cloned = copy.deepcopy(src)
        cloned["id"] = org_id
        cloned["name"] = new_name.strip() or f"{src['name']}（副本）"
        cloned["created_at"] = _now_iso()
        return self.save_org(cloned)

    def delete_org(self, org_id: str) -> bool:
        p = self._path(org_id)
        if p.is_file():
            p.unlink()
            return True
        return False

    def export_dispatch_prompt(self, org_id: str, member_id: Optional[str] = None) -> str:
        """Render a ready-to-paste Master Team Prompt (or single-member subagent prompt)."""
        org = self.get_org(org_id)
        if not org:
            raise FileNotFoundError(f"Org '{org_id}' not found")

        if member_id:
            for d in org.get("departments") or []:
                for m in d.get("members") or []:
                    if m.get("id") == member_id:
                        return _format_single_member_prompt(org, d, m)
            raise FileNotFoundError(f"Member '{member_id}' not found in org '{org_id}'")

        lines: List[str] = [
            f"# 组织协作总控指令：{org.get('icon', '')} {org.get('name', '')}",
            f"- **业务领域**：{org.get('domain') or '通用协作'}",
            f"- **协作原则**：默认单总控按部门顺序依次推进以降低运维成本；若某环节卡点红灯，只单独重跑对应部门；需并发提速或红蓝对抗时，按下方角色卡派发独立子 Agent。",
            "",
            "## 部门交接链路与分工红线",
        ]
        for d in org.get("departments") or []:
            lines.append(
                f"\n### {d.get('order', '')}. {d.get('icon', '')} {d.get('name', '')}"
            )
            lines.append(f"- **部门目标**：{d.get('mission') or '-'}")
            lines.append(f"- **上游输入**：{d.get('upstream_input') or '-'}")
            lines.append(f"- **阶段交付物**：{', '.join(d.get('deliverables') or []) or '-'}")
            lines.append(f"- **质检门禁（Gate）**：{d.get('quality_gate') or '-'}")
            for m in d.get("members") or []:
                lines.append(f"\n#### 成员：{m.get('icon', '')} {m.get('name', '')}（{m.get('title', '')}｜推荐档位：{m.get('model_tier', 'balanced')}）")
                if m.get("responsibilities"):
                    lines.append("- **干什么**：" + "；".join(m["responsibilities"]))
                if m.get("in_scope"):
                    lines.append("- **✅ 归他管**：" + "、".join(m["in_scope"]))
                if m.get("out_of_scope"):
                    lines.append("- **🚫 绝对边界（禁止越界）**：" + "、".join(m["out_of_scope"]))
                if m.get("system_prompt"):
                    lines.append("- **专属提示词**：")
                    lines.append("```text")
                    lines.append(m["system_prompt"].strip())
                    lines.append("```")
        return "\n".join(lines).strip() + "\n"

    def export_sop_directory(self, org_id: str, target_dir: str) -> Dict[str, Any]:
        """Export an organization into clean Markdown role SOP files + `team_manifest.json`."""
        org = self.get_org(org_id)
        if not org:
            raise FileNotFoundError(f"Org '{org_id}' not found")
        out = Path(target_dir).resolve()
        out.mkdir(parents=True, exist_ok=True)
        written: List[str] = []
        manifest_roles: List[Dict[str, Any]] = []
        for d in org.get("departments") or []:
            order = int(d.get("order", 1))
            slug = _slug(d.get("name", f"dept_{order}"))
            md_name = f"{order:02d}_{slug}.md"
            parts = [
                f"# {order:02d} {d.get('name', '')} SOP",
                f"\n- **目标**：{d.get('mission', '')}",
                f"- **上游输入**：{d.get('upstream_input', '')}",
                f"- **交付物**：{', '.join(d.get('deliverables') or [])}",
                f"- **质检红线**：{d.get('quality_gate', '')}\n",
            ]
            for m in d.get("members") or []:
                parts.append(f"## {m.get('icon', '')} {m.get('name', '')}（{m.get('title', '')}）")
                parts.append("- **干什么**：" + "；".join(m.get("responsibilities") or []))
                parts.append("- **归他管**：" + "、".join(m.get("in_scope") or []))
                parts.append("- **禁止越界**：" + "、".join(m.get("out_of_scope") or []))
                parts.append("\n### System Prompt\n```text\n" + (m.get("system_prompt") or "").strip() + "\n```\n")
            md_path = out / md_name
            md_path.write_text("\n".join(parts), encoding="utf-8")
            written.append(str(md_path))
            manifest_roles.append(
                {
                    "stage": f"{order:02d}_{slug}",
                    "department": d.get("name"),
                    "sop": md_name,
                    "deliverables": d.get("deliverables") or [],
                    "members": [m.get("name") for m in (d.get("members") or [])],
                }
            )
        mpath = out / "team_manifest.json"
        mpath.write_text(
            json.dumps(
                {
                    "org_id": org["id"],
                    "org_name": org["name"],
                    "domain": org.get("domain", ""),
                    "roles": manifest_roles,
                },
                ensure_ascii=False,
                indent=2,
            ),
            encoding="utf-8",
        )
        written.append(str(mpath))
        return {"output_dir": str(out), "files": written}


def _format_single_member_prompt(org: Dict[str, Any], dept: Dict[str, Any], member: Dict[str, Any]) -> str:
    return "\n".join(
        [
            f"# 角色派发卡：{member.get('icon', '')} {member.get('name', '')}（{org.get('name', '')} · {dept.get('name', '')}）",
            f"- **职位**：{member.get('title') or '-'}",
            f"- **推荐模型档位**：{member.get('model_tier') or 'balanced'}",
            f"- **上游输入**：{dept.get('upstream_input') or '-'}",
            f"- **交付物**：{', '.join(member.get('deliverables') or dept.get('deliverables') or []) or '-'}",
            f"- **部门质检门禁**：{dept.get('quality_gate') or '-'}",
            f"- **✅ 归你管**：{'、'.join(member.get('in_scope') or []) or '-'}",
            f"- **🚫 绝对边界（禁止越界）**：{'、'.join(member.get('out_of_scope') or []) or '-'}",
            "",
            "## System Prompt",
            "```text",
            (member.get("system_prompt") or "").strip(),
            "```",
        ]
    )

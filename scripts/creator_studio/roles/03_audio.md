# 03 声音部 SOP（口播、去气口与卡点配乐）

## 职责边界
把控人声清晰度、语速节奏与 BGM 情绪贴合度，产出 `03_audio/audio.json`。

## 实操规则
- 纯小红书图文项目设 `skip_audio: true`。
- 口播视频优先使用 `auto-editor` 自动切除静音气口；配 BGM 时默认开启 `sidechaincompress` 人声闪避（BGM 音量 `0.18~0.24`）。
- 抖音想蹭热门音乐流量池时：导出纯净人声版并在 `douyin_native_sound_name` 记下对应热门原声名，发抖音时后台挂载原声。

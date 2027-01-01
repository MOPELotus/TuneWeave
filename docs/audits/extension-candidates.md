# 平台功能扩展候选池

本页接续历史扩展账本，记录已发现、暂不实施的功能。候选项不计入当前覆盖率，也不代表已有 API 或发布计划。

## 网易云音乐

| 功能 | 状态 | 参考与边界 |
| --- | --- | --- |
| 双人一起听 | 暂缓，2026-12-13 | [历史候选池](https://github.com/MOPELotus/TuneWeave/blob/0652b15fc10591f7bb45d064600728fa82d6d20f/docs/coverage/extensions/netease.md)中 9 个 `listentogether_*` 模块均为候选。包括建房、接受邀请、房间检查、状态、心跳、播放控制、队列同步与读取、结束房间。 |
| 多人一起听 | 暂缓，2026-12-13 | [原 Enhanced #279](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced/issues/279) 和[关闭未合并的 #309](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced/pull/309) 涉及匹配、房间成员、点歌队列、聊天和隐私设置。另跟踪 [Re-Enhanced #24](https://github.com/MFC-Creations/NeteaseCloudMusicApi/pull/24) 的多人房间模型及演示。若重启，需分开评估单次 API 调用和持续托管房间，明确心跳、重连、退出与账号写入的责任。 |

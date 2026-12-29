# 调研索引（2026-12-29）

分支：`research/s3-sync-and-spaces`。这里只放调研/需求讨论稿，**尚未改功能代码**；确认需求后再出正式设计稿并实现。

| 课题 | 文档 | 一句话结论 |
|---|---|---|
| 把云同步改成 S3 / 七牛云 Kodo 等对象存储 | [s3-sync.md](s3-sync.md) | 可行，推荐客户端直连 S3；复用现有同步引擎；七牛没有条件写，靠发布锁 + 写后读回；账号/云端历史/实时推送/网页端等功能会降级或缺失；粗估桌面可用版 8–12 个智能体日。 |
| 左侧空间栏 + 目录栏 + 多标签页 | [spaces-and-tabs.md](spaces-and-tabs.md) | 多标签页和顶层文件夹（空间）现有版本已有；要做的是「最左固定空间栏 + 当前侧栏变成只显示当前空间的目录栏（可固定/悬浮）」；中等改动，P1 约 3–5 个智能体日。 |
| 基于 Quiet 编辑器、用 Lakex 样式使用（核心需求已确认） | [rebuild-on-editor.md](rebuild-on-editor.md) | **核心目的：用 Lakex 的样式来使用 Quiet 的编辑器。** 推荐直接在 Quiet 上改壳，不先抽编辑器、不移植 Lakex 功能；UI+视觉约 8–15 个智能体日（约 1.5–3 周），独立品牌另加 2–4；抽编辑器另做新应用需额外 +15–30，不推荐作为第一步。 |

## 建议的讨论顺序

1. 先过一遍 [rebuild-on-editor.md](rebuild-on-editor.md) 的结论与 §8 问题（产品形态、Lakex 样式的具体清单、空间/目录交互、保留哪些功能、视觉原则），它把「用 Lakex 样式使用 Quiet 编辑器」作为核心目标定下来了。
2. 再按 [spaces-and-tabs.md](spaces-and-tabs.md) §7 的 14 个问题定布局/交互细节（重点：空间定义、点空间的行为、悬浮/固定目录栏、置顶范围、外观原则）。这一块离用户日常体验最近，也最容易先定稿。
3. 再过 [s3-sync.md](s3-sync.md) §9 的 15 个问题（重点：是否取代官方云、平台范围、同步语义/冲突、历史与回收站、轮询延迟、安全与加密、密钥、GC）。
4. 需求确认后：把结论写回对应文档（或新开 `docs/design/` 正式设计稿），再拆实现任务；先做 UI 原型与 P1 验证，不要把「每空间独立标签页」「云端版本历史」「网页端 S3 同步」「Lakex 功能模块」这些大项混进第一版。

## 本次调研中已确认的关键事实

- Quiet 云同步由「通用同步引擎 + QuietCloud(SyncRemote) + Cloudflare Worker/DO/D1/R2」组成；引擎和对象模型与服务商无关，可以复用。
- 七牛 Kodo 的 S3 兼容 API 可用；官方兼容清单没有条件写请求头，第三方实测 `If-None-Match` 被忽略；阿里云 OSS 也明确不支持 PutObject 条件写；AWS S3 支持。
- Lakex 已在真实七牛桶上验证「发布锁 + 写后静置读回 + 指针校验」的无 CAS 方案（108/108 场景、5,000 文档/10,000 附件规模测试）。
- Quiet 已经有标签页/分屏（约 1,900 行实现 + harness 测试）和「总是在新标签页打开文档」偏好；空间 = 顶层文件夹，每个自包含（`.quiet/`）。

## 外部参考

- LakexLocalNote 同步协议：LakexLocalNote 仓库的 `docs/SYNC-PROTOCOL.md`（协议 v3，§2 无 CAS、§12 发布锁）。
- 七牛 S3 兼容 API：<https://developer.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/compatible-s3-api.md>
- 七牛 S3 服务域名：<https://developer-doc.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/0-s3-access-domainname>
- AWS S3 条件写：<https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html>

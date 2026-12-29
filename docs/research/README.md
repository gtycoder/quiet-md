# 调研索引（2026-12-29）

分支：`research/s3-sync-and-spaces`。这里只放调研/需求讨论稿，**尚未改功能代码**；确认需求后再出正式设计稿并实现。

| 课题 | 文档 | 一句话结论 |
|---|---|---|
| 把云同步改成 S3 / 七牛云 Kodo 等对象存储 | [s3-sync.md](s3-sync.md) | 可行，推荐客户端直连 S3；复用现有同步引擎；七牛没有条件写，靠发布锁 + 写后读回；账号/云端历史/实时推送/网页端等功能会降级或缺失；粗估桌面可用版 8–12 个智能体日。 |
| 左侧空间栏 + 目录栏 + 多标签页 | [spaces-and-tabs.md](spaces-and-tabs.md) | 多标签页和顶层文件夹（空间）现有版本已有；已确认只做**交互形式**：最左固定空间栏 + 当前侧栏变成只显示当前空间的目录栏（固定、无边框、无阴影；首期不做悬浮）。P1 约 3–5 个智能体日；改动局限壳层、保持可合并上游。 |
| 用 Lakex 的交互形式使用 Quiet 编辑器（核心目标已确认） | [rebuild-on-editor.md](rebuild-on-editor.md) | **核心目的：只借 Lakex 的交互形式，用 Quiet 的编辑器；样式/设计系统全部保留 Quiet。** 不做独立应用/品牌，后续要合并上游主线，不改编辑器/核心/数据格式/现有功能。P1（空间栏+目录栏）约 3–5 个智能体日（0.5–1 周）；视觉/品牌/功能模块/编辑器抽离均不做。 |

## 建议的讨论顺序

1. **先确认 P1 的剩余细节并开工**：[rebuild-on-editor.md](rebuild-on-editor.md) §8（具体借用的 Lakex 元素、现有功能是否全保留、上游合并方式、平台、开工时机）+ [spaces-and-tabs.md](spaces-and-tabs.md) §7 的默认值（点空间行为、选中态跟随、置顶范围、空间标题行、空间栏显示范围等）。已确认：**只改交互形式、保留 Quiet 样式/设计系统、不做独立应用、后续合并上游、不改编辑器/核心/数据格式/现有功能**。
2. **S3 同步另行讨论**：[s3-sync.md](s3-sync.md) §9 的 15 个问题（是否取代官方云、平台范围、同步语义/冲突、历史与回收站、轮询延迟、安全与加密、密钥、GC），不阻塞空间栏 P1。
3. **实现原则**：先做小分支上的 P1 原型（空间栏 + 目录栏只显示当前空间 + 标签/页面联动），不改视觉、标签行为与现有功能；改动局限壳层、定期 rebase 上游，避免与主线冲突。
4. 后续可选：悬浮/自动隐藏目录栏、每空间标签记忆、更接近 Lakex 的视觉、独立品牌/编辑器抽离等，均不在本次范围，另行讨论。

## 本次调研中已确认的关键事实

- Quiet 云同步由「通用同步引擎 + QuietCloud(SyncRemote) + Cloudflare Worker/DO/D1/R2」组成；引擎和对象模型与服务商无关，可以复用。
- 七牛 Kodo 的 S3 兼容 API 可用；官方兼容清单没有条件写请求头，第三方实测 `If-None-Match` 被忽略；阿里云 OSS 也明确不支持 PutObject 条件写；AWS S3 支持。
- Lakex 已在真实七牛桶上验证「发布锁 + 写后静置读回 + 指针校验」的无 CAS 方案（108/108 场景、5,000 文档/10,000 附件规模测试）。
- Quiet 已经有标签页/分屏（约 1,900 行实现 + harness 测试）和「总是在新标签页打开文档」偏好；空间 = 顶层文件夹，每个自包含（`.quiet/`）。
- **已确认（2026-12-29）**：不把编辑器放进 Lakex，也不抽编辑器/做独立应用；在 Quiet 上做 P1 壳层小改造（固定空间栏 + 当前空间目录栏 + 标签联动），保留 Quiet 样式与现有功能，P1 约 3–5 个智能体日；后续要能合并上游主线。

## 外部参考

- LakexLocalNote 同步协议：LakexLocalNote 仓库的 `docs/SYNC-PROTOCOL.md`（协议 v3，§2 无 CAS、§12 发布锁）。
- 七牛 S3 兼容 API：<https://developer.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/compatible-s3-api.md>
- 七牛 S3 服务域名：<https://developer-doc.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/0-s3-access-domainname>
- AWS S3 条件写：<https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html>

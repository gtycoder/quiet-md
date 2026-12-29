# 调研与需求梳理：把同步后端换成 S3（七牛云 Kodo 等）

> 状态：讨论稿 · 2026-12-29 · 分支 `research/s3-sync-and-spaces`
> 本文只做事实梳理、方案对比和需求问题，没有改任何功能代码。等需求确认后再另开设计稿与实现。
> 相关文档：[cloud-sync.md](../design/cloud-sync.md)（官方云同步设计）、[cloud-self-host.md](../design/cloud-self-host.md)（自部署服务器）、[sync.md](../design/sync.md)（GitHub/通用同步）。

## 0. 结论摘要

- **能做。** 推荐新增一条「S3 对象存储同步」后端：Quiet 客户端直接读写用户自己的 S3 兼容桶（七牛云 Kodo、阿里云 OSS、腾讯云 COS、MinIO 等），不经过 Cloudflare。
- **可以大量复用现有代码。** Quiet 已有与服务商无关的同步引擎（三方合并、冲突、离线重试、增量、大文件分块、首传分批）和内容寻址对象模型；需要新写的是「S3 Remote」（读写对象 + 发布锁 + 头指针）和一套同步运行时/设置界面。
- **七牛 Kodo 的 S3 兼容 API 可用，但不能依赖条件写。** 官方兼容接口清单里没有 `If-Match` / `If-None-Match` 这类条件请求头，第三方实测也报告 `If-None-Match` 被忽略（静默覆盖）。因此 head 指针不能用 S3 原生 CAS 更新，需要像 Lakex 一样用「发布锁 + 写后静置读回 + `generation` 单调递增 + 重试」近似单写者。Lakex 已在真实七牛桶上跑过多设备与规模验证，这条路是通的。
- **功能范围会变。** 直连 S3 没有 Quiet 账号、Google/Apple/邮箱登录、服务端版本历史与恢复、云端回收站/撤销删除、配额与限流、导出打包、WebSocket 实时推送、网页端/手机端同步、端到端加密兼容层。本地版本历史、冲突记录、三方合并、本地回收站和离线编辑可以保留。
- **两条路线**：A 直连 S3（本文推荐，工作量小、国内直连快，功能有取舍）；B 保留现有 `/v1` 协议，在国内自建/改造兼容服务端并把存储换成 S3（客户端几乎不改，但现有服务端强依赖 Cloudflare Workers/DO/D1/R2，重写成本高且要长期运维）。
- **粗估**（仅桌面端）：内核与 CLI 先跑通 3–4 个智能体日；可日常使用的桌面 MVP 5–8 个智能体日；冲突/历史/界面打磨与真实七牛验证 8–12 个智能体日。估算前提与拆解见 §7。

## 1. 需求背景与要回答的问题

现状：Quiet 的云同步部署在 Cloudflare（Workers + Durable Objects + D1 + R2）。在国内访问慢、稳定性差。用户希望改成同步到 S3，例如七牛云 Kodo。

要回答的问题：

1. 换成 S3 以后，哪些现有同步能力非有不可，哪些可以接受降级或先不做？
2. 直连 S3（没有 Quiet 服务器）是否能满足多设备同步的正确性？并发写怎么处理？
3. 要做到什么程度：只同步笔记文件，还是也要云端版本历史、回收站、用量、网页端？
4. 七牛云之外要不要兼容通用 S3？换桶/换服务商成本如何？密钥怎么放、安全边界是什么？
5. 工作量、风险、分期，以及和现有官方云同步/自部署服务器怎么共存。

## 2. Quiet 现有同步的事实

### 2.1 一次同步由哪些部分组成

```text
桌面端/CLI（Rust）                                     Cloudflare（全部）
 src/cloud/runtime.rs（每文件夹一个同步线程、文件监听、轮询/推送）
   └─ crates/core/src/remote/cloud/local.rs（设备、会话、链接、一次同步）
        └─ QuietCloud（SyncRemote 实现）+ engine::sync（三方合并/提交）
                              │ HTTPS / WSS
                              ▼
        cloud/api（Worker「api」）：/v1 接口、鉴权、Library DO、Account DO、Cron
        D1：账号、会话、库、版本索引；R2：blob 对象；DO：每库 head 串行 CAS + WebSocket 推送
        cloud/web（Worker「web」）：app.quiet.md 网页客户端与登录页
```

- 服务端设计见 [cloud-sync.md](../design/cloud-sync.md) §1、§3、§5；客户端见 §6。
- **同步单位是顶层文件夹**，云端叫「库（library）」。一个账号可以有多个库。
- **对象模型是 git 风格的内容寻址**（[cloud-sync.md](../design/cloud-sync.md) §2，代码在 [object_model.rs](../../crates/core/src/object_model.rs)）：blob（文件字节，SHA-1 命名）、tree（目录，按名字排序的 JSON）、commit（`{tree, parent, device, device_name, time, message, enc, format, app}`）、大文件的 chunk 列表（超过 32 MiB 按 8 MiB 分块，常量 `CHUNK_THRESHOLD` / `CHUNK_SIZE`，[object_model.rs:50-52](../../crates/core/src/object_model.rs#L50-L52)）。对象一旦写入不可变。
- **服务端 API**：`/v1/libraries`、`/v1/libraries/:id/head`（比较后交换）、`/v1/libraries/:id/commit`（一次请求传对象并移动 head）、`/v1/libraries/:id/changes`（拉取变化与内联小文件）、`/v1/objects/*`（上传/下载/缺对象查询）、`/v1/libraries/:id/live`（WebSocket）、历史/恢复/导出/设备/账号等；见 [cloud-sync.md](../design/cloud-sync.md) §3。
- **服务端职责**（[cloud/api/src](../../cloud/api/src)）：`Library` Durable Object 负责 head 的串行比较交换、提交日志、WebSocket 广播；`Account` Durable Object 负责对象索引、用量、限流、配额、GC；D1 存账号/会话/库/`file_versions`；R2 存 blob。
- **客户端**：`QuietCloud` 实现了 `SyncRemote` trait（[client.rs:793](../../crates/core/src/remote/cloud/client.rs#L793)，trait 在 [remote/mod.rs:165](../../crates/core/src/remote/mod.rs#L165)），所以通用引擎 `engine::sync` 可以原样驱动它（[engine.rs:540](../../crates/core/src/remote/engine.rs#L540)）。
- **运行时**：`src/cloud/runtime.rs` 每个同步文件夹一个线程；文件监听（notify）在改动停顿 1.5 秒后同步、最长攒 30 秒；WebSocket 推 head 变化，断线时每 60 秒问一次 head；窗口回前台、启动、每小时全量扫描各同步一次；退出前最多等上传 5 秒（[runtime.rs:1-40](../../src/cloud/runtime.rs)）。
- **自部署**：`cloud-self-host.md` 是同一套服务端代码的单用户模式（`MODE=selfhost`），用于用户自己的 Cloudflare 账号；客户端可通过 `QUIET_CLOUD_API` 或连接链接改服务地址（[local.rs:56-61](../../crates/core/src/remote/cloud/local.rs)，[app_url.rs:179](../../crates/core/src/app_url.rs)）。它仍然运行在 Cloudflare 上。
- **网页端**：`crates/web-sync` + `src/cloud/web.rs` + `web/`，依赖同一套 `/v1` 和浏览器内存储；**手机端**共用 `src/cloud` 的运行时与状态模型；**CLI** 在 [crates/cli/src/sync.rs](../../crates/cli/src/sync.rs)。
- **GitHub 相关**：core 里有实现 `SyncRemote` 的 `GitHub`（[github.rs](../../crates/core/src/remote/github.rs)），但尚未作为第二个完整的双向同步入口接入桌面界面；桌面端的 Git 是单向镜像（[mirror_settings.rs](../../src/mirror_settings.rs)）。

### 2.2 通用引擎能提供什么

`engine::sync(folder, remote, dir, options)`（[engine.rs:540](../../crates/core/src/remote/engine.rs#L540)）已经处理：

- 拉取/推送、按块三方合并、改名检测、首同步选择（`First::Ask / Merge`）、分批首传与首下、大文件分块、断线续传、失败文件逐个跳过、重复/丢失回答的幂等恢复。
- `Options`（[engine.rs:426-468](../../crates/core/src/remote/engine.rs#L426-L468)）：`record_conflict`（冲突写成记录而不是副本）、`other`（在线冲突「后写者胜」与同机判定）、`own`（本设备元数据分片）、`both_kept`（首同步合并时两边同名不同内容并列保留）、`on_sent`（首传进度）、`stop`（暂停）。`local.rs` 里有一整套云同步的选项接法（[local.rs:1400-1528](../../crates/core/src/remote/cloud/local.rs#L1400-L1528)）。
- 设备侧 `State`（上次同步到的 commit、每个文件的 blob、失败重试、离线时间等）由 `engine::State` 管理，路径由调用方给（云端是 `<app data>/cloud/<api host>/folders/<key>/`，见 [local.rs:1-20](../../crates/core/src/remote/cloud/local.rs)）。
- 冲突记录、本地版本历史、侧栏提示、冲突提示条等都在独立模块里，和「云端地址」没有硬绑定（但部分入口仍包在 `src/cloud` 下，需要接）。

### 2.3 哪些能力依赖服务端（不是引擎自带）

| 能力 | 依赖谁 | 直连 S3 能否保留 |
|---|---|---|
| 文件内容、树、提交、合并 | `engine` + 对象存储 | 能 |
| head 的串行比较交换（CAS） | Library DO + `/commit` | 不能直接用；用发布锁 + 读回近似（§5.3） |
| 设备间实时推送 | Library DO WebSocket | 不能；改轮询 head（§5.5） |
| 账号/登录/会话 | D1 + auth Worker | 不需要；用 AK/SK 配置 |
| 云端库列表、发现新设备要下载的库 | `/v1/libraries` | 可列对象存储 prefix 下的库；MVP 可先手工选文件夹 |
| 服务端版本历史、恢复、删除保留 | `file_versions`、日志、GC | 对象里有历史 commit，但没有现成索引/界面；本地历史仍可用 |
| 云端回收站/撤销删除 | 软删除 + 30 天保留 | 只能靠历史 commit 找回；没有现成 UI |
| 配额、限流、购买计划 | Account DO | 无；依赖对象存储自身的配额与账单 |
| 导出打包 zip | 服务端分步导出 | 无；可客户端本地做 |
| 端到端加密兼容层 | 服务端封存/迁移流程 | 首期不做；见待讨论问题 |
| 网页端、iOS/Android 同步 | 浏览器/手机用同一 `/v1` 与 cookie/令牌 | 首期不做；以后可加 CORS + 预签名/受限凭证 |

## 3. S3 / 七牛云 Kodo 的事实与约束

> 以下外部事实查证于 2026-12-29，来源链接见 §10。服务商接口会变，正式实现前需要再次核对并以真实桶测试为准。

### 3.1 七牛 Kodo 的 S3 兼容面

- 七牛 Kodo 提供 **AWS S3 兼容 API**，官方有 [兼容 API 清单](https://developer.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/compatible-s3-api.md)：Service API、Bucket API（含 CORS、tagging、location 等）、Object API（PUT/GET/HEAD/DELETE、批量删除、Copy、Multipart 分片上传、分片复制、Restore、ACL 等）都有兼容实现，并标注了未兼容的请求/响应头。
- **访问域名与风格**：每个存储区域有独立的 S3 endpoint（例如华东-浙江 `cn-east-1` 是 `https://s3.cn-east-1.qiniucs.com`，见 [服务域名文档](https://developer-doc.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/0-s3-access-domainname)）。官方文档称 **path-style 与 bucket virtual hosting 两种风格都支持**；必须携带 AWS Signature（不能匿名访问）。实际地区/endpoint 以七牛控制台为准。
- **兼容清单里没有 `If-Match` / `If-None-Match` 条件写**（见 §3.2）。
- **CORS 的 Bucket 配置**在兼容清单内；以后做网页端时需要配置。
- **计费**：存储、外网流出流量、PUT/DELETE/List 请求次数、GET 请求次数等分开计（[计量项与计费项](https://developer.qiniu.com/products/kodo/1-metering-and-billing.md)）。每次同步会有固定的请求开销（§5.3、§5.5 会估算），要和 Cloudflare 方案比较真实成本。

### 3.2 条件写：七牛不行，别家也不一样

- **AWS S3** 官方支持 `If-None-Match` / `If-Match` 条件写（[Conditional writes](https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html)），能直接做原子 CAS。
- **七牛 Kodo**：官方兼容 API 清单没有列出条件请求头；2026-08 / 2026-09 的两个第三方接入记录都报告 `If-None-Match` 被忽略或静默覆盖（[golib PR #114](https://github.com/morehao/golib/pull/114)、[XE3-ESL PR #566](https://github.com/1024XEngineer/XE3-ESL/pull/566)）。**结论：不能把正确性建立在七牛的条件写上。**
- **阿里云 OSS**：官方帮助文档明确说 PutObject 不支持 `If-Match`、`If-None-Match` 等条件参数，会返回 400 / `NotImplemented`（[0017-00000245](https://help.aliyun.com/en/oss/user-guide/0017-00000245)）。
- **腾讯云 COS、Cloudflare R2、MinIO** 的条件写支持情况本次未完整查证，正式实现前按目标服务商逐个确认。

### 3.3 其他实测/使用注意点（来自 Lakex 的七牛经验）

- **HeadBucket**：Lakex 协议记录七牛对存在的桶也返回 404，因此它们的连通性检查改用 **ListObjectsV2**（`lakex-local-note:docs/SYNC-PROTOCOL.md` §16.1，第 642 行）。Quiet 的「测试连接」也应优先用 ListObjectsV2（或自写探测对象），不要只看 HeadBucket。
- **Path-style**：七牛官方说两种风格都支持，但 Lakex 的配置文档仍把 Path-style 作为按服务商可选项（`guide/11-cloud-sync.md`；`docs/ARCHITECTURE.md` 写「七牛需开启」）。建议做成可配置项，默认虚拟主机风格，由「测试连接」给出结论。
- **Region**：Lakex 记录七牛等兼容层对 region 不严格校验，它主要进入签名作用域（`SYNC-PROTOCOL.md` §21）；但换个服务商可能严格校验，所以仍作为必填字段、写入签名。
- **SDK 校验和**：Lakex 使用 `@aws-sdk/client-s3`，显式设置 `requestChecksumCalculation: "WHEN_REQUIRED"`、`responseChecksumValidation: "WHEN_REQUIRED"`（`electron/s3v3/s3Remote.ts` 第 38–52 行），避免新版 AWS SDK 默认附加的校验和头在兼容服务上出问题。Quiet 若用 Rust SDK 也要注意同一件事。
- **只按 key 判断是否压缩**：Lakex 只对 `meta/` 元数据 gzip，正文/附件永不按魔数判断（`SYNC-PROTOCOL.md` §1 I6、§3.1）。Quiet 的对象都是内容寻址后的二进制，MVP 可以不压缩；若以后压缩也必须按对象种类而非魔数判断。

### 3.4 Lakex 已经验证过的方案

你的 Lakex 已经有一套跑通的七牛 Kodo 多端同步，参考价值很大：

- 协议文档：`lakex-local-note:docs/SYNC-PROTOCOL.md`（协议 v3，777 行）。
- 核心约束：**单写者、无 CAS**（§2）；云端只有一个约 200B 的可变指针 `meta/pointer.json` + 不可变索引 + 内容寻址正文/附件（§3–§4）。
- 发布协议（§12.1–§12.2）：`meta/lock.json` 自建发布锁（TTL 120s、写入后静置 40ms、读回、写 pointer 前再确认、读回校验、`generation` 单调递增、最多重试 6 次）；冲突时远端先发布的版本胜出，被覆盖方留本地历史快照（§9.9、§2 第 3 条）。
- 生产验证：`docs/HANDOFF.md` 记录 2026-12-15 用隔离的三实例连接真实七牛桶跑完 108/108 场景；2026-12-17 记录 5,000 文档 / 10,000 附件真实 S3 规模测试通过（546 秒），清理后残留对象 0。
- 实现：桌面 `electron/s3v3/s3Remote.ts` 用 `@aws-sdk/client-s3`；并发上限 12；每个对象一次 PUT/GET，不依赖逐对象 HEAD 探活（`SYNC-PROTOCOL.md` §16.1、§8.5）。

### 3.5 这些事实对 Quiet 意味着什么

1. **直连七牛可行，但 head 更新必须自己实现互斥。** 好在我们只是个人多设备同步（不是协作），允许「近似单写者 + 重试 + 冲突后合并」；Lakex 已验证。
2. **Quiet 的通用引擎正好适配这个模型**：只要 S3 Remote 的 `head` / `commit` 返回正确的 `Rejected` / 新 head，引擎会自己拉取、合并、重试；丢失的 head 更新还可以由下一轮自愈（见 §5.3 末尾）。
3. **对象存储里只放不可变内容寻址对象 + 两个小可变键（head/lock）**，可以把并发面缩到最小；绝不依赖 List 做同步判断（List 只用于发现和清理）。
4. **七牛没有条件写不是阻塞项，但要写清残余风险**（极端并发下锁不是严格线性化的；见 §5.3）。如果以后要求严格原子性，可换支持条件写的服务商，或增加一个极小的协调服务。

## 4. 路线对比

| | A. 客户端直连 S3（推荐） | B. 国内自建 `/v1` 兼容服务端 + S3 | C. 继续用 Cloudflare（现状/自部署） |
|---|---|---|---|
| 数据路径 | 客户端 → S3（七牛等） | 客户端 → 国内服务器 → S3 | 客户端 → Cloudflare → R2 |
| 国内速度/稳定性 | 直连七牛，通常最好；取决于用户选的桶和网络 | 取决于自建服务器与带宽（需备案/运维） | 用户反馈差 |
| 客户端改动 | 新增 S3 Remote + 运行时 + 设置 UI + CLI | 几乎不改（现有 `/v1` 客户端可继续用） | 不改 |
| 服务端工作量 | 无 | 大：现有 `cloud/api` 约 4.4k 行 TS 强依赖 Workers/DO/D1/R2，需要重写或找替代 | 无 |
| 功能完整度 | 账号、配额、云端历史/回收站、实时推送、网页/手机端需降级/另做 | 全部保留（若完整移植） | 全部保留 |
| 运维 | 只需对象存储桶与子账号（可控） | 服务器、数据库、TLS、备份、升级、监控 | Cloudflare 维护 |
| 适合谁 | 个人/小团队、自己的设备之间同步；不依赖官方账号 | 想自建服务、需要完整账号/历史/网页端、有运维能力 | 能稳定访问 Cloudflare 的用户 |

**为什么不推荐 B 作为第一步**：

- 现有自部署（[cloud-self-host.md](../design/cloud-self-host.md)）虽然叫「自己的服务器」，仍是部署在用户的 **Cloudflare 账号**上（Worker + DO + D1 + R2），没有解决「Cloudflare 在国内慢/不稳」。
- 要把 `/v1` 搬到国内 VPS/Serverless，需要重写：DO 的每库串行 CAS 与 WebSocket、D1 的表结构与事务、R2 的对象存取、Cron/GC/导出、登录/会话（Google/Apple/邮箱/OAuth 回调），以及全部测试。不是光换一个存储后端。
- 客户端虽然可以不改，但服务端成本与长期运维很大；而且这与「只同步自己的设备、用七牛桶」的需求相比，性价比低。

如果以后确实需要完整服务端功能，可以在 A 的基础上再做 B 或保留官方云同步作为第二种选择。

## 5. 方案 A 设计草案（待讨论，不是最终设计）

### 5.1 拓扑与边界

```text
Quiet 桌面端/CLI                                用户自己的 S3 兼容桶（七牛 Kodo）
 ┌──────────────────────────────┐             ┌─────────────────────────────────┐
 │ 同步运行时（新，per-folder）  │  HTTPS      │ <prefix>/libraries/<id>/         │
 │  ├ 文件监听 + 定时轮询 head   │ ──────────▶ │   meta.json                      │
 │  ├ 冲突记录 / 本地历史        │             │   heads/main.json   ← 可变       │
 │  └ 状态 → 设置页/侧栏         │             │   lock.json         ← 短暂       │
 │ 通用引擎 engine::sync         │             │   objects/<sha>     ← 不可变     │
 │  └ S3Remote（新，SyncRemote） │             └─────────────────────────────────┘
 └──────────────────────────────┘
```

- **同步单位**：一个顶层文件夹 = 一个库，对应 `<prefix>/libraries/<library id>/`。library id 来自文件夹里的 `.quiet/format.json`（已有；没有就生成）。同一个桶/前缀下可以放多个空间。
- **不引入 Quiet 账号**；只有 S3 配置（endpoint、region、bucket、prefix、path-style、AK/SK）和这台设备的 id/name（沿用现有设备身份）。
- **不是官方云同步的替代协议升级**：它是同一套对象格式下的第二种 `SyncRemote`。不改 `/v1` 服务端，也不影响现有官方云、自部署用户。

### 5.2 对象布局（提案）

```text
<bucket>/
  <prefix>/                              # 建议默认非空（如 quiet/），避免和桶里其他程序混用；可配置
    libraries/
      <library id>/                      # 顶层文件夹的 id（.quiet/format.json）
        meta.json                        # 只写一次：{v, name, format, created, app}
        heads/main.json                  # 头指针：{v, commit, generation, time, device, device_name}
        lock.json                        # 发布锁：{device, time, ttl}，短暂存在
        objects/<sha>                    # blob / tree / commit / chunks，内容寻址，永不覆盖
```

- **所有对象 key 只用 ASCII**（SHA-1 十六进制等），中文文件名只存在 tree 的 JSON 里，避免 key 编码/兼容问题。
- **复用现有对象格式**：`fdl_core::remote::cloud::object` / `object_model`（`encode_tree`、`Commit`、`Chunks`、`object_sha`、`blob_sha`、`diff`、`introduced` 等，[object_model.rs](../../crates/core/src/object_model.rs)）。这样本地历史、冲突记录、未来工具和官方云端格式都能互通。
- **可变对象只有 head 与 lock**；其他对象只 PUT 不覆盖。删除/GC 另做（§5.11）。
- **分块**：复用现有 32 MiB 阈值 / 8 MiB 分块；大文件每个块一次 PUT，下载用 Range GET。`SyncRemote::blob_parts` 已有接口。
- **本地缓存**：trees / commits 可缓存到 `<app data>/s3/<目标 key>/objects/`，blob 不缓存（磁盘上已有），与 `QuietCloud::with_cache` 相同做法。
- **设备身份**：沿用 `crate::device::device()`（FORMAT 6 的设备 id/name）；commit 里写 device id、device_name、time，供「后写者胜」和冲突提示条显示设备名。

### 5.3 发布协议：没有 CAS 时怎么安全地移动 head

这是整个方案最关键、也最需要讨论的部分。建议照 Lakex 的成熟做法：

```text
acquire_lock(library):
  循环直到 15s 截止：
    读 lock.json；若是别的设备且未过期 → 等 60–300ms 抖动后重试
    写 lock.json = {device: 我, time: 现在, ttl: 120s}
    静置 40ms
    读回 lock.json；确实是我就算拿到；否则重试
  超时 → lock-busy（可重试错误）

publish(parent, new_commit, 新对象):
  1. 把新对象（blob/tree/commit）并行 PUT 上去（幂等；已有可跳过）
  2. acquire_lock()
  3. 读 heads/main.json；commit != parent → 返回 Rejected（引擎会拉取、合并、重试）
  4. 再确认 lock 仍属于我（assertLockOwned）
  5. PUT heads/main.json = {commit: new_commit, generation: old.generation + 1, ...}
  6. 立即读回 heads/main.json；与刚写的 commit/generation 不符 → 重试整轮发布
  7. finally：若锁仍属于我，DELETE lock.json（为省读回可在 TTL 安全余量内直接删）
```

- **为什么锁 + 读回够用**：个人多设备、同一时刻写入很少；写入后静置 + 写前/写后双重确认 + 指针读回校验，能把「两个人同时写」的概率压到很低。Lakex 在真实七牛桶的多实例测试里验证了该协议。
- **严格来说没有 CAS 就不是线性化锁**（S3 没有条件写，两个客户端理论上可能都以为拿到锁）。但在这个场景有兜底：
  - 若两边的指针写入交错了，读回校验会让至少一边发现不符并重试；
  - 万一某次提交的 head 更新真的丢失，它的对象仍然在 `objects/` 里；该设备下一次同步发现远端 head 不是自己以为的 commit，会按现有引擎逻辑重新比较、重新提交（引擎已有「回答丢失/head 移动」的处理，[cloud-sync.md](../design/cloud-sync.md) §6.2）。
  - 即最坏情况是短暂不一致/一次多余的合并重试，而不是静默丢文件。
- **可选增强**：对支持条件写的服务商（AWS S3/R2 等）可直接用 `If-Match` / `If-None-Match` 做严格 CAS；七牛走锁，其他走条件写。是否要做成自动探测由讨论决定（P2）。
- **失败重试**：读回不符、锁冲突、网络错误都按错误类型退避重试（引擎的 `retries` 与运行时自己的重试共同控制）；`lock-busy` 不立刻判同步失败，按退避稍后再来。
- **请求数粗算**（一次普通编辑发布）：GET head + lock 读/写/静置读回/写前确认/释放 + PUT 新对象（通常 blob+几级 tree+commit，例如 4–8 个）+ PUT head + GET head 读回 ≈ 10–14 次请求。七牛同区内 RTT 约几十毫秒，大致在 0.5–1 秒量级；比 Cloudflare `/commit` 单请求多，但比国内访问 Cloudflare 的延迟更可控。

### 5.4 如何接进 Quiet 的同步引擎

在 `crates/core/src/remote/` 下新增 S3 实现（文件名待定，例如 `s3/`），实现 [SyncRemote](../../crates/core/src/remote/mod.rs#L165)：

| SyncRemote 方法 | S3 实现 |
|---|---|
| `head(branch)` | GET `heads/<branch>.json`；不存在返回 `None`；解析并校验 commit |
| `tree(commit)` | 读 commit → tree → 递归展开（复用 `object_model::walk` 与本地缓存） |
| `changed(from, to)` | 读两个 commit 的 tree，用 `object_model::diff` 只下差异子树 |
| `blob(sha)` / `blobs(shas)` | GET `objects/<sha>`；并行 8 路；校验 SHA-1 |
| `blob_parts(sha, part)` | 大文件分块（`Chunks` 列表）按块 GET 后逐块回调；或 Range GET |
| `snapshot(commit)` | tree + 所有 blob（首同步/导出用） |
| `commit(branch, parent, changes, message)` | 组装新 tree/commit（复用对象模型），按 §5.3 上传并移动 head；head 已移动返回 `Rejected` |
| `commit_sent(...)` | 首传分批上传时报告进度（可先不做） |
| `messages` / `tried` / `descends` | 从 commit 链读取；`descends` 沿 parent 回溯（最多 50 个），用于「提交回答丢失」恢复 |

运行时还需要像 `local.rs` 那样提供：设备 id/name、`Options`（`record_conflict`、`other`、`own`、`both_kept`、`first`、`retries`、大文件阈值）、冲突记录保存、本机版本历史钩子（`objects::before_sync` / `lost_to_sync` 之类）、进度与状态。

**可复用**：`engine.rs` 全部；`object_model.rs` 全部；`cloud/conflict.rs` 的冲突记录格式与读写；`cloud/status.rs` 的状态思路；`src/cloud/runtime.rs` 的调度/监听/重试模式（需要解耦服务端细节）；侧栏冲突提示条与冲突页（如果状态能接上）。
**需要新写**：S3 HTTP 客户端（见 §5.7 的 SDK 选择）、锁、S3Remote、S3 运行时与状态、设置页与密钥存储、CLI 子命令、测试与 harness。

### 5.5 同步调度与设备间可见性

- **本机改动 → 推送**：沿用文件监听与防抖：改动停顿 1.5 秒后同步，最长攒 30 秒；编辑器自身 0.5 秒保存，所以一般保存后约 2 秒上传。
- **别的设备改动 → 拉取**：S3 没有推送。每 `T` 秒轮询一次 head（每个空间 1 次 GET）：建议窗口在前台时 30–60 秒，后台/电池时 300 秒；窗口回前台立即检查；启动与每小时全量扫描（与现有云同步一样的兜底）；本机刚推完也会立刻再读一次 head 看有没有并发。
- **延迟对比**：官方云有 WebSocket，另一台设备通常 1 秒左右看到；S3 方案另一台设备要等下一次轮询，最坏约 `T` 秒。可以通过「窗口活跃时 30 秒」把常见延迟控制在 30 秒内。**这是一个需要确认的体验取舍。**
- **请求量**：一个空间每 60 秒 1 次 GET head ≈ 1440 次/天；每台设备、每个空间各自计。若有 3 个空间、2 台设备常开，一天约 8,640 次小 GET；按七牛 GET 请求计费很低，但要知道这是持续开销。可做「仅前台/聚焦/活跃时轮询、后台拉长」来省。
- **失败与退避**：网络错误/5xx/限流指数退避；锁冲突稍后重试；401/403（密钥错误）直接提示用户；配额/桶不可用提示原因。
- **暂停与退出**：设置里可暂停某空间同步；退出前最多等 5 秒上传（现有 `QUIT_WAIT` 模式）。
- **文件监听**用的是现有 notify；可以考虑把 `src/cloud/runtime.rs` 的调度部分抽成公共层（需评估对现有云同步的回归风险）。

### 5.6 首次连接、多空间与新设备

1. **配置顺序**：设置 › 同步 › 对象存储（S3）：填 endpoint / region / bucket / prefix / path-style / AK / SK → 测试连接（读 + 写探测对象再删，确认权限）→ 保存。
2. **把一个本机空间接上 S3**：读取该顶层文件夹的 `.quiet/format.json` 的 id；若远端 `libraries/<id>/` 不存在或没有 head，则首次上传（可分批 + 进度）；若已有 head：
   - 本机也同步过这个库（有 `.quiet`/本机同步状态）→ 正常增量同步/三方合并；
   - 本机这个文件夹从未和它同步过、但远端有内容 → 使用引擎的首同步选择（`First::Ask` 或 `Merge`；可选像云同步一样按库 id / 内容自动识别并合并，见 [cloud-sync.md](../design/cloud-sync.md)「打开同步时认文件夹」）。
3. **新设备**：配置同一个桶/前缀后，列出 `libraries/*/meta.json`，向用户显示「云端有、本机没有的空间」，选一个本地目标文件夹下载；或用户先在本机打开同名文件夹（带 `.quiet/format.json` id）再接管同步。
4. **多个空间**共用一份 S3 配置；每个空间独立 head、独立同步线程与状态。
5. **和官方云/自部署云互斥**：一个文件夹同一时刻只允许一种双向同步（和现在「同一文件夹不允许同时开 GitHub 同步」一致）。从官方云切到 S3 时，先关闭该空间的云同步，再开 S3；首次同步按新远端处理（本机已有文件全部上传）。需要设计确认提示与回退办法。

### 5.7 认证、密钥与安全

- **AK/SK 存放**：Secret Key 只进系统钥匙串（已有 `keyring` 用法，参考 [local.rs](../../crates/core/src/remote/cloud/local.rs) 的 `md.quiet.cloud` 服务名）；非敏感配置（endpoint/region/bucket/prefix/path-style）存应用设置。界面里 Secret 只显示掩码；不写日志、不进崩溃报告、不放进文档/截图。
- **推荐用户创建的桶与权限**：私有桶（禁止公共读/匿名访问）；建议在七牛创建受限子账号 / Bucket Policy，只允许该桶（最好只限该前缀）的 GET/PUT/DELETE/List。不要在应用里默认使用主账号 AK/SK。
- **传输**：仅 HTTPS；连接测试强制 TLS（允许 localhost 例外以便 MinIO 测试）。
- **静态加密**：首期与 Lakex 一样，云端按原样存（私有桶是安全边界）。若需要「云端看不到内容」要做客户端端到端加密，那是单独一块工作（Quiet 现有云 E2EE 是兼容层、正在退出，不能直接假设可复用）。
- **日志/诊断**：错误信息里不打印签名串、SK；调试日志只打印 endpoint、bucket、key 前缀和请求结果码。
- **网页端/移动端**：首期不做。以后若做网页端，不能在浏览器里放 AK/SK（除非用户接受风险）；需要最小权限临时凭证/预签名或代理。手机端可以用系统安全存储 + CORS（若走浏览器 WebView 也面临跨域与凭证问题）。

### 5.8 功能保留 / 降级 / 缺失（直连 S3）

| 能力 | 直连 S3 后 |
|---|---|
| 文档、附件、画板、数据表等文件同步 | 保留（与现有 `engine::synced` 相同的同步范围） |
| 三方合并、改名检测、分块大小文件、断线续传、首传分批 | 保留（复用引擎） |
| 冲突记录与提示条（离线分叉、两边都改很多） | 保留（复用 `engine::Options` 与冲突记录；需要接 UI） |
| 在线/同机冲突「后写者胜」 | 保留（`Options::other`；device id/name 由本机配置提供） |
| 本地版本历史（每篇保留 N 份） | 保留（本机 `.quiet/history` 不受影响） |
| 云端版本历史、按版本恢复 | 缺失（对象里保留历史 commit，但没有服务端索引/UI；以后可做从 commit 链读取的版本页） |
| 云端回收站/撤销删除（30 天） | 缺失；删除通过新 commit 传播，旧对象仍在 `objects/`，以后可做恢复，但默认没有 UI |
| 本地回收站 | 保留（只是本机的 `.quiet/trash`，不会同步） |
| 账号、登录、设备管理、配对二维码 | 不需要/没有；改填 S3 配置 |
| 用量条、配额、限流、付费计划 | 没有；空间取决于桶与账号 |
| 导出打包 zip | 没有（可另做客户端导出） |
| 实时推送（WebSocket） | 降级为轮询（延迟最多一个轮询周期） |
| 侧栏同步图标、用量、冲突点 | 可保留但需要新的状态模型/UI 适配；也可以 MVP 只在设置页显示状态 |
| 网页客户端 / iOS / Android 同步 | 首期不做（桌面 + CLI 优先） |
| 端到端加密 | 首期不做（私有桶为边界）；未来另议 |

### 5.9 设置界面的初步样子（提案，待讨论）

- 位置：**设置 › 同步** 新增一节「对象存储（S3）」，并保留现有「Quiet 账号 / 自己的服务器」；用户也可以选择只显示 S3（偏好/构建选项待定）。
- 配置表单：Endpoint、Region、Bucket、对象前缀、Path-style（开/关）、Access Key ID、Secret Key（掩码）、「测试连接」「保存」。保存后显示当前配置摘要（endpoint · bucket · prefix）与密钥状态。
- 空间列表：在同步页里显示本机各顶层文件夹，每行可切换「同步到对象存储」开关、状态（已同步 / 正在同步 / 离线 / 需要处理）、错误原因、立即同步；新设备可在「云端有、本机没有的空间」下列出并下载。
- 冲突：沿用现有冲突提示条/待确认页（需要把入口从 `Cloud` 解耦到通用状态）；本地版本历史照旧。
- 安全提示：首次配置时提示「云端不加密，请使用私有桶；建议使用受限子账号密钥」；Secret 输入框默认隐藏。
- 侧栏：是否显示同步图标/同步状态点、是否与现有云状态共用一套图标；需要设计确认（见待讨论问题）。

### 5.10 与现有同步方式共存

- 官方云同步（账号）与 S3 同步是**互斥的两种「同步目标」**：一个文件夹不能同时用两种。设置页允许「官方云 + 自部署 + 对象存储」三个入口，但每个文件夹只能选一个。
- 最小改动路径：先做独立的 S3 同步运行时与设置页，不动现有 `src/cloud` 的 4.7k 行；等稳定后再考虑抽出「同步提供商」抽象，让侧栏/状态页统一。
- CLI：可以后补 `quiet sync s3 ...`（连接/状态/立即同步/冲突处理），初期可先通过桌面验证。

### 5.11 历史、删除与对象清理

- **提交历史**：每次同步生成一个新 commit（parent 指向旧 head），旧 commit/tree/blob 都留在 `objects/`。因此「历史」其实在桶里，但需要客户端遍历 commit 链才能查看/恢复；首期不做界面，可记为后续能力。
- **删除**：引擎提交新 tree（不含被删文件）→ 其他设备拉取后删除对应本地文件；旧对象不会立刻消失。本地本机会把删除放进自己的回收站（和现有机制一致）。
- **GC**：没有服务端自动 GC。可选方案：a) 先不清理（对象存储便宜，但长期会堆积）；b) 以后在客户端做「从当前 head + 保留版本可达性」的批量清理（ListObjectsV2 + DeleteObjects，注意并发安全与保留窗口）；c) 桶生命周期规则只删临时探测对象，不删 objects。首期明确「不清历史对象」，并在文档/界面说明。
- **锁对象**：TTL 过期可被覆盖；异常退出可能留下 `lock.json`，其他设备在 TTL 后接管；必要时提供「强制释放锁」（仅当确认无设备在同步，或按时间判断）。

## 6. 验证方案

- **单元测试（不依赖真实网络）**：实现一个内存版假 S3（类似 `FakeCloud`），测试：对象上传/下载/校验、tree/commit 构建与 diff、锁获取/过期/争用/读回失败/重试、head 并发更新、首同步选择、冲突记录、断点续传。
- **本地集成**：MinIO（或同类）在本机跑 S3 兼容服务，验证 path-style / 虚拟主机风格、分片、Range、中文文件名（在 tree JSON 里）、大文件、多客户端并发。
- **真实七牛**：用专用测试前缀（不要在用户真实笔记库/现有 Lakex 前缀上试）：连接测试、Windows/macOS/Linux 各自的 TLS/代理、上传/下载、两桌面对同一空间编辑、断网重连、锁争用、删除传播、大文件、错误密钥/只读权限。测试结束清理对象并核对残留。
- **故障注入**：写 head 前/后断网、读回失败、锁写一半、并发首次上传、重启后恢复；验证不丢数据、最终收敛。
- **回归**：确认官方云同步、自部署、CLI、网页端不受影响（新增路径独立，不改 `/v1`）。
- 现有可复用工具：`tools/harness/cloud_twins.py`、`tools/sync-chaos/slow_proxy.py` 的思路；harness 脚本可用 `FDL_BIN=target/quick/quiet_md` 驱动设置页与状态验证。

## 7. 工作量粗估（仅桌面端；待讨论后细化）

| 部分 | 内容 | 粗估代码量 | 粗估工期（智能体日） |
|---|---|---|---|
| S3 传输层 | SigV4 签名、HTTP 请求/重试/超时、ListObjectsV2 XML、对象 PUT/GET/DELETE、path-style/virtual-host | 400–700 行 + 测试 | 1–1.5 |
| S3Remote | 对象读写、head/lock 发布协议、tree/commit/diff、分块、缓存、`SyncRemote` 方法 | 900–1,400 行 + 测试 | 2–3 |
| 同步运行时 | 配置/钥匙串、每文件夹状态与线程、文件监听、轮询、退避、冲突记录/本地历史接线、暂停/退出 | 700–1,100 行 | 2–3 |
| 设置 UI | S3 配置表单、测试连接、空间列表/开关/状态/错误、提示与翻译 | 600–1,000 行 | 1.5–2 |
| CLI | `quiet sync s3` 连接/状态/同步/冲突 | 200–400 行 | 0.5–1 |
| 验证 | 内存假 S3、MinIO、真实七牛多设备、故障注入、harness | 400–700 行 | 1–2 |
| **合计** | 桌面可用版（不含网页/手机/端到端加密/云端历史 UI） | **约 3.2–5.3k 行** | **8–12 智能体日** |

- 如果先做**内核 + CLI（无 UI）**验证 S3Remote 和锁协议：约 3–4 个智能体日。
- 如果决定把「云端版本历史/回收站/用量/网页端」也做进去，工期和复杂度会大幅上升，建议作为第二阶段单独讨论。
- 以上是没有历史先例时的粗略估算；Lakex 同类能力经历过多轮迭代，Quiet 的引擎和对象模型更现成，能省不少。

## 8. 分阶段计划（提案）

- **P0 调研与需求确认**：本文 + 需求问题拍板；在真实七牛测试桶上做一个最小上传/下载/锁探测脚本（可选，先验证网络与账号权限）。
- **P1 内核打通**：S3 传输层 + `S3Remote` + 假 S3/MinIO 单测 + CLI 验证两个客户端经 MinIO/七牛同步同一空间；验证 locks/读回/冲突/断线。
- **P2 桌面 MVP**：设置 › 同步 › 对象存储（配置、测试、空间开关/状态）、每文件夹同步运行时、文件监听与轮询、冲突记录/本地历史接线、密钥入钥匙串；两桌面 + CLI 真实七牛验收。
- **P3 打磨**：侧栏状态/错误文案、首次连接发现云端空间与下载、冲突页完整接入、CLI 子命令、性能/请求优化、文档与隐私提示；决定是否做云端历史/GC。
- **P4 可选**：网页端（CORS/临时凭证）、手机端、端到端加密、严格 CAS（条件写服务商或协调服务）。

## 9. 待讨论的问题（重点）

下面每一项都请选一个方向或补充想法；括号里是我的初步倾向，不是已定方案。

1. **和现有同步的关系**：S3 是作为「第三种同步目标」与官方云/自部署并存，还是希望它取代官方云成为默认？（倾向：并存，每个空间互斥选一种；保留官方云不影响现有用户与网页端。）
2. **支持范围**：只支持七牛 Kodo，还是通用 S3 兼容（七牛/OSS/COS/MinIO/R2）？（倾向：通用 S3 兼容 + 七牛预设；用 MinIO 做本地测试。）
3. **平台优先级**：先 macOS 桌面 + CLI，还是 Windows/Linux 同时？iOS/Android/网页是否必须首批？（倾向：桌面 + CLI 先通，移动/网页后议。）
4. **空间与桶的关系**：一个桶 + 一个前缀放多个空间（每个空间一个 `libraries/<id>`），还是一个空间一个桶？（倾向：一个桶/前缀放多个空间，配置一次同步多个空间。）
5. **同步语义**：继续沿用现有引擎的三方合并 + 在线「后写者胜」+ 离线大改冲突记录？还是像 Lakex 那样「远端先发布者胜、被覆盖方留历史快照」？冲突提示条是否沿用？（倾向：沿用 Quiet 现有语义和冲突 UI，减少用户认知变化。）
6. **历史与恢复**：只保留本地版本历史，还是要做「云端 commit 历史」查看/恢复？云端回收站/撤销删除是否必须？（倾向：首期本地历史；云端历史作为后续可选项。）
7. **实时性**：另一台设备最多等一个轮询周期（如前台 30–60 秒）是否可接受？还是要做别的通知机制（例如可选的轻量 relay/WebSocket，不依赖 Cloudflare）？（倾向：先轮询；如不可接受再讨论通知服务。）
8. **安全与加密**：私有桶 + AK/SK（云端明文）是否可接受？是否要求客户端端到端加密（会显著增加复杂度和密钥管理）？（倾向：首期私有桶 + 受限子账号，界面明确提示；E2EE 另议。）
9. **密钥存放与配置方式**：AK/SK 只存系统钥匙串、每台设备各自填写？要不要提供配置文件导入/导出（含加密）以便多设备配置？（倾向：钥匙串存储；可选加密迁移码，像 Lakex 的配置迁移，方便但需注意不是安全边界。）
10. **空间切换的方式**：点击一个本机顶层文件夹开启同步时，若远端已有同名/同 id 库怎么处理？是否自动按 id/内容识别合并（像现有云同步），还是总是问用户？（倾向：沿用现有云同步的「认文件夹」逻辑，尽量少问。）
11. **请求开销与后台行为**：轮询频率、后台/电池策略、常驻连接、同步暂停开关如何设计？（需要一起定默认值。）
12. **侧栏/界面的范围**：S3 同步是否要出现在现有侧栏同步图标/冲突点/用量里？还是首期只在设置页显示？（倾向：MVP 设置页 + 简单状态；侧栏统一另做。）
13. **删除与 GC**：是否接受对象存储长期保留历史对象（不自动清理）？谁负责清理？是否需要「清理未使用对象」的入口？（倾向：首期不自动清理，提供说明与后续手动 GC。）
14. **和 Lakex 的关系**：是否需要让 Quiet 直接复用/兼容 Lakex 的 S3 前缀或协议（例如同一桶里共存）？还是 Quiet 用独立的 `quiet/` 前缀即可？（倾向：独立前缀；协议层参考 Lakex 的锁和发布做法，不追求数据互通。）
15. **验收标准**：两台电脑 + CLI、在真实七牛桶上完成哪些场景才算可上线？（可参考 Lakex 的场景清单：首次上传/下载、双向编辑、冲突、断网恢复、删除传播、重装/新设备、错误密钥、限流、大文件。）

## 10. 依据与参考

**Quiet 代码与文档**

- 云同步设计：[docs/design/cloud-sync.md](../design/cloud-sync.md)（架构 §1、对象格式 §2、API §3、服务端 §5、客户端 §6、界面 §7、网页 §12、代码位置 §13、扩展点 §17）
- 自部署：[docs/design/cloud-self-host.md](../design/cloud-self-host.md)
- GitHub/通用同步：[docs/design/sync.md](../design/sync.md)
- `SyncRemote`：[crates/core/src/remote/mod.rs](../../crates/core/src/remote/mod.rs) 第 165–202 行
- 引擎与选项：[crates/core/src/remote/engine.rs](../../crates/core/src/remote/engine.rs)（`Options` 第 426–468 行，`sync` 第 540 行）
- 对象模型：[crates/core/src/object_model.rs](../../crates/core/src/object_model.rs)
- 云端客户端：[crates/core/src/remote/cloud/client.rs](../../crates/core/src/remote/cloud/client.rs)、[local.rs](../../crates/core/src/remote/cloud/local.rs)
- 同步运行时：[src/cloud/runtime.rs](../../src/cloud/runtime.rs)
- 服务端：[cloud/api/src](../../cloud/api/src)（`index.ts`、`library.ts`、`account.ts`、`jobs.ts`、`blobs.ts` 等）
- 网页同步：[crates/web-sync](../../crates/web-sync)、[src/cloud/web.rs](../../src/cloud/web.rs)
- CLI：[crates/cli/src/sync.rs](../../crates/cli/src/sync.rs)

**LakexLocalNote（参考实现，独立仓库，不在本仓库内）**

- `docs/SYNC-PROTOCOL.md`：协议 v3；§2 无 CAS 的单写者模型；§3 对象布局；§4 pointer；§12.1 发布锁；§16.1 Remote 能力表。
- `src/core/s3v3/protocol/publishLock.ts`、`src/core/s3v3/commit/commitPlan.ts`：锁常量与发布流程。
- `electron/s3v3/s3Remote.ts`、`s3Sdk.ts`：AWS SDK v3 配置（endpoint、region、forcePathStyle、checksums）。
- `guide/11-cloud-sync.md`：用户视角的 S3 配置与同步行为。
- `docs/HANDOFF.md`：2026-12-15 真实七牛桶 108/108 多实例验证；2026-12-17 5,000 文档 / 10,000 附件规模测试。

**外部资料（2026-12-29 查证）**

- 七牛 Kodo S3 兼容 API 清单：<https://developer.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/compatible-s3-api.md>
- 七牛 Kodo S3 服务域名与两种访问风格：<https://developer-doc.qiniu.com/products/kodo/development-guidelines/aws-s3-compatible/0-s3-access-domainname>
- 七牛 Kodo 计量与计费：<https://developer.qiniu.com/products/kodo/1-metering-and-billing.md>
- 七牛 `If-None-Match` 被忽略的第三方记录：<https://github.com/morehao/golib/pull/114>、<https://github.com/1024XEngineer/XE3-ESL/pull/566>
- 阿里云 OSS PutObject 不支持条件参数：<https://help.aliyun.com/en/oss/user-guide/0017-00000245>
- AWS S3 条件写：<https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html>

---

*本文是讨论稿；确认 §9 的问题后再出正式设计稿（目标位置 `docs/design/`）并拆分实现任务。*

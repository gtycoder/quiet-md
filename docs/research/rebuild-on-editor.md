# 调研与需求梳理：用 Lakex 的交互形式使用 Quiet 的编辑器（在 Quiet 上改壳）

> 状态：讨论稿 · 2026-12-29 · 分支 `research/s3-sync-and-spaces`
> 需求确认（2026-12-29）：**核心目的是用 Lakex 的交互形式来使用 Quiet 的编辑器。** 视觉、样式、设计系统全部保留 Quiet 现有；不做独立应用/品牌，后续要合并上游主线；需要侧栏（无边框、无阴影）；**不大改**。不是把 Quiet 编辑器塞进 Lakex，也不是要 Lakex 的小记/AI/多维表等功能。
> 本文只做可行性与成本梳理，不改功能代码。相关：[spaces-and-tabs.md](spaces-and-tabs.md)（空间栏/目录栏/多标签页）、[s3-sync.md](s3-sync.md)（S3 同步）、[ARCHITECTURE.md](../ARCHITECTURE.md)。

## 0. 结论摘要

- **结论：直接在 Quiet 仓库上做一次小的壳层改造即可，成本最低，且不影响编辑器。** 保留 `fdl_core` 文档引擎和 `src/editor` 编辑器视图原样；只在壳层加最左固定空间栏、把当前侧栏改为只显示当前空间的目录栏，样式继续用 Quiet 现有设计系统；**不抽编辑器、不做独立应用、不移植 Lakex 功能、不改视觉主题/品牌/服务/数据格式**。
- 原因：Quiet 的编辑器不是一个能直接拿走的小组件，它由「GPUI 无关的文档引擎 + GPUI 编辑器视图 + 一整套设计系统/主题/输入/富文本排版/素材」构成。`src/editor` 约 3.8 万行（不含内联测试的近似；含子目录共约 4.4 万行），直接引用约 50 个应用层模块；`fdl_core` 里和编辑器/格式相关的最小闭包约 2.1 万行（非测试近似）。把它抽成一个干净的新应用壳，前期成本远高于直接在 Quiet 里改。
- **「Lakex-note 样式」按三层看，本次只做第一层（交互形式/信息架构）**：
  - **信息架构/布局（本次目标）**：最左固定空间栏 + 当前空间的目录栏（当前侧栏）+ 已有标签页联动；固定占位、无边框、无阴影；**约 3–5 个智能体日**（即 [spaces-and-tabs.md](spaces-and-tabs.md) 的 P1）。
  - **视觉主题（本次不改）**：完全沿用 Quiet 的 `design`/`theme`/现有主题和组件；悬浮/阴影/面板感不做。
  - **品牌/服务/打包/更新/数据格式（本次不改）**：保留 Quiet 名称、服务、数据格式与现有功能；后续要合并上游主线。
  - **Lakex 的功能形态（本次不做）**：小记/日记/标签/AI 写作/Univer 表格/多维表多视图/手写板等。
  - **合计：3–5 个智能体日（约 0.5–1 周）**；改动集中在壳层，编辑器与 `fdl_core` 零改动。
- **不建议**的路线：抽编辑器再写新壳（见 §3 B，额外 15–30 智能体日）、把编辑器搬进 Lakex/Electron（§3 C）、改品牌/视觉重做（本次已确认不做）。
- **推荐节奏**：在 `main` 上拉小分支，先做 P1 布局/交互原型；保留 `origin` 为你的 fork，定期 rebase 上游 `s1dashu/quiet-md` 的 main；不碰 `crates/core`、`src/editor`、`vendor`、品牌/服务/数据格式。

## 1. 「用 Lakex 的交互形式 + Quiet 的编辑器」保留什么、改什么

### 1.1 Quiet 的「编辑器」包含什么

| 层 | 内容 | 位置 | 体量（约） | 能否跨应用复用 |
|---|---|---|---|---|
| 文档引擎 | `Document`/`Block`/`RichText` 模型、DocxXML、Markdown 导入导出、编辑与撤销（`editor::Core`）、表格操作、Vim、查找、评论锚点、粘贴/剪贴板 HTML、fuzz/往返测试 | [crates/core](../../crates/core)（`fdl_core`，**不依赖 GPUI**） | 全 crate 约 13.9 万行；编辑器/格式非测试闭包约 2.1 万行（23 个模块） | 高：可被 Rust 引擎、CLI、其他 UI 直接复用 |
| 编辑器视图 | `Editor` 实体、键盘/鼠标/IME、渲染、斜杠菜单/`+` 菜单、块手柄、拖拽、表格 UI、图片/附件/封面、公式、查找、目录、评论、Vim、代码块、画板嵌入、数据表嵌入、PDF/代码文件页… | [src/editor](../../src/editor)（GPUI） | 约 4.4 万行（含 `code/`、`pdf/` 与测试）；非测试约 3.8 万行 | 中：设计为 `Editor` 实体 + 事件/hook，可换壳；但依赖大量应用层模块 |
| 编辑体验支撑 | 设计系统（`design`）、主题/`theme.rs`/`themes.rs`/`editor_theme.rs`、`rich_text` 排版与文本绘制、`input`（输入框/IME）、`l10n`、`shortcuts`、`prefs`、`platform`、`clipboard`、字体/图片/素材、画板 UI、数据表 UI | [src/design](../../src/design)、[src/rich_text](../../src/rich_text)、[src/board](../../src/board)、[src/table](../../src/table) 等 | design 约 0.7 万行；rich_text 约 0.37 万行；board 约 1.4 万行；table 约 0.6 万行；l10n 约 0.4 万行；其余若干 | 中：大部分是通用的，但和 Quiet 的偏好/主题/窗口假设相连 |
| 应用壳（可以重做的部分） | `Workspace`、窗口/分屏/标签、侧栏/空间、文件夹页、搜索、设置、回收站、云同步、CLI、更新、引导、菜单、多窗口… | [src/app.rs](../../src/app.rs)、[src/app/](../../src/app)、[src/cloud](../../src/cloud)、[src/sidebar_tree](../../src/sidebar_tree) 等 | 应用相关数万行 | 低：正是新应用要替换/重塑的部分 |

几个关键事实（都指向「可以换壳，但编辑器不是插件」）：

- `Editor` 已经是相对独立的 GPUI 实体：`Editor::new(doc, modified, page_width, window, cx)`（[view.rs:624](../../src/editor/view.rs#L624)），通过 `EditorEvent`（约 42 种）和 `editor::HOST`（[editor/mod.rs:66-71](../../src/editor/mod.rs#L66-L71)）向壳层要东西，**没有直接持有 `Workspace`**（直接引用 `crate::app` 只出现在一处测试里的 `bind_keys`）。
- 但 42 种事件覆盖了打开文档/链接、保存、评论、历史、搜索、目录、模式切换、附件、图片等；新壳需要逐一接住或安全忽略。
- `src/editor` 直接引用的应用层模块包括：`l10n`（459 处）、`design`（419）、`model`（93）、`prefs`（74）、`theme`（64）、`editor_ui`（48）、`ui`（45）、`editor_theme`（44）、`devtools`（39）、`shortcuts`（37）、`input`（31）、`shell`（29）、`rich_text`（29）、`store`（20）、`clipboard`（20）、`table`（19）、`platform`（19）、`themes`（16）、`mermaid`（14）、`board`（9）、`shared_store`（7）、`pictures`（5）、`highlight`（5）等约 50 个。
- 按依赖传递做的近似闭包（去掉内联测试）：从 `src/editor` 出发会触及约 71 个根模块、约 10.2 万行；这个数字偏高（包含通过 `table`/`board`/`prefs` 等链条间接带入的云同步、文件夹页、搜索、图库等），但说明**「抽一个干净编辑器」不是简单搬一个目录**。
- `fdl_core` 与 GPUI 无关、`cargo test -p fdl_core` 可独立跑；但 `fdl_core` 是一个整体 crate（约 13.9 万行），里面还有 `store`、`remote`（约 3 万行）、`board`（约 2.7 万行）、`table` 等；要抽「纯编辑器内核」也得裁剪模块与依赖（约 2–5 个智能体日，见 §5）。
- Quiet 已经支持多个目标：macOS / Windows / Linux 原生、wasm 网页（`web/build.sh`，压缩后约 7 MB Wasm + 2 MB 字体）和 iOS/Android；但网页端是整套 Quiet，不是一个小巧的可嵌入编辑器。

### 1.2 「Lakex-note 的样式」可能是三层意思

| 层 | 例子 | 在 Quiet 里的对应 | 成本 |
|---|---|---|---|
| 信息架构/布局 | 最左一列空间图标；旁边目录栏；顶部一排标签；面包屑/状态栏 | 空间=顶层文件夹、目录=侧栏、标签页已有 | **本次目标：3–5 个智能体日**（固定空间栏 + 目录栏只显示当前空间 + 标签联动；见 [spaces-and-tabs.md](spaces-and-tabs.md) P1） |
| 视觉主题 | 更圆/更紧凑；白色卡片、面板边框、阴影；图标风格；配色；状态栏 | Quiet 已有 `src/design`、`theme`/`themes`（内置 Craft/飞书/Notion/Obsidian 四套主题和 CSS 主题） | **本次不改**：保留 Quiet 的 shadcn/Nova 设计系统、现有主题与极简无面板侧栏；0 |
| 功能形态 | 小记时间线、日记、标签空间、AI 写作、Univer 表格、多维表的看板/画册/日历/表单视图、手写板、更新中心等 | Quiet 已有：富文本/Markdown、表格、分栏、公式、Mermaid、图片/附件/封面、画板（Excalidraw 移植，约 2.7 万行核心 + 1.4 万行视图）、数据表（SQLite）、评论、版本历史、回收站、模板、导入导出、CLI、同步等；**不重合的是 Lakex 的那几个一级功能空间与复杂表格/多维表/手写板** | **本次不做**（不是 UI 改版；需要时另立项目，以周/月计） |

**已确认（2026-12-29）**：本次只做第一层——**用 Lakex 的交互形式/信息架构**来使用 Quiet 的编辑器；视觉、样式完全保留 Quiet 现有；Lakex 的功能形态不做。

## 2. 为什么「以 Quiet 为基座」比「抽编辑器再重做」便宜

1. **编辑器与大量体验细节已经写好并互相咬合。** 不是「编辑器 + 空壳」两个层次：`src/editor` 直接依赖 `design`（组件/弹窗/菜单/焦点）、`rich_text`（排版/命中测试）、`l10n`（所有文案）、`prefs`/`theme`（偏好/主题）、`input`（IME/输入框）、`clipboard`、`assets`/`fonts`/`pictures` 等。把这些一件件搬到新壳里，工作量接近重做一篇。
2. **在 Quiet 里改壳，编辑器零风险复用。** 文档模型、DocxXML 往返、编辑核心的 fuzz 测试、表格/公式/图片/画板/数据表、评论、Vim、查找、无障碍焦点、印刷/导出等都保留原样；改动集中在壳层与视觉，回归面小得多，出了问题容易定位。
3. **Quiet 的壳本身就是功能完整的参考实现。** 标签/分屏/恢复、空间（顶层文件夹）、搜索、设置、版本历史、回收站、导入导出、CLI、自动保存、iCloud 占位文件、单实例等都已做好；新应用只需要「改外观、改交互、裁剪/增加功能」，而不是从零搭建。
4. **Quiet 现有架构本来就鼓励这样。** 文档引擎与 GPUI 无关；编辑器通过事件和 hook 与壳通信；设计系统独立；新功能按「模块 + Act/Ask」接入。继续沿用这套边界，后续真的需要抽离时也更容易。
5. **抽离的收益只有在「多个应用共享编辑器」或「对外发布 SDK」时才划算。** 如果只是这一个新应用，先把产品做出来再重构，滞后成本更低。

## 3. 路线对比

| 路线 | 做法 | 前期成本 | 长期收益 | 风险 | 适用场景 |
|---|---|---|---|---|---|
| **A. 在 Quiet 上改壳（本次采用）** | 在 `main` 上拉小分支：保留 `fdl_core` + `src/editor` + 全部现有功能与 Quiet 样式；只加固定空间栏、目录栏只显示当前空间；定期 rebase 上游 | **低**：P1 约 3–5 个智能体日 | 快；编辑器零改动；diff 小、易合并上游 | 低：改的是壳层布局，注意 `app.rs`/侧栏等文件的上游冲突 | 现在就想把 Quiet 壳改得更好用、不脱离主线 |
| **B. 新建独立 app crate，只共享一个抽好的编辑器 crate** | 先从 Quiet 抽出 `quiet_editor`（核心 + 视图 + 最小支撑），再写一个新壳 | **高**：抽离与解耦约 3–6 周（15–30 个智能体日），新壳另算 | 边界干净；多应用复用/发布 SDK 潜力 | 中–高：抽离期间要维持两套构建、GPUI 版本/平台、主题/字体/偏好依赖；容易「为了抽离而抽离」 | 确定要做多个共用 Quiet 编辑器的应用，或有长期平台化计划 |
| **C. 把 Quiet 编辑器搬进 Lakex/Electron** | 单独编译 wasm 版 Quiet 编辑器做 iframe/WebView + 桥接；或 native sidecar；或 FFI 引擎 + 重写 React UI | **高**：prototype 5–10 天，生产化不确定；重写 UI 不可行 | 保留 Lakex 现有壳/数据/功能 | 高：GPUI 画布、字体/IME/剪贴板/文件桥接、~7MB wasm 加载、两套技术栈 | 只有在「Lakex 现有功能/数据不可动、必须共存」时才考虑 |
| **D. 从零写编辑器或换别的编辑器** | 重写富文本/表格/画板/公式等 | 极高 | 无 | 高 | 不推荐 |
| **E. Quiet 仓库上先改壳，之后再抽编辑器（A→B）** | 用 A 快速做出产品；等界面/功能稳定后，再把编辑器抽成 crate、让应用反过来依赖 | 先 A，后续按需加 B 的重构 | 两者兼得，风险最低 | 低 | **推荐的实际路径** |

> 说明：A 中的「3–5 个智能体日」= [spaces-and-tabs.md](spaces-and-tabs.md) 的 P1（固定空间栏 + 当前空间目录栏 + 标签联动 + 测试）；不含视觉改造、品牌/服务清理、Lakex 功能模块或编辑器抽离（这些本次已确认不做，列在 B/C 只为对比成本）。

## 4. 推荐计划（已按 2026-12-29 确认项收敛）

### 阶段 0：确认剩余交互细节（讨论为主）

- 见 [spaces-and-tabs.md](spaces-and-tabs.md) §7 的默认值（点空间行为、选中态跟随、置顶范围、目录栏标题、设置/回收站/专注等显示规则、空间栏图标/菜单、上游合并方式）。
- 已确认不做：视觉主题改造、独立品牌/应用、Lakex 功能模块、编辑器抽离、标签模型与默认值变更、数据格式/服务/更新改动。

### 阶段 1：固定空间栏 + 当前空间目录栏（3–5 个智能体日，首期全部）

按 [spaces-and-tabs.md](spaces-and-tabs.md) P1：

- 最左固定空间栏（空间=顶层文件夹）；点击切换当前空间；目录栏只显示当前空间；
- 空间/目录/标签/页面联动；目录栏固定占位（无边框、无阴影），**不做悬浮/自动隐藏**；
- 顶栏/红绿灯/侧栏滑动/最小宽度/专注模式/设置与回收站/手机抽屉的边界；
- 保留 Quiet 现有全部功能、样式、快捷键与文案；只改壳层；
- 验证：harness 截图/交互、编辑器核心回归、`scripts/check.sh`、`tools/dsm/dsm.py --check`。

### 上游主线合并策略（贯穿始终，重要）

- 代码改动只放壳层与设置/文案：`src/app.rs`、`src/app/session/sidebar_*.rs`、`src/app/sidebar_slide.rs`、`src/shared_store.rs`、`src/prefs.rs`、`crates/core/src/app_settings.rs`（仅加字段，`#[serde(default)]`）、`src/l10n/strings/`、新的空间栏模块；**不碰** `crates/core` 的模型/引擎、`src/editor`、`src/design`、`vendor/`、Cargo 依赖、打包/更新/云服务、数据格式、品牌标识。
- 在 `main` 上拉小分支实现；保留 `origin` 为你的 fork，定期 `git fetch upstream && git rebase upstream/main`；commit 小、diff 小，别长期挂起大分支。
- 沿用现有行为/文案/快捷键/产品原则（侧栏无边框、无阴影）；不改 `new_tab` 等偏好默认值。
- 上游若改同一批壳层文件（尤其 `src/app.rs`、`src/app/session/sidebar_*.rs`、`src/app/tabs.rs`），冲突面会集中在空间栏挂接处；把新逻辑放进独立模块、复用现有函数与入口，减少对原函数的改写。
- 是否向上游提 PR，或只保留在自己的 fork，由你决定（见 §8）。

### 阶段 2（可选，以后）：更接近 Lakex 的视觉 / 悬浮 / 每空间标签

- 本次不做；如果以后仍需，再单独讨论（会触及设计系统/产品原则或标签模型，成本另算）。

### 阶段 3（不采用，仅作对比）：抽编辑器或做成独立新应用

- 如果未来要做第二个共用编辑器的应用，再启动 §5 的抽离；
- 本次不涉及品牌/打包/服务清理（见 §6，仅独立新应用时需要）。

## 5. 如果以后坚持「干净的独立新应用 / 可复用编辑器」

可行，但这是一次真正的重构，建议在产品稳定后做：

- **引擎侧**：从 `fdl_core` 裁出编辑器内核（约 2–5 个智能体日）：`model`、`docxml`、`editor`（Core/table_ops/vim/find/multi/calc/json）、`paste`、`clip_html`、`markdown`、`comments`、`table_model`、`board_model`、`palette`、`props`、`lang`、`time`、`spacing`、`picture`、`vfs` 等；去掉 `store`/`remote`/`board` 引擎/`table` SQLite/`git`/`keyring`/`ureq`/`tungstenite` 等与应用运行相关的依赖和功能（要重新评估数据表/画板的块类型是否保留）。
- **视图侧**：把 `src/editor` 与它依赖的 `design`/`theme`/`editor_theme`/`rich_text`/`input`/`l10n`/`shortcuts`/`prefs`/`fonts`/`assets`/`pictures`/`clipboard` 等做成一个编辑器 crate；定义最小宿主接口（文档读写/保存、图片/附件选择、打开链接、主题/字体、外部通知、平台能力），实现一个极简窗口壳；需要覆盖 42 类 `EditorEvent` 与 `HOST`。
- **范围选择**：只做富文本编辑器可以砍掉画板/数据表/PDF/代码页/评论/历史等大块；但 Quiet 的文档模型包含这些块类型，裁剪时要改模型或保留空实现。文本编辑器子集的抽离明显小于完整 Quiet 编辑器。
- **成本估计**：做一个「只含编辑器、能打开/编辑/保存文件」的独立 GPUI 编辑器应用，约 2–4 周（10–20 个智能体日）；要保留 Quiet 的完整编辑体验（画板/数据表/评论/图片/PDF/代码/多格式导入导出等）则接近把 Quiet 重新打包一遍（4–6 周+），而且还要维护两套应用壳。
- **风险**：GPUI 是 vendored/补丁版（[vendor/gpui](../../vendor/gpui)），跨平台构建（macOS 需要 Xcode/Metal、Windows、Linux）与字体/输入法/主题/无障碍细节多；`fdl_core` 的模型和格式演进需要两个应用同步；`l10n`/主题/偏好等共享模块的依赖要逐个理顺。

## 6. 只有以后做成独立新应用时才需要处理的「身份」与外部服务

**本次不做**：保留 Quiet 的名称、服务、更新与数据格式。以下内容仅在未来做独立应用时需要：

- **品牌与标识**（只改 Quiet 界面样式时可以后置；要做成独立新应用才需要）：应用名、`APP_ID` / bundle id（当前 `com.s1dashu.quietmd`，[main.rs:6](../../src/main.rs#L6)）、菜单/关于/隐藏/退出文案（[app.rs](../../src/app.rs)）、图标、安装包名称、URL scheme（`quietmd://`）、默认笔记库名（`Quiet Notes` / `Quiet.md`）与数据目录（`quiet-md/`）；这些散落在 src、crates、packaging、docs 中（仅 bundle id 相关就有约 35 处，`quiet.md` 域名相关约 43 个文件），需要一次系统改名。
- **云同步与服务端**：`api.quiet.md`、`app.quiet.md`、`download.quiet.md`、Google/Apple 登录配置、Cloudflare 部署与自部署模板、遥测/崩溃端点、更新公钥与更新清单都是 Quiet 的；新应用**不要复用** Quiet 的线上服务与签名密钥/OAuth 配置，要么有自己的服务，要么关闭云同步（或使用 S3 直连方案，见 [s3-sync.md](s3-sync.md)）。
- **更新与安装**：当前自动更新指向 `download.quiet.md` 并验证 minisign 公钥（[update.rs](../../src/update.rs)）；新应用需要自己的更新地址/密钥或关闭自动更新；macOS 签名/公证、Windows 安装包、Linux 包也要换成新身份。
- **隐私与开源合规**：匿名使用统计与崩溃报告（`usage`/`crash`）默认行为要按新应用的隐私政策决定；Quiet 是 MIT、GPUI 是 Apache-2.0，保留 LICENSE 与 [THIRD_PARTY.md](../../THIRD_PARTY.md) 的声明；字体/图标/语法/库的许可逐项保留（本段不是法律意见）。
- **旧数据兼容**：Quiet 的笔记格式（`.xml` DocxXML、`.md`、`.quiet/`、`.excalidraw`、`.sqlite` 等）建议原样保留，旧 Quiet 用户可以用新应用打开；是否改应用数据目录/设置迁移需明确。
- **CLI/网页/移动端**：`quiet` CLI、`app.quiet.md`、手机端与桌面共用很多代码；如果新应用首版只做桌面，可以先把这些入口隐藏/不打包，减少品牌和服务改动的范围。

## 7. 工作量粗估（已确认范围：只做 Lakex 交互形式，保留 Quiet 样式与现有功能）

| 部分 | 内容 | 粗估（智能体日） |
|---|---|---|
| 布局/交互（P1，本次全部） | 固定空间栏 + 当前空间目录栏 + 标签/页面联动 + 持久化 + 边界与测试 | 3–5 |
| 视觉主题 | 不改；沿用 Quiet 现有 `design`/`theme`/主题与组件 | 0 |
| 品牌/打包/服务清理/数据格式 | 不改；保留 Quiet 身份与现有功能，保持上游主线可合并 | 0 |
| **合计（本次）** | 在 Quiet 壳层做小改造，编辑器与 `fdl_core` 零改动 | **3–5 个智能体日（约 0.5–1 周）** |
| 可选后续（本次不做） | 悬浮/自动隐藏目录栏、每空间标签/页面记忆、空间图标/emoji、拖放排序、更接近 Lakex 的视觉 | 按需再议 |
| 仅作对比：独立新应用/抽编辑器 | 品牌+打包 2–4；抽离编辑器 +15–30；重做视觉 2–5 | 不在本次 |

说明：估算基于「只改 Quiet 壳层的空间栏/目录栏交互」；实际取决于剩余交互细节（[spaces-and-tabs.md](spaces-and-tabs.md) §7）与平台验证范围。原「视觉主题「2–5」、独立品牌「+2–4」、编辑器抽离「+15–30」均**不在本次范围**，仅作对比保留。

## 8. 仍需确认的问题（已确认项见顶部与 §4）

已确认（2026-12-29）：仅借用 Lakex 的交互形式；保留 Quiet 的视觉/样式/设计系统；不做独立应用/品牌；需要侧栏（固定、无边框、无阴影，首期不做悬浮）；不大改；后续要能合并上游主线；不做 Lakex 功能模块；不抽编辑器、不改核心/数据格式。

1. **具体借用的 Lakex 交互元素**：最左空间图标栏 + 当前空间目录栏 + 已有标签页联动，是否就这三件事？顶栏/面包屑/底部状态栏等是否保持不变（推荐不变，减少改动面与上游冲突）？
2. **空间/目录细节**：是否直接采用 [spaces-and-tabs.md](spaces-and-tabs.md) §7 的默认值（点空间进入该空间文件夹页、空间栏选中态跟随当前页面、置顶只显示当前空间、保留空间标题行、设置/回收站/专注/手机隐藏空间栏等）？有哪条要改？
3. **现有 Quiet 功能**：默认全部保留不动（云同步、CLI、画板、数据表、评论、版本历史、回收站、导入导出、自动更新等）。是否有哪一项要隐藏/删除？（倾向：都不动，只改壳。）
4. **上游合并**：保留 `origin` 为你的 fork、定期 rebase `s1dashu/quiet-md` 的 main；是否也想向上游提 PR？分支命名/提交粒度有无要求？
5. **平台**：macOS 先做并验证，还是 Windows/Linux 同步验证？（倾向：macOS 先，代码不写平台特有逻辑。）
6. **开工时机**：是否现在按 P1 做原型/实现？先只做「空间栏 + 目录栏只显示当前空间 + 标签/页面联动」，视觉、标签行为与现有功能都不动。

## 9. 度量附录（2026-12-29，本仓库）

- 总源码规模：`src/` 约 155,610 行；`crates/core/src` 约 138,805 行（`fdl_core` 全 crate，含 store/remote/board/table/测试）。
- `src/editor`：共约 43,937 行（含 `code/`、`pdf/`、测试）；去掉内联测试后的近似约 38,217 行。
- 根 crate 中从 `src/editor` 出发的非测试近似传递闭包：约 71 个模块、约 102,350 行（**偏高**：包含间接带入的云同步/文件夹页/搜索/图库等；真实抽离需按编译器逐步裁剪，不等同于所需行数）。
- `src/editor` 直接引用最多的应用层模块：`l10n`(459)、`design`(419)、`model`(93)、`prefs`(74)、`theme`(64)、`editor_ui`(48)、`ui`(45)、`editor_theme`(44)、`devtools`(39)、`shortcuts`(37)、`input`(31)、`shell`(29)、`rich_text`(29)、`store`(20)、`clipboard`(20)、`table`(19)、`platform`(19)、`themes`(16)、`mermaid`(14)、`board`(9)…
- `fdl_core` 中编辑器 + 格式相关（`editor`/`model`/`docxml`/`markdown`/`paste`/`clip_html`/`comments`）的非测试近似闭包：23 个模块、约 20,870 行；完整文档模型带 `board_model`/`table`/`table_model` 等，若只做文本编辑器可进一步裁剪，但需要改模型或保留这些块类型。
- `EditorEvent` 约 42 种；`editor::HOST` 提供打开链接与当前文档两个回调（[editor/mod.rs:66-71](../../src/editor/mod.rs#L66-L71)）；`Editor::new` 签名见 [view.rs:624](../../src/editor/view.rs#L624)。
- 品牌/服务：`com.s1dashu.quietmd` / `APP_ID` 相关约 35 处；`quiet.md` 域名相关分布在约 43 个文件；`QUIET_MD_*` 环境变量 20 多种（`QUIET_MD_HOME` 48 处等）；默认库名 `Quiet Notes` / `Quiet.md`、应用数据目录 `quiet-md/`。
- 网页端：`web/build.sh` 编译整套 Quiet 为 wasm；[web/README.md](../../web/README.md) 记录压缩后约 7 MB Wasm + 2 MB 字体、系统字体不可枚举、文件在内存文件系统中等差异。

## 10. 参考

- [ARCHITECTURE.md](../ARCHITECTURE.md)：文档引擎、编辑器视图、壳层与模块边界。
- [src/editor/mod.rs](../../src/editor/mod.rs)、[src/editor/view.rs](../../src/editor/view.rs)、[src/editor/render.rs](../../src/editor/render.rs)：编辑器视图入口、事件与渲染。
- [crates/core/src/editor/core.rs](../../crates/core/src/editor/core.rs)、[crates/core/src/model.rs](../../crates/core/src/model.rs)、[crates/core/src/docxml.rs](../../crates/core/src/docxml.rs)、[crates/core/src/markdown.rs](../../crates/core/src/markdown.rs)：GPUI 无关的编辑核心与格式。
- [src/design](../../src/design)、[src/rich_text](../../src/rich_text)、[src/theme.rs](../../src/theme.rs)、[src/themes.rs](../../src/themes.rs)：设计系统、排版、主题。
- [src/app.rs](../../src/app.rs)、[src/app/](../../src/app)、[src/cloud](../../src/cloud)、[src/update.rs](../../src/update.rs)、[src/usage.rs](../../src/usage.rs)、[crates/core/src/app_dirs.rs](../../crates/core/src/app_dirs.rs)、[crates/core/src/app_settings.rs](../../crates/core/src/app_settings.rs)：壳层、服务、更新、遥测、数据目录。
- [AGENTS.md](../../AGENTS.md)、[THIRD_PARTY.md](../../THIRD_PARTY.md)、[LICENSE](../../LICENSE)：产品原则、第三方与许可。
- 用户 2026-12-29 的 Lakex 截图与其 `README.md`（一级空间：知识库/小记/标签/AI 写作/日记，⌘1–⌘5）。

---

*本文结论已按 2026-12-29 确认项收敛：在 Quiet 上做 P1 小改造（保留 Quiet 样式、现有功能与上游可合并性）；开工前只需确认 §8 的几个细节。*

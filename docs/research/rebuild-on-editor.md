# 调研与需求梳理：基于 Quiet 编辑器重做应用（界面向 Lakex-note 靠拢）

> 状态：讨论稿 · 2026-12-29 · 分支 `research/s3-sync-and-spaces`
> 需求澄清（2026-12-29 定）：**核心目的是用 Lakex 的样式来使用 Quiet 的编辑器。** 不是把 Quiet 编辑器塞进 Lakex，也不是要 Lakex 的小记/AI/多维表等功能；而是把 Quiet 的外壳、界面与交互做成 Lakex-note 的风格，内核继续用 Quiet 的编辑器与文档引擎。
> 本文只做可行性与成本梳理，不改功能代码。相关：[spaces-and-tabs.md](spaces-and-tabs.md)（空间栏/目录栏/多标签页）、[s3-sync.md](s3-sync.md)（S3 同步）、[ARCHITECTURE.md](../ARCHITECTURE.md)。

## 0. 结论摘要

- **能做，而且是成本最低的路。** 按确认后的目标——**用 Lakex 的样式使用 Quiet 的编辑器**——推荐**直接在 Quiet 仓库上改外壳与界面**：保留 `fdl_core` 文档引擎和 `src/editor` 编辑器视图，把布局、交互、视觉做成 Lakex-note 的风格；**不要先抽编辑器、再写一个新壳**，也不需要移植 Lakex 的功能模块。
- 原因：Quiet 的编辑器不是一个能直接拿走的小组件，它由「GPUI 无关的文档引擎 + GPUI 编辑器视图 + 一整套设计系统/主题/输入/富文本排版/素材」构成。`src/editor` 约 3.8 万行（不含内联测试的近似；含子目录共约 4.4 万行），直接引用约 50 个应用层模块；`fdl_core` 里和编辑器/格式相关的最小闭包约 2.1 万行（非测试近似）。把它抽成一个干净的新应用壳，前期成本远高于直接在 Quiet 里改。
- **「Lakex-note 样式」按三层看，本次只做前两层**（第三层已明确不在目标内）：
  - 信息架构/布局（最左空间栏 + 当前空间的目录栏 + 顶部多标签 + 类似状态栏）：**5–8 个智能体日**（即 [spaces-and-tabs.md](spaces-and-tabs.md) 的 P1+P2）。
  - 视觉主题（配色、圆角、密度、面板感、图标）：**2–5 个智能体日**（借 Quiet 的 `design` token + 主题体系改；如果要像 Lakex 那样卡片/面板化，会与 Quiet 现有「侧栏直接坐在窗口背景上」原则冲突，需要拍板）。
  - 品牌、服务、打包与功能裁剪（应用名、bundle id、更新渠道、遥测/崩溃、云服务、CLI、URL scheme、旧数据）：**2–4 个智能体日**。
  - 以上布局 + 视觉 + 回归验证：**8–15 个智能体日（约 1.5–3 周）**；若同时做成全新品牌/独立应用（改名、打包、服务清理），再加 2–4 个智能体日，合计 **10–19**。
  - 第三层（Lakex 的功能形态：小记/日记/标签/AI 写作/Univer 表格/多维表多视图/手写板等）：**本次不做**；需要时另立项目。
- **不建议**的路线：把编辑器搬进 Lakex/Electron（[见 §3 C](#3-路线对比)）；或先做「干净独立的新应用代码库 + 可复用编辑器 crate」——那需要先把编辑器从应用壳中抽离，约 3–6 周，适合作为以后有多个应用共用编辑器时的重构，不是第一步。
- **推荐节奏**：先以 Quiet 仓库为基座做出「Lakex 式布局 + Quiet 编辑器 + 新应用身份」的可运行原型；产品形态稳定后再考虑把编辑器抽成独立 crate（如果需要）。

## 1. 「基于 Quiet 的编辑器重做应用」到底保留什么、改什么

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
| 信息架构/布局 | 最左一列空间图标；旁边「目录」面板；顶部一排标签；面包屑/状态栏 | 空间=顶层文件夹、目录=侧栏、标签页已有 | **低–中**：5–8 个智能体日（空间栏 + 目录栏固定/悬浮 + 联动） |
| 视觉主题 | 更圆/更紧凑；白色卡片、面板边框、阴影；图标风格；配色；状态栏 | Quiet 已有 `src/design`、`theme`/`themes`（内置 Craft/飞书/Notion/Obsidian 四套主题和 CSS 主题） | **低–中**：2–5 个智能体日；做像 Lakex 的「卡片/面板」会偏离 Quiet 现有产品原则（[AGENTS.md](../../AGENTS.md) Product principles），需确认 |
| 功能形态 | 小记时间线、日记、标签空间、AI 写作、Univer 表格、多维表的看板/画册/日历/表单视图、手写板、更新中心等 | Quiet 已有：富文本/Markdown、表格、分栏、公式、Mermaid、图片/附件/封面、画板（Excalidraw 移植，约 2.7 万行核心 + 1.4 万行视图）、数据表（SQLite）、评论、版本历史、回收站、模板、导入导出、CLI、同步等；**不重合的是 Lakex 的那几个一级功能空间与复杂表格/多维表/手写板** | **高**：单项新功能往往以周计；不是 UI 改版 |

**已确认（2026-12-29）**：本次目标就是前两层——**信息架构/布局 + 视觉主题**，用 Lakex 的样式来使用 Quiet 的编辑器；第三层 Lakex 的功能形态**不在本次范围**。

## 2. 为什么「以 Quiet 为基座」比「抽编辑器再重做」便宜

1. **编辑器与大量体验细节已经写好并互相咬合。** 不是「编辑器 + 空壳」两个层次：`src/editor` 直接依赖 `design`（组件/弹窗/菜单/焦点）、`rich_text`（排版/命中测试）、`l10n`（所有文案）、`prefs`/`theme`（偏好/主题）、`input`（IME/输入框）、`clipboard`、`assets`/`fonts`/`pictures` 等。把这些一件件搬到新壳里，工作量接近重做一篇。
2. **在 Quiet 里改壳，编辑器零风险复用。** 文档模型、DocxXML 往返、编辑核心的 fuzz 测试、表格/公式/图片/画板/数据表、评论、Vim、查找、无障碍焦点、印刷/导出等都保留原样；改动集中在壳层与视觉，回归面小得多，出了问题容易定位。
3. **Quiet 的壳本身就是功能完整的参考实现。** 标签/分屏/恢复、空间（顶层文件夹）、搜索、设置、版本历史、回收站、导入导出、CLI、自动保存、iCloud 占位文件、单实例等都已做好；新应用只需要「改外观、改交互、裁剪/增加功能」，而不是从零搭建。
4. **Quiet 现有架构本来就鼓励这样。** 文档引擎与 GPUI 无关；编辑器通过事件和 hook 与壳通信；设计系统独立；新功能按「模块 + Act/Ask」接入。继续沿用这套边界，后续真的需要抽离时也更容易。
5. **抽离的收益只有在「多个应用共享编辑器」或「对外发布 SDK」时才划算。** 如果只是这一个新应用，先把产品做出来再重构，滞后成本更低。

## 3. 路线对比

| 路线 | 做法 | 前期成本 | 长期收益 | 风险 | 适用场景 |
|---|---|---|---|---|---|
| **A. 以 Quiet 仓库为基座重做壳（推荐）** | Fork 或在新分支上：保留 `fdl_core` + `src/editor` + 支撑模块；重做布局/视觉/品牌/功能范围；以后按需拆模块 | **低–中**：UI 首版 6–12 个智能体日（不含新功能） | 快；维护一条代码线 | 低：可能留下一部分 Quiet 的旧假设/命名，需逐步清理 | 现在就想做出产品、验证界面和功能 |
| **B. 新建独立 app crate，只共享一个抽好的编辑器 crate** | 先从 Quiet 抽出 `quiet_editor`（核心 + 视图 + 最小支撑），再写一个新壳 | **高**：抽离与解耦约 3–6 周（15–30 个智能体日），新壳另算 | 边界干净；多应用复用/发布 SDK 潜力 | 中–高：抽离期间要维持两套构建、GPUI 版本/平台、主题/字体/偏好依赖；容易「为了抽离而抽离」 | 确定要做多个共用 Quiet 编辑器的应用，或有长期平台化计划 |
| **C. 把 Quiet 编辑器搬进 Lakex/Electron** | 单独编译 wasm 版 Quiet 编辑器做 iframe/WebView + 桥接；或 native sidecar；或 FFI 引擎 + 重写 React UI | **高**：prototype 5–10 天，生产化不确定；重写 UI 不可行 | 保留 Lakex 现有壳/数据/功能 | 高：GPUI 画布、字体/IME/剪贴板/文件桥接、~7MB wasm 加载、两套技术栈 | 只有在「Lakex 现有功能/数据不可动、必须共存」时才考虑 |
| **D. 从零写编辑器或换别的编辑器** | 重写富文本/表格/画板/公式等 | 极高 | 无 | 高 | 不推荐 |
| **E. Quiet 仓库上先改壳，之后再抽编辑器（A→B）** | 用 A 快速做出产品；等界面/功能稳定后，再把编辑器抽成 crate、让应用反过来依赖 | 先 A，后续按需加 B 的重构 | 两者兼得，风险最低 | 低 | **推荐的实际路径** |

> 说明：A 中的「6–12 个智能体日」= [spaces-and-tabs.md](spaces-and-tabs.md) 的 P1+P2（5–8）加上品牌/服务/打包清理（2–4），不含 Lakex 特有功能与像素级视觉复刻。

## 4. 基于 Quiet 重做应用的推荐计划

### 阶段 0：定产品边界（讨论为主）

- 新应用叫什么、是否公开发布/开源、目标平台（先 macOS？Windows/Linux/网页/移动？）。
- 「Lakex 样式」的细节：布局/交互（空间栏、目录栏、标签栏、顶栏/面包屑、底部状态栏等）与视觉（配色、圆角、密度、面板感、图标）分别要到什么程度；功能形态已确认不做。
- 哪些 Quiet 现有功能保留、隐藏或删除：云同步（Quiet 官方服务用不了，见 §6）、自部署、CLI、网页版、移动端、画板、数据表、评论、版本历史、回收站、模板、导入其他应用、自动更新、匿名统计/崩溃报告。
- 仓库策略：直接 Fork Quiet 后改造，还是在本仓库新分支；是否保留 `quiet-md`/`fdl_core` 命名与历史。

### 阶段 1：布局/交互 MVP（5–8 个智能体日）

按 [spaces-and-tabs.md](spaces-and-tabs.md)：

- 最左固定空间栏（空间=顶层文件夹）；点击切换空间；目录栏只显示当前空间；
- 空间/目录/标签联动；目录栏固定/悬浮（默认固定）；
- 顶栏/红绿灯/侧栏滑动/最小宽度/专注模式/设置与回收站/手机抽屉的边界；
- 先完成 P1（固定模式），再做 P2（悬浮、拖放、排序、打磨）。

### 阶段 2：视觉主题（2–5 个智能体日）

- 基于 `src/design`/`theme`/`themes` 调整配色、圆角、密度、控件尺寸、选中态；
- 若要接近 Lakex 的面板/卡片观感：评估是否新增一套主题/外观，而不是改掉 Quiet 现有设计系统；记录与 AGENTS 产品原则的冲突并让维护者拍板；
- 图标/字体/状态栏/空状态等细节；
- 建议先做一套可切换的外观原型，用真实笔记和截图对比，再定最终视觉。

### 阶段 3：新应用身份与打包（2–4 个智能体日）

见 §6：应用名/菜单/关于/默认库名/数据目录、bundle id、图标、签名/公证/安装包、更新渠道与公钥、遥测/崩溃端点、云端服务、URL scheme、CLI 名称、旧数据迁移策略。

### 阶段 4：功能取舍与新增（按清单另算）

- 现有功能保留（低改动）：编辑器、文件管理、空间、标签页、搜索、版本历史、回收站、画板、数据表、评论、模板、导入导出、CLI、S3 同步（若做）。
- 需要隐藏/禁用的服务：Quiet 官方云同步、Quiet 更新地址、Quiet 遥测/崩溃、Quiet 网站链接等。
- **不做的 Lakex 功能形态**（本次已确认不在范围）：小记时间线、日记、标签空间、AI 写作、Univer 表格、多维表多视图（看板/画册/日历/表单）、手写板、更新中心等。

### 阶段 5（可选，之后）：抽编辑器或平台化

- 如果未来要做第二个应用或对外提供编辑器 SDK，再启动 §5 的抽离；
- 抽离后应用反过来依赖编辑器 crate，保持一条编辑器代码线。

## 5. 如果以后坚持「干净的独立新应用 / 可复用编辑器」

可行，但这是一次真正的重构，建议在产品稳定后做：

- **引擎侧**：从 `fdl_core` 裁出编辑器内核（约 2–5 个智能体日）：`model`、`docxml`、`editor`（Core/table_ops/vim/find/multi/calc/json）、`paste`、`clip_html`、`markdown`、`comments`、`table_model`、`board_model`、`palette`、`props`、`lang`、`time`、`spacing`、`picture`、`vfs` 等；去掉 `store`/`remote`/`board` 引擎/`table` SQLite/`git`/`keyring`/`ureq`/`tungstenite` 等与应用运行相关的依赖和功能（要重新评估数据表/画板的块类型是否保留）。
- **视图侧**：把 `src/editor` 与它依赖的 `design`/`theme`/`editor_theme`/`rich_text`/`input`/`l10n`/`shortcuts`/`prefs`/`fonts`/`assets`/`pictures`/`clipboard` 等做成一个编辑器 crate；定义最小宿主接口（文档读写/保存、图片/附件选择、打开链接、主题/字体、外部通知、平台能力），实现一个极简窗口壳；需要覆盖 42 类 `EditorEvent` 与 `HOST`。
- **范围选择**：只做富文本编辑器可以砍掉画板/数据表/PDF/代码页/评论/历史等大块；但 Quiet 的文档模型包含这些块类型，裁剪时要改模型或保留空实现。文本编辑器子集的抽离明显小于完整 Quiet 编辑器。
- **成本估计**：做一个「只含编辑器、能打开/编辑/保存文件」的独立 GPUI 编辑器应用，约 2–4 周（10–20 个智能体日）；要保留 Quiet 的完整编辑体验（画板/数据表/评论/图片/PDF/代码/多格式导入导出等）则接近把 Quiet 重新打包一遍（4–6 周+），而且还要维护两套应用壳。
- **风险**：GPUI 是 vendored/补丁版（[vendor/gpui](../../vendor/gpui)），跨平台构建（macOS 需要 Xcode/Metal、Windows、Linux）与字体/输入法/主题/无障碍细节多；`fdl_core` 的模型和格式演进需要两个应用同步；`l10n`/主题/偏好等共享模块的依赖要逐个理顺。

## 6. 重做应用前必须处理的「身份」与外部服务

这些不是编辑器的问题，但决定新应用是不是「新应用」，以及是否能合法/安全地分发：

- **品牌与标识**（只改 Quiet 界面样式时可以后置；要做成独立新应用才需要）：应用名、`APP_ID` / bundle id（当前 `com.s1dashu.quietmd`，[main.rs:6](../../src/main.rs#L6)）、菜单/关于/隐藏/退出文案（[app.rs](../../src/app.rs)）、图标、安装包名称、URL scheme（`quietmd://`）、默认笔记库名（`Quiet Notes` / `Quiet.md`）与数据目录（`quiet-md/`）；这些散落在 src、crates、packaging、docs 中（仅 bundle id 相关就有约 35 处，`quiet.md` 域名相关约 43 个文件），需要一次系统改名。
- **云同步与服务端**：`api.quiet.md`、`app.quiet.md`、`download.quiet.md`、Google/Apple 登录配置、Cloudflare 部署与自部署模板、遥测/崩溃端点、更新公钥与更新清单都是 Quiet 的；新应用**不要复用** Quiet 的线上服务与签名密钥/OAuth 配置，要么有自己的服务，要么关闭云同步（或使用 S3 直连方案，见 [s3-sync.md](s3-sync.md)）。
- **更新与安装**：当前自动更新指向 `download.quiet.md` 并验证 minisign 公钥（[update.rs](../../src/update.rs)）；新应用需要自己的更新地址/密钥或关闭自动更新；macOS 签名/公证、Windows 安装包、Linux 包也要换成新身份。
- **隐私与开源合规**：匿名使用统计与崩溃报告（`usage`/`crash`）默认行为要按新应用的隐私政策决定；Quiet 是 MIT、GPUI 是 Apache-2.0，保留 LICENSE 与 [THIRD_PARTY.md](../../THIRD_PARTY.md) 的声明；字体/图标/语法/库的许可逐项保留（本段不是法律意见）。
- **旧数据兼容**：Quiet 的笔记格式（`.xml` DocxXML、`.md`、`.quiet/`、`.excalidraw`、`.sqlite` 等）建议原样保留，旧 Quiet 用户可以用新应用打开；是否改应用数据目录/设置迁移需明确。
- **CLI/网页/移动端**：`quiet` CLI、`app.quiet.md`、手机端与桌面共用很多代码；如果新应用首版只做桌面，可以先把这些入口隐藏/不打包，减少品牌和服务改动的范围。

## 7. 工作量粗估（仅桌面端，假设保留 Quiet 现有功能、无 Lakex 新功能）

| 部分 | 内容 | 粗估（智能体日） |
|---|---|---|
| 布局/交互（P1+P2） | 空间栏 + 当前空间目录栏 + 固定/悬浮 + 联动与打磨 | 5–8 |
| 视觉主题 | 按 Lakex 的信息架构与观感调 token/主题/密度/图标/状态栏；保留 Quiet 设计系统或新增主题 | 2–5 |
| 验证与回归 | 现有 harness 截图/交互、编辑器核心回归、平台冒烟 | 1–2 |
| **小计：用 Lakex 的样式使用 Quiet 的编辑器（保留 Quiet 名称/服务）** | 只改 Quiet 的界面、交互与视觉；不动编辑器内核 | **8–15 个智能体日（约 1.5–3 周）** |
| 若同时做成独立新应用 | 品牌/打包/服务清理：改名、bundle id、图标、菜单、默认库、更新/遥测/云服务开关、打包签名 | 额外 +2–4，合计 **10–19** |
| 若采用「干净独立新应用 crate + 抽离编辑器」 | 先抽离/解耦（3–6 周）再写新壳 | **额外 +15–30** |

说明：这些是近似估算，实际取决于视觉要求（是否像素级贴近 Lakex）、需要保留的功能、平台范围与发布方式；比 [s3-sync.md](s3-sync.md) 的估算更不确定，因为「样式」包含大量主观调整。**Lakex 的功能形态（小记/日记/标签/AI/Univer/多维表/手写板等）本次不做，不在上表内。**

## 8. 待讨论的问题

1. **产品形态**：是在 Quiet 本体上改造成 Lakex 样式（保留 Quiet 名字/服务，先在这条仓库/分支上做），还是做成独立新应用（新名字/品牌/打包，可能另开仓库）？
2. **「Lakex 样式」的具体清单**：哪些界面元素要像 Lakex——最左空间图标栏、带「目录」标题的目录栏、顶部标签栏的位置与外观、顶栏/面包屑、底部字数/同步状态栏、配色/圆角/密度/面板感/图标；哪些保持 Quiet 原生（现有设计系统、极简无面板侧栏）？
3. **空间与目录的交互**：沿用 [spaces-and-tabs.md](spaces-and-tabs.md) §7 的问题（点空间的行为、空间栏选中态是否跟随当前页面、固定/悬浮目录栏的含义、置顶范围等）；是否按那份文档的推荐默认值先做原型？
4. **保留哪些 Quiet 功能**：编辑器/文件库/画板/数据表/评论/版本历史/回收站/模板/导入导出/CLI/网页/移动端/云同步/S3/自动更新/统计崩溃报告——哪些首版必须有、哪些隐藏、哪些删除？
5. **外观原则**：是否允许偏离 Quiet 现有「侧栏无面板无边框无阴影」的设计原则？视觉是保留 Quiet 的 shadcn/Nova 体系再调整，还是真的做成 Lakex 的卡片/面板风格？
6. **身份（若做成独立新应用）**：名字、bundle id、图标、默认库名、URL scheme、CLI 名称；旧 Quiet 数据是否要能直接打开/迁移？
7. **服务端与账号**：新应用不使用 Quiet 官方云/更新/遥测的话，是关闭这些入口，还是自建/用 S3 直连（[s3-sync.md](s3-sync.md)）？
8. **代码库策略**：直接以 Quiet 仓库为基座改（推荐），还是必须新建干净仓库/独立编辑器 crate？如果未来会有第二个应用共用编辑器，是否现在就把边界设计好但暂不物理拆？
9. **平台与发布**：首版平台（macOS 优先？），签名/公证/安装包/自动更新是否首版就要？
10. **时间与优先级**：先做「可运行的空间栏/目录栏/视觉原型」确认体验（推荐，风险最低、反馈最快），还是先做品牌/服务清理？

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

*本文是讨论稿；建议先做 UI 原型确认「Lakex 样式 + Quiet 编辑器」的体验，再决定是否另立新应用/品牌，以及后续功能取舍。*

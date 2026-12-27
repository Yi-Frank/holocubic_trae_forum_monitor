# 项目记录

> 状态：已确认（持续更新）  
> 最近更新：2026-12-28

本文记录关键决策、工作日志和调研证据。缺陷记录见 [缺陷管理](06-defects.md)。

## 决策记录

| 编号 | 日期 | 决策 | 状态 | 理由与影响 |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-27 | 项目采用“本地采集器 + HoloCubic Lua 应用”两组件架构 | 已采用 | 符合原始思路；采集与登录留在本机，设备只拉取快照 |
| D-002 | 2026-12-27 | HoloCubic 应用使用 Lua + LVGL，部署到 `/sd/apps/trae_monitor/` | 已采用 | 官方应用模型支持 `http`、`sjson`、LVGL、按键与定时器；320×240 屏幕 |
| D-003 | 2026-12-27 | 采集器使用 Rust + Tauri 2；系统 WebView 负责登录，Rust HTTP 客户端负责采集 | 已采用 | 复用系统 WebView 会话；避免在页面中注入脚本抓取 DOM；平台差异由 `auth` 模块隔离 |
| D-004 | 2026-12-27 | 先交付匿名公开数据 MVP，再在 M0 验证通过后加入登录态个人数据 | 已废弃（由 D-011 替代） | 用户确认首版必须包含登录态个人数据与消息提醒 |
| D-005 | 2026-12-27 | 论坛 JSON API 为主数据源；活动看板静态快照为可选补充 | 已废弃（由 D-012 替代） | 用户确认不使用第三方活动看板数据 |
| D-006 | 2026-12-27 | 本地 API 只读；默认监听 `127.0.0.1`；局域网访问强制 Token | 已采用 | 降低局域网暴露面；设备端只保存设备 Token，不保存论坛登录态 |
| D-007 | 2026-12-27 | 初始仓库只提交文档与忽略规则，不提前写实现代码 | 已采用 | 先评审可行性与设计，再进入 M0 验证和脚手架 |
| D-008 | 2026-12-27 | “监控插件”按本地桌面采集器理解，不做浏览器扩展 | 待确认 | 若用户要求浏览器扩展形态，需要重新评估登录态路径和分发方式 |
| D-009 | 2026-12-27 | 首发平台只做 Windows；macOS/Linux 后续兼容，目前没有测试平台 | 已确认（用户） | v1 只验证和发布 Windows；未验证平台不宣称支持 |
| D-010 | 2026-12-27 | HoloCubic 首版设总览、活动、个人三页 | 已废弃（由 D-013 替代） | 用户要求页面可配置，首版单屏动态展示 |
| D-011 | 2026-12-27 | 首版（v1）必须包含登录态个人数据与消息提醒；匿名公开数据仅为技术中间态 | 已采用（用户确认） | 登录态链路成为 v1 硬门槛；M0 失败需调整登录方案或重新确认范围 |
| D-012 | 2026-12-27 | 不读取、不抓取、不依赖第三方活动看板数据；采集端参考其统计方法，基于论坛数据自行采集和统计 | 已采用（用户确认） | 活动候选来自论坛公开接口；规则透明、可配置、可测试；不复制第三方数据与代码 |
| D-013 | 2026-12-27 | HoloCubic 展示布局可配置；首版实现单屏动态展示总览/活动/个人提醒，具体布局后续讨论确认 | 已采用（布局细节由 D-025/D-027/D-028 修订） | 取消固定三页切换；首版固定单屏布局与细节按 D-025/D-027，展示配置与整页替换范围按 D-028 执行 |
| D-014 | 2026-12-27 | 文档编写与修正为强制规则，贯穿所有任务，纳入任务完成定义 | 已采用（用户确认） | 规则写入 [docs/README.md](README.md#文档执行规则强制)，任务收尾必须检查文档同步 |
| D-015 | 2026-12-27 | 活动统计口径与数据结构写入设计契约，个人数据仍只在内存保存 | 已采用 | 支撑设备端活动统计展示；会话失效时清空个人数据与提醒 |
| D-016 | 2026-12-27 | 任务执行中助手仅允许只读 Git 查询；所有提交、变更、合并等 Git 写操作均由用户执行 | 已采用（用户确认） | 助手不得执行 `add`/`commit`/`merge`/`rebase`/`push` 等；任务收尾只报告变更文件、验证结果和建议提交信息 |
| D-017 | 2026-12-27 | M0-A 登录窗口使用独立 WebView2 数据目录；窗口创建与 Cookie 读取均走异步路径 | 已采用 | 避免多个 WebView2 环境共用用户数据目录及同步命令阻塞主线程；登录窗口不授予 Tauri IPC 权限 |
| D-018 | 2026-12-27 | 将 Windows exe/安装包与托盘图标纳入 M3；v1 优先便携 exe + NSIS 安装包，托盘使用 Tauri `tray-icon` | 已采用 | 关闭主窗口默认隐藏到托盘；菜单提供显示主窗口、打开社区登录、退出；真正退出时释放调度器/HTTP 服务/WebView |
| D-019 | 2026-12-27 | 采集器运行数据不写 exe 同级目录；WebView2/登录态与后续配置、SQLite、日志统一放在 `%LOCALAPPDATA%` 下应用标识目录 | 已采用 | 登录窗口使用独立 `{identifier}-login` 目录；个人数据仍仅内存保存；移动 exe 不影响数据 |
| D-020 | 2026-12-27 | M0-B 使用 `holocubic-app/package/` 最小 Lua 应用与 `scripts/m0b-snapshot-server.mjs` 临时快照服务进行真机拉取验证 | 已采用 | 应用为单屏静态布局，内嵌 OFL 中文字体；临时服务只返回样例数据，不接真实论坛；验证通过后再进入 M1 正式实现 |
| D-021 | 2026-12-27 | M1 采集器按 `config`/`auth`/`sources`/`activities`/`normalize`/`store`/`scheduler`/`api`/`state` 模块落地；SQLite 仅存公开快照与来源状态，个人数据仅内存；启动先从 SQLite 恢复公开快照且个人状态为 `disabled`；本地 API 对 `/api/v1/health` 与 `/api/v1/snapshot` 统一执行 Token 常量时间校验与负载预算截断 | 已采用 | 满足 M1 完成标准；来源失败保留旧值并标记 `degraded/stale`；个人数据不落盘；本地接口在无 Token 时返回 401，无快照返回 503 |
| D-022 | 2026-12-27 | 基于论坛真实样本固化活动规则：扫描分类与强信号分类分离（扫描 `[29,44,4]`、强信号 `[29]`）、关键词搜索结果增加分类白名单 `[4,6,29,35,37,38,43,44,45]` 与更高互动阈值、增加元信息排除、45 天无日期窗口、扩展日期解析与 `[[activity_overrides]]` 覆盖清单 | 已采用 | 抽样发现分类 44/4 含大量训练营作业/公告，且搜索会命中非活动分类讨论帖；修订后候选由 79 降至 63，活动统计更贴近真实活动；规则详见 03-design |
| D-023 | 2026-12-27 | M1 联调时将设备 Token 轮换为 32 字节随机值的十六进制表示（64 字符），同步写入本机 `config.toml` 与设备 `config.json`；设备端继续使用 M0-B 静态单屏应用拉取真实快照 | 已采用 | 满足局域网模式 Token 强度要求；设备端无需改代码即可显示真实公开数据与个人状态；真实 Token 不写入仓库或文档 |
| D-024 | 2026-12-27 | 将托盘图标、关闭到托盘与单实例从 M3 提前到 M1 实现：启用 `tray-icon`，菜单含显示主窗口/打开社区登录/退出；接入 `tauri-plugin-single-instance = 2.4.5`；Tauri 相关 crate 锁定为 2.11.5 兼容版本；生产构建必须启用 `custom-protocol` | 已采用（用户要求） | 用户需要托盘确认后台任务并完全退出；同时修复直接 `cargo build --release` 未嵌入前端资源导致主窗口显示“无法访问此页面”的问题（DEF-20261227-01/02） |
| D-025 | 2026-12-27 | HoloCubic 首版单屏布局按用户建议调整：取消顶部“TRAE 社区监控”标题行，状态标签缩小悬浮（位置由 D-029 调整为右下角）；社区统计压缩为单行并合并为“主题/帖子 xxx/xxx”+日活；最新话题与活动改为左右并排、内容滚动；个人区域左右分栏为“个人点数/今日点数”与“未读/私信（非 0 红色）”，不再显示最新提醒/回复话题 | 已采用（用户确认；细节由 D-027/D-029 修订） | 原“区块轮播”方向调整为同屏固定区块 + 区块内滚动；`display` 配置字段、滚动参数、底部提示行与按键交互待 Q-008 确认 |
| D-026 | 2026-12-27 | 个人点数接入论坛排行榜：`GET /leaderboard/1.json`（个人点数）与 `GET /leaderboard/1.json?period=daily`（今日点数），取当前用户 `total_score`，快照新增可选字段 `personal.points`、`personal.today_points`；仅登录态获取、仅内存保存，未登录/失效时为 `null` | 已采用（用户确认口径） | 登录态响应字段 `personal.user.total_score`（E-019）；新增可选字段不提升 `schema_version`；匿名探测 `personal={}`、`users[]` 含 `total_score`/`position` |
| D-027 | 2026-12-27 | M2 单屏布局细节确认：最新话题/活动逐条定时上移、一次一条、3 秒/条，数据刷新不得重置索引；底部提示行保留并改为 tips 轮播（多条时 10 秒/条）；未登录/失效保留左右结构（左侧点数 `--`、右侧引导）；v1/M2 先固定布局，展示配置项留到 M3；按键 v1 仅 HOME 退出 | 已采用（用户确认） | 默认展示页需求固定下来，避免实现阶段再猜测滚动/占位/提示行为 |
| D-028 | 2026-12-27 | M3 范围调整：去掉整页替换/多布局切换；展示配置仅针对默认单屏布局；新增引导安装程序（Windows 安装采集器 → 引导连接 HoloCubic → 推送应用与设备配置 → 引导重启设备并启动应用 → 启动 Windows 端采集器） | 已采用（用户要求） | 减少需求、快速完成 v1；引导安装细节（设备连接方式、覆盖策略、重启方式、失败兜底）见 Q-011，M3 开工前确认 |
| D-029 | 2026-12-27 | HoloCubic 单屏布局真机反馈微调：状态标签从右上角移至右下角；最新话题/活动卡片标题最多两行（后由 D-030 调整为三行）、元信息单行截断避免溢出；活动仅展示进行中（`activities.live`）；统计区标题与数值区分字号/颜色；整体配色提亮 | 已采用（用户反馈；细节由 D-030/D-031 修订） | 释放顶部空间给内容区、修复内容超出卡片（DEF-20261227-03）、活动区聚焦进行中内容；已重新上传设备包待真机验证 |
| D-030 | 2026-12-27 | HoloCubic 布局细节修正：统计区标签与数值之间增加间距；标题内容区宽 132px、按显示宽度最多三行换行并尽量填满行宽、固定高度 60px，元信息下移 | 已采用（用户反馈；排版由 D-032 修正） | 修复标签贴连、折行过早与只显示两行导致内容区留白的问题（DEF-20261227-04）；待真机复验 |
| D-031 | 2026-12-27 | 设备端所有业务数字统一使用紧凑表示：`<1000` 原样、`1000–999999` 用 `k`（如 102023→102k、1505→1.5k、19155→19k）、`≥1000000` 用 `m`（如 1234567→1.2m），覆盖统计、点数、未读/私信、回复/浏览等 | 已采用（用户要求） | 保证 320×240 屏幕内数字完整显示；实现为 `fmt_compact`，替代千分位格式化 |
| D-032 | 2026-12-27 | HoloCubic 内容区按真实字体度量排版：解析 `font/zh_cn_12.bin` 得到 CJK 约 12px、ASCII 约 7px、空格 3px、行高 16px；标题内容区加宽至 138px，按像素宽度最多四行、ASCII 单词尽量不拆；元信息精简为“分类 · 浏览”/“浏览 · 至 MM-DD” | 已采用（用户反馈） | 修复按字符数估算导致提前折行/拆词与元信息“互动交…”截断（DEF-20261227-05）；标题四行固定高度 64px，不超出卡片 |
| D-033 | 2026-12-27 | 设备端 UTF-8 字符拆分改为按首字节手动解码，不依赖固件 Lua 的 `utf8` 库 | 已采用（缺陷修复） | 固件未提供 `utf8` 库时旧回退按字节拆分，单个中文字符被当作 3 个 12px 字符（36px），导致每行仅 3–4 字（DEF-20261227-06）；手动解码后按真实字符宽度排版 |
| D-034 | 2026-12-27 | HoloCubic 设备端应用名称去掉中间空格：“TRAE社区监控”（繁体“TRAE社群監控”），同步修改 `app.info`、`main.lua` 配置页标题与 `info.html`；Windows 端采集器名称保持不变 | 已采用（用户要求） | 设备 Launcher 名称长度受限，带空格显示不全 |
| D-035 | 2026-12-27 | M3 方案确认（Q-011 用户确认）：Windows 端对外名称“TRAE社区监控”，版本 `1.0.0`；引导安装采用手动输入设备地址 + 自动检测（无自动扫描）；设备已有 `config.json` 时询问用户覆盖或保留；设备无重启/读取接口（E-020），引导手动重启并检测设备拉取时间/次数；M3 展示配置为精简三项 `scroll_sec`/`tips_sec`/`max_items`（默认 3/10/0）；NSIS 安装包 `installMode=currentUser`、`SimpChinese`；CSP 加固；开机自启 HKCU Run；新增请求统计与私信刷新单飞 | 已采用（用户确认） | 减少需求、快速完成 v1；不做整页替换/多布局切换，不提供区块开关 |
| D-036 | 2026-12-27 | 设备应用包 8 个文件在编译期通过 `include_bytes!` 嵌入采集器 exe（约 850 KB），设备部署引导直接读取内嵌字节上传；设备地址与三项展示配置保存到 `guide.json`（不含 Token） | 已采用 | 安装后不依赖源码目录或外部资源路径；覆盖 `config.json` 必须用户确认；日志不记录 Token 明文 |
| D-037 | 2026-12-27 | 版本策略：Windows 采集器发布版本 `1.0.0`（`Cargo.toml`/`tauri.conf.json`/`package.json` 一致）；HoloCubic 设备应用包版本保持 `0.1.0`（`app.info`，采集器引导显示该版本） | 已采用 | 满足发布版本一致要求，同时避免与设备端独立迭代耦合 |
| D-038 | 2026-12-28 | M3 收尾整理：精简 `DeployStatus` 中界面未使用的字段（`version`、`bind`、`snapshot_ready`、`personal_status`、`username`），只返回设备部署引导实际使用的字段 | 已采用 | 减少接口与前端类型冗余；不影响任何功能与设备端契约 |

## 工作日志

### 2026-12-27（初始调研与仓库初始化）

- 确认工作区为空目录，未初始化 Git；本机工具链：Rust/Cargo 1.97.0、Node.js 24.18.0、pnpm 11.10.0、Git 2.54.0。
- 调研 HoloCubic 应用开发资料与官方示例，确认 Lua 应用模型、网络接口、LVGL 和 320×240 屏幕，以及 `holo_pc_monitor` 的局域网拉取先例。
- 实测 TRAE 社区公开接口与未登录私有接口行为，记录到下方证据表。
- 检查活动看板页面与 `assets/js/data.js`，确认其为静态快照。
- 核对 Tauri 2 文档中系统 WebView 与 `WebviewWindow::cookies()` 的能力及 Windows 死锁注意事项。
- 初始化 Git 仓库（`main` 分支），创建 `.gitignore`。
- 创建 README 与六份项目文档：可行性、计划、设计、开发、记录、缺陷。
- 未创建任何实现代码。

### 2026-12-27（用户确认与文档规则升级）

- 用户确认四项范围决策：v1 只做 Windows；v1 必须包含登录态个人数据与消息提醒；HoloCubic 布局可配置且首版单屏动态展示；不使用第三方活动看板数据，改为采集端自研统计。
- 用户要求文档编写与修正具有强制性和规则性，并贯穿所有后续任务；已在 [docs/README.md](README.md) 增加强制规则、任务收尾检查清单，并在计划、设计、开发指南中落为门禁。
- 复核第三方活动看板的统计脚本：状态推断关键词/日期规则、月份归属、总数/进行中/即将开始/往期/覆盖月份统计、最近 10 个月月度分布、置顶与热门排序。
- 实测论坛活动候选接口：`/c/29.json`、`/c/44.json`、`/c/4.json`、`/search.json` 可匿名访问；分类 29（福利活动）有 52 个主题，包含置顶帖与带“已结束/已开奖”等状态词的活动帖。
- 更新可行性、计划、设计、开发指南、记录和缺陷文档，明确 v1 范围、活动统计设计、个人提醒契约方向与待评审项。
- 未创建实现代码；下一步等待 HoloCubic 布局方案讨论，并启动 M0 登录态链路与设备拉取验证。

### 2026-12-27（Git 操作规则）

- 用户确认新增规则：任务执行中助手只允许查看 Git 状态与历史，不允许执行提交、变更、合并等任何 Git 写操作；所有 Git 写操作由用户执行。
- 已将规则写入 [docs/README.md](README.md)、[开发指南](04-development.md)、[README](../README.md) 与长期记忆，并新增决策 D-016。
- 本次文档变更未执行任何 Git 写操作，等待用户自行审阅并提交。

### 2026-12-27（M0-A 登录态验证原型）

- 在 `collector/` 创建 Tauri 2 + Rust + Vite/TypeScript 原型；`@tauri-apps/api`、`@tauri-apps/cli` 固定为 `~2.11.x`，与 Rust `tauri` 2.11.x 对齐。
- 实现独立登录窗口，加载 `https://forum.trae.cn/login`；登录窗口使用独立 WebView2 数据目录 `{identifier}-login`，不授予 Tauri IPC 权限。
- 实现“检查登录态”：在 `spawn_blocking` 中通过 `cookies_for_url` 读取论坛 Cookie，由 Rust `reqwest` 携带 Cookie 请求 `/session/current.json` 与 `/notifications.json`，输出脱敏结果与字段名。
- 修复原型问题：同步命令创建窗口导致打开挂起；登录窗口共用默认数据目录时页面空白。改为 `async` 窗口创建命令、独立登录数据目录后，登录页正常加载。
- 自动检查通过：`pnpm build`、`cargo check`、`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（当前无单元测试）。
- 本地观察：登录窗口正常显示豆包/飞书登录页；未登录时读取到 5 个匿名 Cookie，`/session/current.json` 返回 404、`/notifications.json` 未请求。
- 待用户人工验证：完成登录后两个接口返回 200、个人/提醒字段结构、重启后会话保持、会话失效检测。
- 当前所有变更均未执行 Git 写操作，等待用户审阅并提交。

### 2026-12-27（M0-A 用户测试与代码/文档自检）

- 用户人工测试 M0-A 登录态验证流程，反馈未发现问题。
- 代码自检：简化前端验证结果渲染的重复逻辑；复核登录窗口异步创建、独立数据目录、Cookie 读取与脱敏展示路径。
- 文档自检：修正开发指南中 Cargo 命令的工作目录问题（根目录无 `Cargo.toml`，改用 `--manifest-path`）；补充 Tauri 版本对齐、`.cargo/config.toml` 说明与当前阶段状态。
- 用户提出后续打包 exe 与托盘图标事项；已写入 [项目计划](02-plan.md) M3、[系统设计](03-design.md) 打包与托盘章节、[开发指南](04-development.md) 打包命令与验证要求，并记录 D-018。
- 当前所有变更均未执行 Git 写操作，等待用户提交。

### 2026-12-27（数据位置确认与 M0-B 启动）

- 用户确认进入下一阶段，并询问登录态/日志等数据保存位置。
- 明确数据位置：登录窗口 WebView2 数据在 `%LOCALAPPDATA%\com.holocubic.trae-monitor-login\EBWebView`；主窗口 WebView2 数据在 `%LOCALAPPDATA%\com.holocubic.trae-monitor\EBWebView`；后续配置、SQLite、日志计划放在 `%LOCALAPPDATA%\com.holocubic.trae-monitor\`；均不在 exe 同级目录。已更新设计、开发指南并记录 D-019。
- 启动 M0-B：HoloCubic 真机拉取验证。
- 创建 `holocubic-app/package/`：`app.info`、`main.lua`、`main.png`、`info.html`、`config.example.json`、`font/`（Noto Sans CJK 12/16 与 OFL 许可证）。
- `main.lua` 实现：读取 `config.json`、加载中文字体、单屏展示社区统计/最新话题/活动摘要/个人提醒、定时轮询、退避重试、过期/离线状态、HOME 退出清理；`luaparse` 语法检查通过。
- 创建 `scripts/m0b-snapshot-server.mjs`：默认监听 `0.0.0.0:17890`，Token 校验、样例快照、LAN 地址打印；本机实测无 Token 返回 401、带 Token 返回 200、`/api/v1/health` 返回 200。
- 更新 [开发指南](04-development.md) M0-B 部署与验证步骤。
- 通过设备固件文件 API 在真机 `/sd/apps/trae_monitor/` 创建应用目录并上传全部应用文件、字体与设备 `config.json`；设备端文件列表与大小核对一致。
- 启动临时快照服务，等待在 Launcher 中重扫并打开应用进行真机验证。
- 真机验证结果：设备成功打开应用并每 15 秒拉取 `/api/v1/snapshot`，临时服务日志持续返回 200；设备显示的是临时服务内置的样例数据，不是真实论坛数据。M0-B 的“设备拉取/渲染链路”验证通过，离线降级与 HOME 退出等细项待补充确认。

### 2026-12-27（M0-A 便携 release exe）

- 执行 `pnpm --dir collector tauri build --no-bundle` 构建成功，产物 `collector/src-tauri/target/release/collector.exe`（约 5.09 MB）。
- 复制到 `artifacts/TRAE-Community-Monitor-M0A.exe`（`/artifacts/` 已加入忽略规则）；该 exe 为便携版，不含安装包、托盘与代码签名。
- 实测 release exe 可正常启动主窗口并打开 TRAE 社区登录窗口；构建后再次确认未执行 Git 写操作。

### 2026-12-27（M1 采集器实现与联调）

- 实现 M1 采集器模块：`config.rs`（`config.toml` 读写/校验/覆盖清单）、`sources/forum_public.rs` 与 `sources/forum_private.rs`（公开接口、登录态接口解析与固定样本）、`activities.rs`（候选发现、去重、分类、日期解析、状态推断、月度统计、覆盖清单）、`normalize.rs`（快照结构、截断、负载预算）、`store.rs`（SQLite 公开快照/来源状态/保留策略）、`state.rs`（内存状态、健康汇总、快照组装）、`scheduler.rs`（来源周期、单飞、退避、Retry-After、活动扫描、登录态循环、清理）、`api.rs`（axum 只读接口与常量时间 Token 校验）、`auth.rs`（登录窗口异步创建、Cookie 读取、个人数据与提醒刷新）、`lib.rs`（Tauri 命令、日志、API 与后台任务启动）。
- 管理界面更新为 M1 控制台：展示监听地址、局域网模式、Token 是否配置、上次成功、公开/个人来源状态、社区/活动/个人摘要，支持打开登录窗口、检查登录态与刷新状态。
- 活动规则抽样与修订：初版规则从真实论坛数据得到 79 条候选，抽样发现“板块/类别介绍”“关于大赛初赛专区”“作品集”“结营通过公示”“投稿指南”“订阅模式公告”以及非活动分类的高互动讨论帖等误判；修订为扫描分类与强信号分类分离、搜索分类白名单、更高搜索互动阈值、元信息排除、45 天窗口与日期解析扩展。修订后候选 63 条：`total=63`、`live=6`、`upcoming=0`、`past=57`、`months=10`。边界样本（获奖公示/结果帖、45 天内无结束词的启动帖）保留，可通过 `[[activity_overrides]]` 纠偏。
- 修复通知归一化：实测 `current_user` 未返回 `unread_private_messages`，改用 `new_personal_messages_notifications_count` 回退；通知类型实测出现 5/19/20，补齐 Discourse 1–34 数字类型映射与通用中文标题，私信标题固定“收到新私信”且不返回链接，避免使用 `data.message`。
- 测试与静态检查：`cargo test` 45 项全部通过（解析器、活动规则、日期、覆盖、预算、Token、存储、恢复、个人数据清空、mock HTTP 429、API 401/404/405/503）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`pnpm --dir collector build` 通过。
- 构建便携 release exe：`collector/src-tauri/target/release/collector.exe`（约 10 MB），复制为 `artifacts/TRAE-Community-Monitor-M1.exe`（`artifacts/` 已忽略）。
- 本机配置与设备联调：在 `%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml` 写入 `lan_enabled=true`、监听 `0.0.0.0:17890` 与 64 字符随机 Token；同步更新设备 `/sd/apps/trae_monitor/config.json` 的 `base_url`、Token、15 秒刷新与 45 秒过期阈值（Token 不记录在文档）。
- 本机实测：`/api/v1/health` 返回 `status=ok`；无 Token 访问快照返回 401；带 Token 快照 9,566 字节（≤ 12 KB），`schema_version=1`，社区统计为真实数据（主题 101,995、帖子 839,095、用户 168,755、日活 1,410、昨日发帖 670），活动统计 63/6/0/57/10，最新/热门话题与分类正常；`personal.status=ok`，登录用户、信任等级、未读计数、摘要字段（获赞/发赞/发帖/主题/访问天数）与 5 条提醒正常返回，提醒类型包含 `liked_consolidated`、`liked`、`post_approved`。
- 重启恢复验证：停止并重启采集器后，公开快照立即从 SQLite 恢复，随后登录态验证成功并恢复个人字段；单元测试覆盖“恢复时个人状态为 `disabled`”与“来源失败保留旧数据并标记 stale”。
- 设备联调：监测 20 秒内设备与本机 17890 端口持续建立连接（20/20 次命中），说明设备已按新 Token 拉取真实快照；用户已确认设备端数据更新。
- 日志位于 `%LOCALAPPDATA%\com.holocubic.trae-monitor\logs\collector.log.YYYY-MM-DD`，检查确认不含 Token/Cookie/通知正文。
- 已知待人工验证项：设备屏幕显示真实数据、设备离线/恢复与 Token 错误提示、登录态失效后个人区域隐藏、HOME 退出重开、断网 5 分钟恢复。
- 未执行任何 Git 写操作，等待用户审阅并提交。

### 2026-12-27（M1 修复：前端资源嵌入、托盘与单实例）

- 用户反馈设备数据已更新，但打开采集器主窗口显示“无法访问此页面”，且缺少托盘图标、无法确认后台任务或完全退出。
- 定位页面问题：此前直接使用 `cargo build --release` 构建，未启用 `custom-protocol`，构建脚本输出含 `cargo:rustc-cfg=dev`，exe 仍加载 `http://localhost:1420`；同时用户重复启动 artifacts 副本导致 17890 端口被旧实例占用（DEF-20261227-01）。
- 修复构建：`Cargo.toml` 增加 `[features] custom-protocol = ["tauri/custom-protocol"]`，生产构建改用 `pnpm --dir collector tauri build --no-bundle`；Tauri 相关依赖锁定为 `tauri = 2.11.5`、`tauri-build = 2.6.3`、`tauri-plugin-single-instance = 2.4.5`，与 NPM `@tauri-apps/* ~2.11` 对齐。
- 实现托盘与单实例（D-024）：启用 `tray-icon`，创建托盘图标与菜单（显示主窗口 / 打开社区登录 / 退出）；主窗口关闭默认隐藏到托盘；托盘“退出”设置退出标志后 `app.exit(0)`；接入单实例插件，重复启动唤起已有主窗口。
- 重新构建 `artifacts/TRAE-Community-Monitor-M1.exe` 并验证：主窗口正常显示“采集器控制台”和“运行正常”；`/api/v1/health` 返回 `ok`，快照约 9.5 KB；任务栏托盘区域可见应用图标（蓝黄环形图标）；关闭主窗口后进程与 API 继续运行；再次启动 exe 时实例数保持 1 且主窗口重新显示。
- 已清理此前残留的 M0-A/M1 旧实例；用户反馈修复后正常。
- 未执行任何 Git 写操作，等待用户审阅并提交。

### 2026-12-27（M1 代码与文档整理）

- 精简 `auth.rs` 个人数据刷新逻辑：合并无效会话分支为 `invalid_session_outcome`，简化瞬时错误与摘要字段保留逻辑，移除占位函数。
- 测试代码整理：`state.rs` 与 `api.rs` 测试改用 `TempDir` 随测试自动清理，避免临时目录泄漏。
- 文档整理：统一“打包与托盘”章节标题（托盘 M1 已实现、安装包 M3 完善），补充 Cargo 依赖锁定说明，更新缺陷状态与验证项。
- 最终校验：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（45 项）、`pnpm --dir collector build` 全部通过；文档本地链接与 JSON 示例校验通过。
- 未执行任何 Git 写操作，等待用户提交。

### 2026-12-27（状态整理与 M2 布局建议合入计划）

- 核对 Git 状态与文档：M1 已提交并获用户确认；M2 中登录窗口、个人数据、提醒、管理界面与安全自查基础已在 M1 落地，剩余 HoloCubic 单屏展示与展示配置。
- 用户提出 4 条 HoloCubic 展示建议：取消顶部标题行、状态标签缩小悬浮右上角；统计区压缩高度并合并为 `主题/帖子 xxx/xxx` 单行；最新话题与活动改为左右布局并滚动展示；个人区域拆分为“个人点数/今日点数”与“未读/私信（非 0 红色）”，不再显示最新提醒/回复话题。
- 已将建议合入 [项目计划](02-plan.md)、[系统设计](03-design.md)、[开发指南](04-development.md)，并同步 README、collector/README 与可行性分析状态；新增 D-025、D-026。
- 匿名探测 `https://forum.trae.cn/leaderboard/1.json` 与 `?period=daily`：均返回 200，含 `leaderboard`、`users[]`（`username`/`total_score`/`position`）与 `personal`（匿名时为空对象）；`period=daily` 返回当日榜单。登录态 `personal` 字段结构与“今日点数”口径待 M2 实测/Q-010 确认。
- 未修改代码、未执行 Git 写操作。

### 2026-12-27（M2 真机确认与代码文档整理）

- 用户确认设备端显示正常（标题按真实字宽排版、元信息完整、统计间距/数字紧凑/配色/滚动/tips/点数/非 0 红色/失效占位均正常），M2 核心体验完成。
- 代码整理：`main.lua` 移除未使用的 `set_font` 动态字号切换、`num20` 字体加载与未使用的标签引用，保留手动 UTF-8 解码与按真实字宽换行；`luaparse` 语法检查通过；重新上传 `main.lua`（27,480 字节），设备 `config.json` 未覆盖。
- 文档整理：计划/设计/开发指南/可行性/README/collector README 标记 M2 已完成、M3 未开始；[缺陷管理](06-defects.md) 将 DEF-20261227-03/04/05/06 标记为已修复（用户真机确认正常）；更新 V-009、V-011 为已通过；保留 M3 引导安装 Q-011 与 M1 遗留人工回归项。
- 验证：文档链接 101 个、JSON 示例 4 处校验通过；采集器 Rust 代码本轮未改动，此前 47 项测试、clippy、fmt 与前端构建均通过；未执行任何 Git 写操作，等待用户审阅并提交。

### 2026-12-27（修复固件缺少 utf8 库导致按字节拆字）

- 用户真机复验反馈：仍出现“几个字就换行”，质疑内容区宽度是否生效。
- 根因：设备固件 Lua 环境未提供 `utf8` 库，`split_chars` 旧回退逻辑按字节遍历字符串；每个中文字符的 3 个字节被分别当作 1 个字符且按 12px 计算，单个中文被算成 36px，导致 136px 内容区每行仅约 3–4 个中文字；`fit_width` 元信息截断也受同样影响。
- 修复：`main.lua` 的 `split_chars` 改为按 UTF-8 首字节（2/3/4 字节）手动解码字符，不再依赖 `utf8` 库；`char_px` 对多字节字符统一按 12px 计算；`luaparse` 语法检查通过，已重新上传设备 `main.lua`（27,947 字节）。
- 新增 D-033 与 [DEF-20261227-06](06-defects.md#def-20261227-06-固件缺少-utf8-库导致中文按字节拆分每行仅几个字)，更新设计文档、缺陷状态与 V-009；未执行 Git 写操作，等待真机复验。

### 2026-12-27（HoloCubic 按真实字宽排版与元信息修正）

- 用户真机复验反馈：最新话题/活动内容仍提前折行、内容宽度偏小，底部元信息“互动交…”展示不全。
- 定位：解析 `font/zh_cn_12.bin`（LVGL 二进制字体）确认字号 12、行高 16px、CJK 字宽 12px、ASCII 字母/数字约 7–8px（`m/w` 约 11px）、空格 3px；此前按 1 unit=6px/2 units=12px 估算，纯 ASCII 行可算出 22 units≈154px 超过 132px 标签宽度，触发 LVGL 自动换行形成“提前/半中间折行”；元信息同时塞入分类+回复+浏览超出宽度导致截断。
- 修改 `main.lua`：新增 `char_px`/`text_px`/`fit_width`/`tokenize`/`wrap_lines_px`，按真实像素宽度换行（标题内容区 138px、最多四行、固定高度 64px，ASCII 单词尽量不拆）；元信息精简为“分类 · 浏览 N”与“浏览 N · 至 MM-DD”；卡片标题/元信息位置调整为 y=22/92；`luaparse` 语法检查通过。
- 新增 D-032 与 [DEF-20261227-05](06-defects.md#def-20261227-05-最新话题活动仍提前折行且元信息截断)，更新计划、设计、开发指南、`info.html` 与 V-009。
- 重新上传 `main.lua` 与 `info.html` 到设备，未覆盖设备 `config.json`；未执行 Git 写操作，等待真机复验。

### 2026-12-27（HoloCubic 布局二次修正与数字紧凑表示）

- 用户真机复验反馈：统计区“主题/帖子”与数值无间隔；最新话题/活动标题未占满宽度就折行且仅显示两行、未充分利用卡片；追加要求所有数字采用紧凑表示（如 102023→102k）。
- `main.lua` 调整：统计标签宽 56px、数值起点右移至 x=68 留出间距；新增 `wrap_lines` 支持最多 3 行、每行 22 units，标题内容区宽 132px、高 60px，元信息下移至 y=90；新增 `fmt_compact` 替换 `fmt_int`，统一用于主题/帖子、日活、个人点数、今日点数、未读/私信、回复/浏览等全部数字展示；`luaparse` 语法检查通过。
- 新增 D-030、D-031 与 [DEF-20261227-04](06-defects.md#def-20261227-04-统计标签与数值贴连最新话题活动折行过早且内容区未填满)，同步更新计划、设计、开发指南、`info.html` 与 V-009。
- 重新上传 `main.lua` 与 `info.html` 到设备，未覆盖设备 `config.json`；未执行 Git 写操作，等待真机复验。

### 2026-12-27（HoloCubic 布局微调与溢出修复）

- 用户真机反馈 4 项调整：状态标签移至右下角；最新话题/活动内容超出卡片需检查；活动仅展示进行中；整体色彩提亮；追加要求统计区“主题/帖子/日活”标题与数值需有视觉区分。
- `main.lua` 调整：状态标签移至底部右侧（与 tips 同行），统计行上移至 y=8，中排双栏高度由 104 增至 118；活动列表仅取 `activities.live`，栏头改为 `活动 进行中 N`，无进行中显示“暂无进行中活动”；标题改为按显示宽度手动两行换行截断（`wrap_two_lines`）并固定高度 38px，元信息单行按宽度截断（`fit_units`）；统计区拆分为标签（次文字色 12 号）+ 数值（青/绿强调色 16 号）；配色调整为深蓝底 `#080D1A`、卡片 `#101B2E`、更鲜明的青/绿/橙/红强调色。
- 溢出根因与修复见 [DEF-20261227-03](06-defects.md#def-20261227-03-holocubic-单屏布局最新话题活动内容超出卡片)；`luaparse` 语法检查通过，重新上传 `main.lua` 与 `info.html` 到设备，未覆盖设备 `config.json`。
- 更新 [项目计划](02-plan.md)、[系统设计](03-design.md)、[开发指南](04-development.md)、[缺陷管理](06-defects.md) 与 `info.html`；新增 D-029，更新 V-009 说明。
- 未执行 Git 写操作，等待用户真机复验后提交。

### 2026-12-27（M2 实现：点数采集与固定单屏布局）

- 采集器点数实现：`normalize::Personal` 新增可选字段 `points`、`today_points`（`#[serde(default)]` 兼容旧快照）；`sources::forum_private` 新增 `fetch_leaderboard_score` 与 `parse_leaderboard_score`（优先 `personal.user.total_score`，回退按用户名匹配 `users[].total_score`）；`auth` 通过 `tokio::join!` 请求总榜与日榜，失败保留上次值且不判定会话失效；管理界面新增“个人点数 / 今日”展示。
- 固定样本与测试：新增 `tests/fixtures/leaderboard_all.json`、`leaderboard_daily.json`；新增点数解析与回退、mock 排行榜接口测试；`cargo test` 47 项通过，`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`pnpm --dir collector build` 通过。
- 设备端重构：`holocubic-app/package/main.lua` 改为固定单屏布局（无顶部标题行、右上角状态标签、单行 `主题/帖子 xxx/xxx · 日活 xxx`、最新话题/活动左右分栏 3 秒逐条滚动且刷新不重置索引、个人点数/未读私信左右分栏且非 0 红色、未登录/失效保留左右结构占位、底部 tips 10 秒轮播）；`info.html` 与 `config.example.json` 同步更新；`luaparse` 语法检查通过。
- 构建与真机准备：构建 `artifacts/TRAE-Community-Monitor-M2.exe`（10,294,272 字节）；通过设备固件文件接口上传 `main.lua`（22,383 字节）、`info.html`（28,806 字节）、`config.example.json`（143 字节）到 `/sd/apps/trae_monitor/`，未覆盖设备 `config.json`。
- 本机登录态实测：启动 M2 exe 后 `/api/v1/health` 为 `ok`；快照 9,508 字节，`personal.status=ok`、用户名 `YiFrank`、未读 0/0、提醒 5 条、`points` 5826→5831、`today_points` 45→50（连续两次刷新均变化，数据来自真实排行榜接口）。
- 待用户真机验证：退出并重新打开设备应用后确认新布局、3 秒滚动与刷新不重置索引、10 秒 tips、点数、非 0 红色与失效引导；M1 遗留人工回归项继续保留。
- 未执行任何 Git 写操作，等待用户审阅并提交。

### 2026-12-27（M2 细节确认与 M3 范围调整）

- 用户确认 M2 细节：个人点数取 `/leaderboard/1.json` 当前用户 `total_score`、今日点数取 `?period=daily` 当前用户 `total_score`；最新话题/活动逐条定时上移、一次一条、3 秒/条，数据刷新不重置索引；底部提示行保留为 tips 轮播（多条时 10 秒/条）；未登录/失效保留左右结构；v1/M2 先固定布局，展示配置项留到 M3；按键 v1 仅 HOME 退出。
- 用户调整 M3 范围：去掉整页替换/多布局切换，减少需求快速完成；新增引导安装程序流程（Windows 安装 → 引导连接设备 → 推送应用到设备 → 引导重启设备并启动应用 → 启动 Windows 端采集器）。
- 通过 discourse-gamification 插件前端脚本确认登录态排行榜响应字段：`personal.user.total_score`、`personal.position`、`personal.user.id`（E-019），与匿名探测 E-018 互补。
- 已更新 [项目计划](02-plan.md)、[系统设计](03-design.md)、[开发指南](04-development.md)、[可行性分析](01-feasibility.md)、[缺陷管理](06-defects.md) 与 README；新增 D-027、D-028、E-019、V-012、Q-011，更新 Q-008/Q-010/V-009/V-011。
- 未执行 Git 写操作。

### 2026-12-27（设备端应用名去空格）

- 按用户要求将 HoloCubic 设备端应用名从“TRAE 社区监控”改为“TRAE社区监控”（繁体同步为“TRAE社群監控”），修改 `holocubic-app/package/app.info`、`main.lua` 配置页标题与 `info.html`；Windows 端采集器名称不变（D-034）。
- 更新文档中设备应用名引用（[开发指南](04-development.md)、[系统设计](03-design.md)、[缺陷管理](06-defects.md)）。
- 重新上传设备 `app.info`、`main.lua`、`info.html` 并确认设备目录与拉取正常。
- 未执行 Git 写操作。

### 2026-12-27（M3 实现：展示配置、引导安装与首版打包配置）

- 用户确认 M3 关键口径（Q-011）：手动输入设备地址 + 自动检测；设备已有 `config.json` 时询问是否覆盖；展示配置精简三项；Windows 对外名称“TRAE社区监控”（D-035）。
- 设备端：`main.lua` 读取 `scroll_sec`（默认 3，1–60）、`tips_sec`（默认 10，1–120）、`max_items`（默认 0 不限，0–50）并越界夹取；`max_items > 0` 时截取列表前 N 条；`config.example.json`、`info.html` 同步更新；`luaparse`（Lua 5.3）语法检查通过（28,040 字符）；已上传设备 `main.lua`（28,793 字节）、`config.example.json`（198 字节）、`info.html`（29,592 字节），未覆盖设备 `config.json`。
- 采集器后端：新增 `deploy.rs`（`include_bytes!` 嵌入 8 个应用文件、设备检测 `stat`、目录创建与上传、`config.json` 生成与覆盖判断、`guide.json` 偏好、启用局域网并生成 64 位十六进制 Token、延迟重启、HKCU Run 开机自启）；`Collector` 新增 `RequestMetrics`（论坛请求总数/失败数/最近失败时间）与 `private_refreshing` 单飞保护；`/api/v1/snapshot` 记录设备最近拉取时间与次数；`DashboardStatus`/`DeployStatus` 扩展；新增 7 个 Tauri 命令（`get_deploy_status`、`detect_device`、`prepare_push`、`push_device_app`、`enable_lan_mode`、`restart_collector`、`set_autostart`）。
- 采集器前端：管理界面新增“设备部署引导”卡片（步骤 01–05、三项展示配置输入、`config.json` 冲突确认、拉取状态、开机自启开关）；新增请求统计与设备拉取指标；标题与文案统一为“TRAE社区监控”。
- 打包配置：`tauri.conf.json` 的 `productName`/`mainBinaryName` 改为 `TRAE社区监控`、版本 `1.0.0`、`targets = ["nsis"]`、`installMode = "currentUser"`、`SimpChinese`、CSP 加固；`Cargo.toml`/`package.json` 版本同步 `1.0.0`；`Cargo.toml` 新增 `getrandom = "0.2"` 与 Windows 专属 `winreg = "0.56"`。
- 验证：`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（55 项通过）、`pnpm --dir collector build` 通过；构建过程遇到 Tauri CLI 卡索引与离线失败（DEF-20261227-07），用临时 `~/.cargo/config.toml` 镜像完成构建（详见后续验证记录）。
- 设备接口实测（E-020）：固件提供 `fs/upload`、`fs/mkdir`（幂等）、`fs/list`、`fs/stat`；无 `fs/read`、`reboot`、`restart` 等接口（均 404）。
- 未执行 Git 写操作。

### 2026-12-27（M3 构建、联调与重启修复验证）

- 构建：临时 `~/.cargo/config.toml` 配置 rsproxy 镜像完成 release 构建（`TRAE社区监控.exe`，11,364,864 字节）；通过镜像下载 `nsis-3.11.zip` 与 `nsis_tauri_utils.dll`（SHA1 匹配）按 Tauri 期望结构补齐 `%LOCALAPPDATA%\tauri\NSIS\`（`Bin/makensis.exe`、`Plugins/x86-unicode/additional/nsis_tauri_utils.dll` 等），完成 NSIS 构建（`TRAE社区监控_1.0.0_x64-setup.exe`，4,185,952 字节）；构建完成后移除临时 Cargo 镜像配置。
- 联调验证（本机 M3 exe + 真机）：主窗口标题“TRAE社区监控”，CSP 生效且页面渲染、Tauri 命令调用正常；设备部署引导显示“设备在线”，步骤 01 显示局域网已开启与本机地址；检测设备返回“设备可达，应用文件已是最新版本”；点击推送出现 `config.json` 冲突确认（162 B），选择覆盖后上传 9 个文件 850.7 KB，设备 8 个应用文件与 `config.json`（236 B）大小与本地一致；设备拉取记录更新为“设备已成功连接并拉取快照”；开机自启开关开启后写入 `HKCU\...\Run\TRAE社区监控`，关闭后删除；请求统计 `total=31/failed=0` 并在界面显示。
- 重启缺陷修复：首次点击“重启采集器”未启动新实例（DEF-20261227-08）；排查确认 `cmd /C` 参数经 `Command::args` 转义后失效，改用 `CommandExt::raw_arg` 原样传参后复验通过（旧进程退出、约 2 秒后新实例启动、17890 恢复监听）。
- 最终校验：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（55 项通过）、`pnpm --dir collector build` 通过；`main.lua` Lua 5.3 语法检查通过。
- 待用户真机确认：重启设备应用加载新 `main.lua` 与 `config.json` 后，三项展示配置（可改为非默认值验证）与去空格应用名显示正常；干净 Windows 环境安装复验（V-012）。
- 未执行 Git 写操作。

### 2026-12-28（M3 真机确认与代码文档整理）

- 用户真机确认 M3 生效：设备重启应用后应用名“TRAE社区监控”、三项展示配置与设备部署引导流程正常（V-013 已通过）。
- 代码整理：精简 `DeployStatus` 中界面未使用的字段（`version`、`bind`、`snapshot_ready`、`personal_status`、`username`），同步前端 `DeployStatus` 类型（D-038）；设备端与其余逻辑不变。
- 文档同步：M3 状态更新为已完成（用户真机确认）；V-013 标记已通过；更新 [项目计划](02-plan.md)、[系统设计](03-design.md)、[开发指南](04-development.md)、[可行性分析](01-feasibility.md)、[缺陷管理](06-defects.md) 与 README；文档链接与 JSON 示例校验通过。
- 重新构建最终便携 exe（11,364,864 字节）与 NSIS 安装包（4,185,952 字节），产物复制到 `artifacts/`（`artifacts/` 被忽略）；最终校验 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（55 项通过）、`pnpm --dir collector build`、`luaparse`（Lua 5.3）与文档链接/JSON 校验均通过。用户已用 NSIS 安装包安装到 `%LOCALAPPDATA%\TRAE社区监控\` 并运行（单实例正常、设备在线）；如安装版需与最新源码字段完全一致，可重新运行最新安装包覆盖安装。
- 未执行 Git 写操作，等待用户审阅并提交。

## 调研证据

核对日期均为 2026-12-27。数值为当时样本，仅用于证明字段存在。

| 编号 | 来源 | 观察结果 | 用途 |
| --- | --- | --- | --- |
| E-001 | [holocubic-apps README](https://github.com/clocteck/holocubic-apps) | Lua 应用包复制到 `/sd/apps/<app-id>/`；`app.info` + 入口 Lua；支持 `http.get/post/request`、`sjson`、`tmr`、`key`、`lv_*`、`wifi` | 证明设备端可拉取并展示 JSON |
| E-002 | [holo_pc_monitor](https://github.com/clocteck/holocubic-apps/tree/main/holo_pc_monitor) | 面向 320×240 屏幕，通过局域网 HTTP 连接电脑端 AIDA64 RemoteSensor | 证明“设备拉取电脑端本地服务”有官方先例 |
| E-003 | [README_APP_RELEASE.md](https://github.com/clocteck/holocubic-apps/blob/main/README_APP_RELEASE.md) | 要求包根目录含 `info.html`、`main.png`；资源用相对路径；核对多语言、HOME 退出与重新打开 | 设备端发布检查清单 |
| E-004 | `https://forum.trae.cn/latest.json` | 200；每页 30 条话题；含标题、回复、浏览、点赞、时间、分类等 | 最新话题数据源 |
| E-005 | `https://forum.trae.cn/about.json` | 200；`about.stats` 含主题/帖子/用户总数及日/周/月活跃统计；样本：主题 101978、帖子 838976、用户 168723、日活 1410 | 社区总览统计 |
| E-006 | `https://forum.trae.cn/categories.json` | 200；分类 ID 29 对应“福利活动”，44 对应“官方训练营”，4 对应“官方公告” | 分类名称映射与活动候选分类 |
| E-007 | `https://forum.trae.cn/top.json` | 200；返回热门话题列表 | 热门话题数据源 |
| E-008 | [`/u/TRAE-小阳/summary.json`](https://forum.trae.cn/u/TRAE-%E5%B0%8F%E9%98%B3/summary.json) | 200；`user_summary` 含获赞、发赞、阅读数、访问天数、发帖数等 | 公开用户摘要 |
| E-009 | `https://forum.trae.cn/notifications.json` | 匿名请求返回 403 | 证明个人数据与提醒需要登录态 |
| E-010 | [activity-board](https://traedemo.lfzy.top/activity-board/) 与 `assets/js/data.js` | 数据来自静态 `DEFAULT_ACTIVITIES` 数组；2026-12-27 拉取快照标注 2026.12.22，共 100 条；字段含 `id/title/tag/status/start/end/link/views/posts` 等 | 仅作为统计方法参考；不作为数据源 |
| E-011 | [Tauri 2 文档](https://v2.tauri.app/start/) 与 [`WebviewWindow`](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html) | Tauri 2 使用系统 WebView；`WebviewWindow::cookies()` 可读取运行时 Cookie；文档提示 Windows 同步调用可能死锁 | 登录态技术路径与风险 |
| E-012 | [TRAE 社区活动看板页面](https://traedemo.lfzy.top/activity-board/) | 页面显示“刷新活动”并加载 `data.js`，未发现实时后端 API 调用 | 确认活动看板是快照而非实时接口 |
| E-013 | 活动看板 `assets/js/统计-stats.js`、`assets/js/app.js` | 统计口径：`all/live/upcoming/past/months`；月份键从 `start/month/date` 提取；状态缺失时先匹配结束类关键词再按日期比较；月度分布取最近最多 10 个有数据月份；置顶优先，支持热门/最新排序 | 采集端活动识别与统计方法参考 |
| E-014 | `https://forum.trae.cn/c/29.json`、`/c/44.json`、`/c/4.json` | 200；返回分类主题列表；分类 29 共 52 个主题，含置顶帖及标题带“已结束/已开奖”等状态词的活动帖 | 活动候选发现与状态推断依据 |
| E-015 | `https://forum.trae.cn/search.json?q=福利活动` | 200；返回 `posts/topics/users/categories/tags` 等 | 活动候选补充来源；需限频使用 |
| E-016 | 本地 M0-A 原型（2026-12-27） | 登录页匿名写入 5 个 Cookie；匿名 `/session/current.json` 返回 404；登录窗口可正常加载豆包/飞书登录页 | 登录判断必须以会话接口为准；登录窗口路径可用 |
| E-017 | Tauri 2.11 + WebView2 本地观察 | 同步命令创建窗口会挂起；登录窗口共用默认数据目录时页面空白；改为 async 命令 + 独立登录数据目录后正常加载 | 登录窗口实现约束 |
| E-018 | `https://forum.trae.cn/leaderboard/1.json` 与 `?period=daily` | 2026-12-27 匿名请求均返回 200；响应含 `leaderboard`、`users[]`（`username`、`total_score`、`position`）与 `personal`；匿名时 `personal={}`；`period=daily` 返回当日榜单，`total_score` 为当日分数 | 个人点数/今日点数数据源 |
| E-019 | discourse-gamification 插件前端脚本（`discourse-gamification_main...digested.js`） | 脚本读取 `model.personal.position`、`model.personal.user.id` 与 `model.personal.user.total_score`；`users[]` 每项含 `total_score`；当前用户通过 `users[].id === personal.user.id` 标记 | 确认登录态排行榜 `personal.user.total_score` 字段结构，用于点数归一化 |
| E-020 | HoloCubic 固件 HTTP 接口实测（2026-12-27 真机） | 可用：`PUT /api/system/fs/upload?path=...`（返回 `ok` 与 entry 大小）、`POST /api/system/fs/mkdir?path=...`（目录已存在时幂等返回 ok）、`GET /api/system/fs/list?path=...`、`GET /api/system/fs/stat?path=...`（不存在返回 404 `{"ok":false,"error":"path not found"}`）；404：`/api/system/fs/read`、`/api/system/reboot`、`/api/system/restart`、`/api/system/info`、`/api/system/status`、`/api/system/device`、`/api/system/version`；`OPTIONS` 返回 405 | 引导安装只能检测文件存在/大小并写入，无法读取设备文件内容或调用重启接口；冲突处理改为“检测存在后询问用户”，重启设备与应用启动由用户手动完成 |

## 待验证事项

| 编号 | 验证项 | 所属里程碑 | 状态 | 结论 |
| --- | --- | --- | --- | --- |
| V-001 | Tauri 2 登录窗口完成论坛登录并异步读取 Cookie | M0 | 已通过（用户人工测试） | 用户测试未发现问题；登录页加载与登录流程正常 |
| V-002 | 携带 Cookie 调用 `/session/current.json` 与 `/notifications.json` 返回 200 | M0 | 已通过（用户人工测试） | 用户测试未发现问题；脱敏后的字段结构待补充到记录 |
| V-003 | 重启后登录态保持，清理 Cookie 后可检测失效并清空个人数据 | M0/M1 | 部分通过（2026-12-27） | 重启后会话保持并恢复个人数据；失效检测/清空个人字段由单元测试与代码路径覆盖，清空 Cookie 的真机人工验证待补 |
| V-004 | HoloCubic 真机通过 `http.get` 拉取快照并渲染 320×240 页面 | M0/M1 | 已通过（真机拉取） | M0-B 验证样例链路；M1 实测设备持续连接 17890 端口拉取真实快照，用户已确认设备端数据更新 |
| V-005 | 断网、服务停止、Token 错误、非法 JSON 时设备降级正确 | M0/M1 | 部分通过（2026-12-27） | 401/404/405/503、来源失败保留旧数据、预算截断由本地测试覆盖；设备离线/恢复与 Token 错误提示待人工验证 |
| V-006 | 登录态字段与快照 `personal` 契约对齐 | M0/M1 | 已通过（2026-12-27） | 本机快照返回 `status/username/trust_level/unread_*/summary/checked_at/alerts`；缺失字段为 `null`，未读私信回退字段生效 |
| V-007 | 活动候选、分类、状态推断、月份统计规则验证与人工抽样 | M0/M1 | 已通过（2026-12-27） | 基于真实样本完成抽样与规则修订，当前统计 63 活动/6 进行中/0 即将/57 往期/10 个月；规则与边界样本见 03-design 与 D-022 |
| V-008 | 通知字段归一化为 `personal.alerts`（标题、类型、时间、链接、已读） | M0/M1 | 已通过（2026-12-27） | 类型映射 1–34、未读优先排序、标题截断与私信脱敏有单测覆盖；真实通知数据返回正常 |
| V-009 | 单屏布局细节：右下角状态标签、统计标签与数值间距、数字紧凑表示（k/m）、最新话题/活动逐条滚动 3 秒/条且刷新不重置索引、活动仅进行中、标题按真实字宽最多四行占满内容区且英文单词不拆、元信息完整、tips 10 秒/条、未登录保留左右结构、固定布局 | M2 | 已通过（2026-12-27 用户真机确认） | 用户确认设备端显示正常；多轮真机反馈已按 D-029~D-033 调整并修复 DEF-20261227-03/04/05/06；离线/Token/断网等人工回归项在 M3 发布前继续补验 |
| V-010 | 托盘图标、关闭到托盘、托盘退出与单实例 | M1 | 已通过（2026-12-27） | 托盘图标显示、关闭到托盘后后台继续运行、单实例唤起已验证；用户反馈修复后正常 |
| V-011 | 登录态 `/leaderboard/1.json` 返回当前用户点数（个人点数/今日点数），并与快照 `personal.points`/`personal.today_points` 对齐 | M2 | 已通过（2026-12-27 用户真机确认） | 本机登录态实测快照返回 `points`/`today_points` 且随刷新变化；用户已确认设备端点数展示正常 |
| V-012 | M3 引导安装程序在干净 Windows + 真机完成“安装 → 连接设备 → 推送应用与配置 → 重启设备并启动应用 → 启动采集器”全流程及失败兜底 | M3 | 部分通过（待干净环境复验） | 本机与真机验证见 V-014；干净 Windows 环境安装复验待用户执行 |
| V-013 | HoloCubic 三项展示配置 `scroll_sec`/`tips_sec`/`max_items` 生效（默认 3/10/0，越界夹取，`max_items>0` 截取） | M3 | 已通过（2026-12-28 用户真机确认） | 设备端已实现并推送（`config.json` 含三项配置，旧配置缺省兼容）；用户已确认真机重启应用后新应用名“TRAE社区监控”与三项配置生效 |
| V-014 | 设备部署引导：启用局域网并生成 Token、重启采集器、检测设备、推送内嵌应用包、`config.json` 冲突询问、设备拉取记录 | M3 | 已通过（2026-12-27 本机联调 + 真机推送） | 本机实测：检测设备返回“设备可达，应用文件已是最新版本”；`config.json` 冲突提示 162 B 并询问覆盖；覆盖推送上传 9 个文件 850.7 KB，设备 8 个应用文件与 `config.json`（236 B）大小与本地一致；设备拉取记录显示“设备已成功连接并拉取快照”、部署状态“设备在线”。点击“重启采集器”旧进程退出后约 2 秒自动启动新实例（PID 变化、17890 恢复监听、日志出现新启动记录），DEF-20261227-08 已复验关闭 |
| V-015 | NSIS 安装包构建与 CSP 加固后管理界面加载/invoke 正常 | M3 | 已通过（2026-12-27） | CSP 加固后主窗口正常渲染，UI 自动化可读取控件并成功调用 `detect_device`/`prepare_push`/`push_device_app`/`set_autostart` 等命令；NSIS 构建产出 `TRAE社区监控_1.0.0_x64-setup.exe`（4,185,952 字节），便携 exe `TRAE社区监控.exe`（11,364,864 字节）；干净 Windows 环境安装复验待用户执行（V-012） |
| V-016 | 开机自启开关（HKCU Run）、请求统计、私信刷新单飞 | M3 | 部分通过 | 开机自启：开启后 `HKCU\...\Run` 出现值 `TRAE社区监控` = 当前 exe 路径，关闭后删除；请求统计：仪表盘 `requests.total=31/failed=0` 且界面显示“论坛请求 总数 / 失败”；私信单飞由原子标志实现，未人工触发并发，待后续回归 |

## 记录模板

新增决策时复制以下格式到“决策记录”：

```text
| D-XXX | YYYY-MM-DD | 决策内容 | 已采用/待确认/已废弃 | 理由、替代方案与影响 |
```

新增工作日志时按日期追加：

```text
### YYYY-MM-DD（主题）

- 完成事项
- 发现的问题与处理
- 下一步
```

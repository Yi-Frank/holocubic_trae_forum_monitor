# 项目记录

> 状态：已确认（持续更新）  
> 最近更新：2026-12-27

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
| D-013 | 2026-12-27 | HoloCubic 展示布局可配置；首版实现单屏动态展示总览/活动/个人提醒，具体布局后续讨论确认 | 已采用（用户确认） | 取消固定三页切换；v1 只内置 `single_screen_cycle`，配置与布局细节待评审 |
| D-014 | 2026-12-27 | 文档编写与修正为强制规则，贯穿所有任务，纳入任务完成定义 | 已采用（用户确认） | 规则写入 [docs/README.md](README.md#文档执行规则强制)，任务收尾必须检查文档同步 |
| D-015 | 2026-12-27 | 活动统计口径与数据结构写入设计契约，个人数据仍只在内存保存 | 已采用 | 支撑设备端活动统计展示；会话失效时清空个人数据与提醒 |
| D-016 | 2026-12-27 | 任务执行中助手仅允许只读 Git 查询；所有提交、变更、合并等 Git 写操作均由用户执行 | 已采用（用户确认） | 助手不得执行 `add`/`commit`/`merge`/`rebase`/`push` 等；任务收尾只报告变更文件、验证结果和建议提交信息 |
| D-017 | 2026-12-27 | M0-A 登录窗口使用独立 WebView2 数据目录；窗口创建与 Cookie 读取均走异步路径 | 已采用 | 避免多个 WebView2 环境共用用户数据目录及同步命令阻塞主线程；登录窗口不授予 Tauri IPC 权限 |
| D-018 | 2026-12-27 | 将 Windows exe/安装包与托盘图标纳入 M3；v1 优先便携 exe + NSIS 安装包，托盘使用 Tauri `tray-icon` | 已采用 | 关闭主窗口默认隐藏到托盘；菜单提供显示主窗口、打开社区登录、退出；真正退出时释放调度器/HTTP 服务/WebView |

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

## 待验证事项

| 编号 | 验证项 | 所属里程碑 | 状态 | 结论 |
| --- | --- | --- | --- | --- |
| V-001 | Tauri 2 登录窗口完成论坛登录并异步读取 Cookie | M0 | 已通过（用户人工测试） | 用户测试未发现问题；登录页加载与登录流程正常 |
| V-002 | 携带 Cookie 调用 `/session/current.json` 与 `/notifications.json` 返回 200 | M0 | 已通过（用户人工测试） | 用户测试未发现问题；脱敏后的字段结构待补充到记录 |
| V-003 | 重启后登录态保持，清理 Cookie 后可检测失效并清空个人数据 | M0 | 待开始 | — |
| V-004 | HoloCubic 真机通过 `http.get` 拉取快照并渲染 320×240 页面 | M0 | 待开始 | — |
| V-005 | 断网、服务停止、Token 错误、非法 JSON 时设备降级正确 | M0/M1 | 待开始 | — |
| V-006 | 登录态字段与快照 `personal` 契约对齐 | M0/M2 | 待开始 | — |
| V-007 | 活动候选、分类、状态推断、月份统计规则验证与人工抽样 | M0/M1 | 待开始 | — |
| V-008 | 通知字段归一化为 `personal.alerts`（标题、类型、时间、链接、已读） | M0/M2 | 待开始 | — |
| V-009 | 单屏动态展示的轮播顺序、停留时间、提醒优先级、按键交互 | M2 前布局评审 | 待确认 | — |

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

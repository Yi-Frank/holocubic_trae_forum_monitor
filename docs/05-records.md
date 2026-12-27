# 项目记录

> 状态：持续更新  
> 最近更新：2026-12-27

本文记录关键决策、工作日志和调研证据。缺陷记录见 [缺陷管理](06-defects.md)。

## 决策记录

| 编号 | 日期 | 决策 | 状态 | 理由与影响 |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-27 | 项目采用“本地采集器 + HoloCubic Lua 应用”两组件架构 | 已采用 | 符合原始思路；采集与登录留在本机，设备只拉取快照 |
| D-002 | 2026-12-27 | HoloCubic 应用使用 Lua + LVGL，部署到 `/sd/apps/trae_monitor/` | 已采用 | 官方应用模型支持 `http`、`sjson`、LVGL、按键与定时器；320×240 屏幕 |
| D-003 | 2026-12-27 | 采集器使用 Rust + Tauri 2；系统 WebView 负责登录，Rust HTTP 客户端负责采集 | 已采用 | 复用系统 WebView 会话；避免在页面中注入脚本抓取 DOM；跨平台差异由 `auth` 模块隔离 |
| D-004 | 2026-12-27 | 先交付匿名公开数据 MVP，再在 M0 验证通过后加入登录态个人数据 | 已采用 | 公开接口已实测可用；登录态 Cookie 读取是主要风险，先隔离风险 |
| D-005 | 2026-12-27 | 论坛 JSON API 为主数据源；活动看板静态快照为可选补充 | 已采用 | 活动看板是第三方静态数据，不能作为唯一来源；失败时不影响主数据 |
| D-006 | 2026-12-27 | 本地 API 只读；默认监听 `127.0.0.1`；局域网访问强制 Token | 已采用 | 降低局域网暴露面；设备端只保存设备 Token，不保存论坛登录态 |
| D-007 | 2026-12-27 | 初始仓库只提交文档与忽略规则，不提前写实现代码 | 已采用 | 先评审可行性与设计，再进入 M0 验证和脚手架 |
| D-008 | 2026-12-27 | “监控插件”按本地桌面采集器理解，不做浏览器扩展 | 待确认 | 若用户要求浏览器扩展形态，需要重新评估登录态路径和分发方式 |
| D-009 | 2026-12-27 | 首发平台以 Windows 为主，代码保持跨平台结构 | 待确认 | WebView Cookie 读取在 Windows 上需验证异步调用；macOS/Linux 需单独适配 |
| D-010 | 2026-12-27 | HoloCubic 首版设总览、活动、个人三页 | 待确认 | 320×240 下信息密度可控；个人页在未登录时显示引导 |

## 工作日志

### 2026-12-27

- 确认工作区为空目录，未初始化 Git；本机工具链：Rust/Cargo 1.97.0、Node.js 24.18.0、pnpm 11.10.0、Git 2.54.0。
- 调研 HoloCubic 应用开发资料与官方示例，确认 Lua 应用模型、网络接口、LVGL 和 320×240 屏幕，以及 `holo_pc_monitor` 的局域网拉取先例。
- 实测 TRAE 社区公开接口与未登录私有接口行为，记录到下方证据表。
- 检查活动看板页面与 `assets/js/data.js`，确认其为静态快照。
- 核对 Tauri 2 文档中系统 WebView 与 `WebviewWindow::cookies()` 的能力及 Windows 死锁注意事项。
- 初始化 Git 仓库（`main` 分支），创建 `.gitignore`。
- 创建 README 与六份项目文档：可行性、计划、设计、开发、记录、缺陷。
- 未创建任何实现代码；下一步等待文档评审并启动 M0 验证。

## 调研证据

核对日期均为 2026-12-27。数值为当时样本，仅用于证明字段存在。

| 编号 | 来源 | 观察结果 | 用途 |
| --- | --- | --- | --- |
| E-001 | [holocubic-apps README](https://github.com/clocteck/holocubic-apps) | Lua 应用包复制到 `/sd/apps/<app-id>/`；`app.info` + 入口 Lua；支持 `http.get/post/request`、`sjson`、`tmr`、`key`、`lv_*`、`wifi` | 证明设备端可拉取并展示 JSON |
| E-002 | [holo_pc_monitor](https://github.com/clocteck/holocubic-apps/tree/main/holo_pc_monitor) | 面向 320×240 屏幕，通过局域网 HTTP 连接电脑端 AIDA64 RemoteSensor | 证明“设备拉取电脑端本地服务”有官方先例 |
| E-003 | [README_APP_RELEASE.md](https://github.com/clocteck/holocubic-apps/blob/main/README_APP_RELEASE.md) | 要求包根目录含 `info.html`、`main.png`；资源用相对路径；核对多语言、HOME 退出与重新打开 | 设备端发布检查清单 |
| E-004 | `https://forum.trae.cn/latest.json` | 200；每页 30 条话题；含标题、回复、浏览、点赞、时间、分类等 | 最新话题数据源 |
| E-005 | `https://forum.trae.cn/about.json` | 200；`about.stats` 含主题/帖子/用户总数及日/周/月活跃统计；样本：主题 101978、帖子 838976、用户 168723、日活 1410 | 社区总览统计 |
| E-006 | `https://forum.trae.cn/categories.json` | 200；分类 ID 29 对应“福利活动” | 分类名称映射 |
| E-007 | `https://forum.trae.cn/top.json` | 200；返回热门话题列表 | 热门话题数据源 |
| E-008 | [`/u/TRAE-小阳/summary.json`](https://forum.trae.cn/u/TRAE-%E5%B0%8F%E9%98%B3/summary.json) | 200；`user_summary` 含获赞、发赞、阅读数、访问天数、发帖数等 | 公开用户摘要 |
| E-009 | `https://forum.trae.cn/notifications.json` | 匿名请求返回 403 | 证明个人数据需要登录态 |
| E-010 | [activity-board](https://traedemo.lfzy.top/activity-board/) 与 `assets/js/data.js` | 数据来自静态 `DEFAULT_ACTIVITIES` 数组；2026-12-27 拉取快照标注 2026.12.22，共 100 条；字段含 `id/title/tag/status/start/end/link/views/posts` 等 | 活动信息可选来源及解析字段 |
| E-011 | [Tauri 2 文档](https://v2.tauri.app/start/) 与 [`WebviewWindow`](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html) | Tauri 2 使用系统 WebView；`WebviewWindow::cookies()` 可读取运行时 Cookie；文档提示 Windows 同步调用可能死锁 | 登录态技术路径与风险 |
| E-012 | [TRAE 社区活动看板页面](https://traedemo.lfzy.top/activity-board/) | 页面显示“刷新活动”并加载 `data.js`，未发现实时后端 API 调用 | 确认活动看板是快照而非实时接口 |

## 待验证事项

| 编号 | 验证项 | 所属里程碑 | 状态 | 结论 |
| --- | --- | --- | --- | --- |
| V-001 | Tauri 2 登录窗口完成论坛登录并异步读取 Cookie | M0 | 待开始 | — |
| V-002 | 携带 Cookie 调用 `/session/current.json` 与 `/notifications.json` 返回 200 | M0 | 待开始 | — |
| V-003 | 重启后登录态保持，清理 Cookie 后可检测失效 | M0 | 待开始 | — |
| V-004 | HoloCubic 真机通过 `http.get` 拉取快照并渲染 320×240 页面 | M0 | 待开始 | — |
| V-005 | 断网、服务停止、Token 错误、非法 JSON 时设备降级正确 | M0/M1 | 待开始 | — |
| V-006 | 登录态字段与快照 `personal` 契约对齐 | M0/M2 | 待开始 | — |
| V-007 | 活动看板使用条款与来源标注方式 | M1 前 | 待确认 | — |

## 记录模板

新增决策时复制以下格式到“决策记录”：

```text
| D-XXX | YYYY-MM-DD | 决策内容 | 已采用/待确认/已废弃 | 理由、替代方案与影响 |
```

新增工作日志时按日期倒序或追加：

```text
### YYYY-MM-DD

- 完成事项
- 发现的问题与处理
- 下一步
```

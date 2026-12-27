# HoloCubic TRAE 社区监控

在本地采集 TRAE 社区数据，并通过 HoloCubic 设备上的 Lua 应用展示。

> 当前阶段：M1/M2 已完成（2026-12-27，M2 已获用户真机确认）；M3 已完成（2026-12-28 用户真机确认）：Windows 端统一名称“TRAE社区监控”与版本 `1.0.0`（NSIS 安装包与便携 exe 已构建），设备端应用名“TRAE社区监控”；设备展示配置开放 `scroll_sec`/`tips_sec`/`max_items` 三项；新增“设备部署引导”（启用局域网并生成 Token、重启采集器、手动输入设备地址并检测、推送内嵌应用包、已有 `config.json` 时询问覆盖、手动重启引导与设备拉取检测）、开机自启开关、请求统计与私信刷新单飞、CSP 加固与 NSIS 安装包配置；本机与真机联调验证通过；不做整页替换/多布局切换。发布前待补验：干净 Windows 安装复验与 M1 遗留人工回归项。

## 目标架构

```text
forum.trae.cn（Discourse JSON API：公开接口 + 登录态接口）
                         |
                         v
        +--------------------------------------------+
        | 本地采集器 collector（Rust + Tauri 2）      |
        | - 系统 WebView：社区登录与登录态维护         |
        | - Rust HTTP 客户端：公开数据、个人数据、提醒  |
        | - 采集端活动识别与统计（不读取第三方看板）    |
        | - SQLite：保存公开快照；个人数据仅内存保存    |
        | - 本地 HTTP API：只读、供局域网设备拉取       |
        +--------------------------------------------+
                         ^
                         | GET /api/v1/snapshot（局域网 HTTP + 设备 Token）
                         |
        +--------------------------------------------+
        | HoloCubic 应用 holocubic-app（Lua + LVGL）  |
        | - 320x240；布局可配置                        |
        | - 首版：单屏展示统计/话题活动/个人点数        |
        | - 定时轮询，失败时保留旧数据并标记过期        |
        +--------------------------------------------+
```

## 组件

| 组件 | 形态 | 职责 |
| --- | --- | --- |
| `collector` | Windows 桌面应用（Tauri 2 + Rust） | 登录、公开与个人数据采集、活动识别统计、存储、提供本地只读 API |
| `holocubic-app` | HoloCubic SD 卡 Lua 应用包 | 拉取快照并在 320x240 屏幕上按配置展示 |

当前目录结构：

```text
collector/                 # 本地采集器（Rust + Tauri 2），含 config.example.toml 与固定测试样本
holocubic-app/package/     # 部署到 /sd/apps/trae_monitor/ 的应用包
scripts/                   # 辅助脚本（含 M0-B 临时样例快照服务）
docs/                      # 项目文档
```

M1 运行方式、配置与接口验证见 [开发指南](docs/04-development.md#m1-采集器运行与联调) 与 [collector/README.md](collector/README.md)。

## 可行性结论

**结论：可行；首版（v1）必须包含登录态个人数据与消息提醒，登录态链路是 v1 的硬门槛。**

- HoloCubic 官方文档确认应用可直接运行 Lua，使用 `http.get`、`sjson`、LVGL 等接口；官方示例 `holo_pc_monitor` 已经采用“设备通过局域网 HTTP 拉取电脑端数据”的架构。
- TRAE 社区是 Discourse 站点。已实测 `/latest.json`、`/about.json`、`/categories.json`、`/top.json`、`/u/{username}/summary.json` 可匿名访问；`/notifications.json` 未登录返回 403，需要登录态。
- Tauri 2 使用系统 WebView，适合完成社区登录并复用系统会话；但“读取 WebView Cookie 并在 Rust 客户端复用”的完整链路必须先通过 M0 验证。
- 活动看板不读取、不抓取、不作为数据源；采集器参考其公开可见的统计口径，直接基于论坛数据实现活动识别、状态分类和统计。

详细论证、风险和验证项见 [可行性分析](docs/01-feasibility.md)。

## 已确认决策

1. **平台**：v1 只做 Windows；macOS/Linux 后续兼容，目前没有测试平台。
2. **首版范围**：必须包含登录态个人数据和消息提醒；匿名公开数据版本只是技术中间态，不是可发布首版。
3. **HoloCubic 展示**：首版实现固定单屏布局：单行社区统计、最新话题/活动左右分栏逐条滚动（默认 3 秒/条）、个人点数/未读私信分栏、底部 tips 轮播（默认 10 秒/条）；M3 开放 `scroll_sec`、`tips_sec`、`max_items` 三项展示配置（写入设备 `config.json`），不做整页替换/多布局切换。
4. **活动数据**：不使用第三方活动看板数据；采集端学习其统计方法，自行采集和统计。
5. **文档规则**：文档编写与修正为强制规则，贯穿所有后续任务，详见 [文档执行规则](docs/README.md#文档执行规则强制)。
6. **Git 操作**：任务执行中助手只查看 Git 状态与历史，不执行提交、变更、合并等任何写操作；所有 Git 写操作由用户执行，详见 [Git 操作规则](docs/README.md#git-操作规则强制)。

## 文档

| 文档 | 内容 |
| --- | --- |
| [docs/README.md](docs/README.md) | 文档地图、强制规则与任务收尾检查清单 |
| [可行性分析](docs/01-feasibility.md) | 参考资料结论、技术证据、风险与 Go/No-Go 条件 |
| [项目计划](docs/02-plan.md) | 范围、里程碑、验收标准、待确认问题 |
| [系统设计](docs/03-design.md) | 组件、数据流、接口契约、登录态、活动统计、HoloCubic 展示与安全设计 |
| [开发指南](docs/04-development.md) | 环境、目录约定、构建调试、部署与测试方法 |
| [项目记录](docs/05-records.md) | 决策记录、工作日志、调研证据 |
| [缺陷管理](docs/06-defects.md) | 缺陷流程、严重级别、模板与当前缺陷列表 |

## 参考项目与资料

- [clocteck/holocubic-apps](https://github.com/clocteck/holocubic-apps)：HoloCubic Lua/LVGL 应用开发资料与示例。
- [forum.trae.cn](https://forum.trae.cn/latest)：TRAE 社区，采集器唯一业务数据源。
- [traedemo.lfzy.top/activity-board](https://traedemo.lfzy.top/activity-board/)：第三方活动看板，仅作为统计方法参考，不作为数据源。
- [Tauri 2](https://v2.tauri.app/)：桌面应用框架与系统 WebView 集成。

## 待确认问题

1. 设备轮询与采集器刷新频率的默认值（Q-004）。
2. 是否需要在后续版本加入历史趋势（Q-006）。
3. “监控插件”是否坚持桌面采集器形态；当前按桌面采集器实现，不做浏览器扩展（Q-007）。

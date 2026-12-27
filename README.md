# HoloCubic TRAE 社区监控

在本地采集 TRAE 社区数据，并通过 HoloCubic 设备上的 Lua 应用展示。

> 当前阶段：规划与可行性确认（2026-12-27）。仓库中只有文档与基础忽略规则，尚未创建可运行代码。

## 目标架构

```text
forum.trae.cn（Discourse JSON API）      traedemo.lfzy.top（活动快照，可选）
                 \                              /
                  v                            v
        +--------------------------------------------+
        | 本地采集器 collector（Rust + Tauri 2）      |
        | - 系统 WebView：社区登录与登录态维护         |
        | - Rust HTTP 客户端：拉取、清洗、聚合数据      |
        | - SQLite：保存最新快照与必要历史             |
        | - 本地 HTTP API：只读、供局域网设备拉取       |
        +--------------------------------------------+
                              ^
                              | GET /api/v1/snapshot（局域网 HTTP）
                              |
        +--------------------------------------------+
        | HoloCubic 应用 holocubic-app（Lua + LVGL）  |
        | - 320x240 界面，按键切页                     |
        | - 定时轮询，失败时保留旧数据并标记过期        |
        +--------------------------------------------+
```

## 组件

| 组件 | 形态 | 职责 |
| --- | --- | --- |
| `collector` | Windows 桌面应用（Tauri 2 + Rust，后续可扩展其他桌面平台） | 登录、采集、聚合、存储、提供本地只读 API |
| `holocubic-app` | HoloCubic SD 卡 Lua 应用包 | 拉取快照并在 320x240 屏幕上展示 |

计划中的目录结构：

```text
collector/                 # 本地采集器（Rust + Tauri 2）
holocubic-app/package/     # 部署到 /sd/apps/trae_monitor/ 的应用包
docs/                      # 项目文档
```

## 可行性结论

**结论：可行，建议按“公开数据 MVP → 登录态个人数据 → 稳定性与体验”分阶段推进。**

- HoloCubic 官方文档确认应用可直接运行 Lua，使用 `http.get`、`sjson`、LVGL 等接口；官方示例 `holo_pc_monitor` 已经采用“设备通过局域网 HTTP 拉取电脑端数据”的架构。
- TRAE 社区是 Discourse 站点。已实测 `/latest.json`、`/about.json`、`/categories.json`、`/top.json`、`/u/{username}/summary.json` 可匿名访问；`/notifications.json` 未登录返回 403，需要登录态。
- Tauri 2 使用系统 WebView，适合完成社区登录并复用系统会话；但“读取 WebView Cookie 并在 Rust 客户端复用”的完整链路仍需先做验证原型。
- 活动看板站点提供的是静态 `assets/js/data.js` 快照，不是实时 API；它适合作为活动信息的补充来源，不应成为唯一数据源。

详细论证、风险和验证项见 [可行性分析](docs/01-feasibility.md)。

## 文档

| 文档 | 内容 |
| --- | --- |
| [docs/README.md](docs/README.md) | 文档地图与维护约定 |
| [可行性分析](docs/01-feasibility.md) | 参考资料结论、技术证据、风险与 Go/No-Go 条件 |
| [项目计划](docs/02-plan.md) | 范围、里程碑、验收标准、待确认问题 |
| [系统设计](docs/03-design.md) | 组件、数据流、接口契约、登录态、HoloCubic 界面与安全设计 |
| [开发指南](docs/04-development.md) | 环境、目录约定、构建调试、部署与测试方法 |
| [项目记录](docs/05-records.md) | 决策记录、工作日志、调研证据 |
| [缺陷管理](docs/06-defects.md) | 缺陷流程、严重级别、模板与当前缺陷列表 |

## 参考项目与资料

- [clocteck/holocubic-apps](https://github.com/clocteck/holocubic-apps)：HoloCubic Lua/LVGL 应用开发资料与示例。
- [forum.trae.cn](https://forum.trae.cn/latest)：TRAE 社区，Discourse JSON API 数据源。
- [traedemo.lfzy.top/activity-board](https://traedemo.lfzy.top/activity-board/)：第三方 TRAE 社区活动看板，活动快照来源。
- [Tauri 2](https://v2.tauri.app/)：桌面应用框架与系统 WebView 集成。

## 待确认问题

1. 采集器首发平台是否只做 Windows，还是同时要求 macOS/Linux？
2. 登录态个人数据是否必须进入首个可用版本，还是先交付匿名公开数据版本？
3. HoloCubic 首屏优先级：社区总览、活动看板、个人数据，还是多页轮播？
4. 是否允许采集器读取活动看板站点的静态快照，并在设备上标注来源？

# collector

HoloCubic TRAE 社区监控采集器（Tauri 2 + Rust + Vite/TypeScript）。

## 当前阶段

M1 已完成：采集器核心已实现并完成本机与设备联调。M2 已完成（用户真机确认）：登录态个人数据与提醒、个人点数采集（`/leaderboard/1.json` 与 `?period=daily`，写入 `personal.points`/`personal.today_points`）已接通；HoloCubic 固定单屏布局已重构并上传设备，用户已确认显示正常。详见 [项目计划](../docs/02-plan.md) 与 [系统设计](../docs/03-design.md)。

- 公开数据：`/about.json`、`/latest.json`、`/top.json`、`/categories.json`、活动分类与受控关键词搜索，按来源独立周期采集并退避重试。
- 活动识别与统计：候选发现、去重、规则分类、状态推断、日期区间解析、月份统计、本地覆盖清单；不访问第三方活动看板。
- 登录态：独立系统 WebView 登录窗口、异步 Cookie 读取、`/session/current.json`、`/notifications.json`、`/u/{username}/summary.json`、`/leaderboard/1.json`（个人点数与今日点数）；个人数据仅保存在内存中，不写入 SQLite、日志或设备。
- 存储与恢复：SQLite 仅保存公开快照与来源状态；启动后先恢复公开快照，个人状态为 `disabled`，登录态验证成功后才返回个人数据。
- 本地只读 API：`GET /api/v1/health`、`GET /api/v1/snapshot`；开启 Token 后两个接口都校验 `X-Device-Token`（常量时间比较）；响应体按 ≤ 12 KB 目标截断、硬上限 16 KB。
- 管理界面：展示监听地址、局域网模式、Token 配置状态、来源健康、社区/活动/个人摘要（含个人点数/今日点数）；提供打开社区登录窗口、检查登录态与刷新状态。
- 托盘与单实例：任务栏托盘图标（显示主窗口 / 打开社区登录 / 退出），关闭主窗口隐藏到托盘，重复启动唤起已有窗口；只有托盘“退出”才完全结束进程。

## 配置与数据位置

- 配置：`%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml`（首次启动自动生成默认仅本机配置；示例见 `config.example.toml`）。
- SQLite：`%LOCALAPPDATA%\com.holocubic.trae-monitor\collector.db`。
- 日志：`%LOCALAPPDATA%\com.holocubic.trae-monitor\logs\collector.log.YYYY-MM-DD`。
- 登录窗口 WebView2 数据：`%LOCALAPPDATA%\com.holocubic.trae-monitor-login\EBWebView`。
- 开启局域网模式需设置 `lan_enabled = true` 与至少 32 个字符的随机 `device_token`，并把同一 Token 写入设备 `/sd/apps/trae_monitor/config.json`。

## 运行与构建

在 `collector/` 目录执行：

```pwsh
pnpm install
pnpm tauri dev
```

或使用仓库根目录命令构建便携 release exe：

```pwsh
# 推荐：Tauri CLI 会构建前端并启用 custom-protocol 嵌入资源
pnpm --dir collector tauri build --no-bundle
# 或手动分步构建（必须启用 custom-protocol，否则主窗口显示“无法访问此页面”）
pnpm --dir collector build
cargo build --manifest-path collector/src-tauri/Cargo.toml --release --features custom-protocol
# 产物：collector/src-tauri/target/release/collector.exe
```

若本机访问 crates.io 索引较慢，可在 Cargo 命令后追加镜像参数（仅影响当次命令）：

```pwsh
--config 'source.crates-io.replace-with="rsproxy-sparse"' --config 'source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"'
```

## 测试

```pwsh
cargo fmt --manifest-path collector/src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path collector/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path collector/src-tauri/Cargo.toml
pnpm --dir collector build
```

固定测试样本位于 `src-tauri/tests/fixtures/`，不包含真实 Cookie、Token、通知正文或私信内容。

## 手动验证项

1. 启动采集器，确认日志出现“本地 HTTP API 已监听”，主窗口显示来源状态与社区/活动摘要。
2. 使用 Token 访问 `/api/v1/health` 与 `/api/v1/snapshot`；无 Token 返回 401；首次采集前快照返回 503。
3. 打开登录窗口并完成社区登录，点击“检查登录态”；快照 `personal.status` 应为 `ok`，包含个人摘要、点数（`points`/`today_points`）与最多 5 条提醒。
4. 退出采集器并重启：公开快照先从 SQLite 恢复；登录态验证成功后再返回个人数据。
5. 设备端使用与采集器一致的 Token 与局域网地址，确认显示真实社区数据、活动摘要与个人提醒。
6. 停止采集器：设备保留旧数据并标记过期/离线；恢复采集器后自动恢复在线。
7. 使登录态失效（如清空 `com.holocubic.trae-monitor-login` 目录）：个人字段清空、`personal.status` 为 `expired`/`disabled`，公开数据与活动统计继续可用。

> 界面与日志只显示状态、计数和脱敏错误，不显示 Cookie、Token、通知正文或私信内容。

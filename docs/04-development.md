# 开发指南

> 状态：已确认（范围）；M0/M1/M2/M3 已完成（M3 已获用户真机确认）  
> 更新日期：2026-12-28

## 当前仓库状态

- M1 已完成：采集器已在 `collector/` 实现配置、公开数据源、活动识别统计、SQLite 公开快照、调度与退避、本地只读 API（Token 校验）、登录态个人数据与提醒；运行说明见 [collector/README.md](../collector/README.md)。
- M2 已完成（用户真机确认）：登录窗口、个人数据、提醒、管理界面与安全自查基础已在 M1 落地；补充个人点数采集（`/leaderboard/1.json` 与 `?period=daily` → `personal.points`/`personal.today_points`）与 HoloCubic 固定单屏布局（3 秒逐条滚动、10 秒 tips、左右分栏、非 0 红色、失效左右结构占位、数字紧凑表示、按真实字宽排版）；设计见 [系统设计](03-design.md#页面与信息架构2026-12-27-已确认)。
- M3 已完成（2026-12-28 用户真机确认）：Windows 端对外名称统一“TRAE社区监控”（版本 `1.0.0`），设备端应用名“TRAE社区监控”（`app.info`/`main.lua`/`info.html`）；设备端新增 `scroll_sec`/`tips_sec`/`max_items` 三项展示配置；采集器新增设备部署引导（`deploy.rs` + 管理界面步骤 01–05）、开机自启、请求统计与私信刷新单飞、设备拉取记录、CSP 加固与 NSIS 安装包配置。本机与真机联调验证通过（V-014/V-015），重启缺陷 DEF-20261227-08 已修复复验；用户已确认真机重启应用后新应用名与三项配置生效（V-013）。
- M0-A 登录窗口与 Cookie 读取逻辑保留并整合进 M1；M0-B 的 `holocubic-app/package/` 与 `scripts/m0b-snapshot-server.mjs` 保留，其中临时快照服务仅用于 M0-B 样例验证，不再用于 M1 联调。
- 设备端已更新为 M3 版本（应用名去空格、三项展示配置默认值兼容旧 `config.json`），已通过设备部署引导推送到 `/sd/apps/trae_monitor/`（含新 `config.json`），用户已确认真机生效。
- 历史便携 release exe：`artifacts/TRAE-Community-Monitor-M0A.exe`、`M1.exe`、`M2.exe`（`artifacts/` 被忽略，不提交）；M3 产物：`artifacts/TRAE社区监控-1.0.0.exe`（11,364,864 字节）与 `artifacts/TRAE社区监控_1.0.0_x64-setup.exe`（NSIS 安装包，4,185,952 字节）。

## M0-B 设备拉取验证

M0-B 目标：HoloCubic 真机通过局域网 HTTP 拉取快照，渲染统计数字、最新话题、活动摘要和个人提醒，并验证失败降级与恢复。

### 1. 启动临时快照服务

在仓库根目录执行：

```pwsh
node scripts/m0b-snapshot-server.mjs
```

- 默认监听 `0.0.0.0:17890`，默认设备 Token 为 `m0b-local-token`；可通过环境变量 `M0B_PORT`、`M0B_TOKEN` 覆盖。
- 启动日志会打印本机局域网地址，例如 `http://192.168.x.x:17890/api/v1/snapshot`。
- Windows 防火墙首次提示时只允许可信私有网络。
- 该服务返回**样例快照**，仅用于验证设备拉取与渲染，不代表实时论坛数据。

接口冒烟检查：

```pwsh
# 无 Token 应返回 401
curl.exe -sS -o NUL -w "%{http_code}`n" http://127.0.0.1:17890/api/v1/snapshot
# 带 Token 应返回 200
curl.exe -sS -H "X-Device-Token: m0b-local-token" -o NUL -w "%{http_code}`n" http://127.0.0.1:17890/api/v1/snapshot
```

### 2. 部署 HoloCubic 应用包

1. 将 `holocubic-app/package/` 内的全部文件复制到设备 `/sd/apps/trae_monitor/`。也可通过设备固件文件 API `PUT /api/system/fs/upload?path=...` 上传，目录用 `POST /api/system/fs/mkdir?path=...` 创建。
2. 将设备上的 `config.example.json` 复制为 `config.json`，把 `base_url` 改为电脑局域网地址（例如 `http://192.0.2.10:17890`），`device_token` 与临时服务一致。
3. 在 Launcher 中短按 `DOWN` 重新扫描应用（或重启设备），然后打开 **TRAE社区监控**。

`config.json` 属于本机配置，不提交到仓库；仓库只保留 `config.example.json`。

### 3. 预期效果与人工验证项（M0-B 原型）

- 单屏显示：顶部“TRAE 社区监控”和“● 在线”；社区统计（主题/帖子/日活）；最新话题标题与分类/回复/浏览；活动摘要；个人提醒（未读/私信与一条提醒）；底部刷新提示。
- 停止临时服务：设备保留旧数据，状态变为“已过期”或“离线”，并按 15 → 30 → 60 秒退避重试。
- 重新启动临时服务：设备自动恢复“在线”并刷新数据。
- 短按 `HOME` 退出应用，重新打开后无残留定时器或报错。
- 应用包内已包含 Noto Sans CJK 12/16 中文字体（许可证见 `font/OFL-NotoSansCJK.txt`），用于渲染中文标题与界面文案。

## M1 采集器运行与联调

### 1. 配置

首次启动会在 `%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml` 生成默认仅本机配置。需要 HoloCubic 局域网访问时，编辑该文件：

```toml
bind = "127.0.0.1"
port = 17890
lan_enabled = true
device_token = "<至少 32 个字符的随机值>"
```

- `lan_enabled = true` 时实际监听 `0.0.0.0:<port>`，并强制校验 `device_token`（至少 32 个字符）；缺失或过短会使配置校验失败，启动日志与界面显示配置错误并回退为默认仅本机配置。
- 生成 32 字节随机 Token 的示例（十六进制 64 字符）：

```pwsh
[Convert]::ToHexString((1..32 | ForEach-Object { Get-Random -Max 256 })).ToLowerInvariant()
```

- 将同一 Token 写入设备 `/sd/apps/trae_monitor/config.json` 的 `device_token`，`base_url` 指向本机局域网地址与端口。设备端配置不提交到仓库。
- 完整配置字段与默认值见 `collector/config.example.toml`；`activity_search_categories`、`activity_live_window_days` 与 `[[activity_overrides]]` 说明见 [系统设计](03-design.md#采集端规则m1-抽样后固化)。

### 2. 构建与测试

```pwsh
# Rust 格式、静态检查与单元/集成测试（M3 共 55 项）
cargo fmt --manifest-path collector/src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path collector/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path collector/src-tauri/Cargo.toml

# 管理界面构建
pnpm --dir collector build

# 便携 release exe（推荐；会自动构建前端并启用 custom-protocol 嵌入资源）
pnpm --dir collector tauri build --no-bundle

# NSIS 安装包（productName/mainBinaryName 均为 TRAE社区监控，targets 为 ["nsis"]）
pnpm --dir collector tauri build

# 或手动分步构建：必须显式启用 custom-protocol，否则 exe 会加载 localhost:1420 并显示“无法访问此页面”
pnpm --dir collector build
cargo build --manifest-path collector/src-tauri/Cargo.toml --release --features custom-protocol
```

- **重要**：不要只执行不带特性的 `cargo build --release`；缺少 `custom-protocol` 时前端资源不会嵌入 exe（见 [DEF-20261227-01](06-defects.md#def-20261227-01-m1-release-exe-主窗口显示无法访问此页面)）。
- 本机访问 crates.io 索引较慢时，可在上述 Cargo 命令后追加 `--config 'source.crates-io.replace-with="rsproxy-sparse"' --config 'source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"'` 临时使用镜像；该参数只影响当次命令，不修改仓库配置。使用 Tauri CLI 时可在 `~/.cargo/config.toml` 临时配置同一镜像，构建完成后移除；`CARGO_NET_OFFLINE=true` 会因 `web-sys 0.3.108` 未缓存而解析失败（见 [DEF-20261227-07](06-defects.md#def-20261227-07-m3-tauri-cli-构建卡在-cratesio-索引更新与离线构建失败)）。
- NSIS 打包依赖 Tauri 工具缓存 `%LOCALAPPDATA%\tauri\NSIS\`（需包含 `Bin/makensis.exe`、`Plugins/x86-unicode/additional/nsis_tauri_utils.dll`、`Stubs/lzma-x86-unicode`、`Stubs/lzma_solid-x86-unicode` 与 `Include/` 模板）；网络无法下载时可按该结构手动补齐，再执行 `pnpm --dir collector tauri build`。
- 若出现 `cached cgu ... should have an object file` 之类的增量缓存错误，删除 `collector/src-tauri/target/debug/incremental` 或设置 `CARGO_INCREMENTAL=0` 后重试。
- Tauri 相关版本：`tauri = 2.11.5`、`tauri-build = 2.6.3`、`tauri-plugin-single-instance = 2.4.5`，与 `@tauri-apps/* ~2.11` 对齐；升级时需整体升级并验证托盘/单实例。
- 新增 Rust 依赖：`getrandom = "0.2"`（生成设备 Token）与 `winreg = "0.56"`（仅 Windows，读写开机自启注册表）。

### 3. 运行与接口验证

直接运行 `collector/src-tauri/target/release/collector.exe`（或 `artifacts/TRAE-Community-Monitor-M2.exe`）。日志位于 `%LOCALAPPDATA%\com.holocubic.trae-monitor\logs\collector.log.YYYY-MM-DD`，SQLite 位于同目录 `collector.db`。

```pwsh
# 读取本机配置中的 Token（不打印到日志）
$cfg = Get-Content "$env:LOCALAPPDATA\com.holocubic.trae-monitor\config.toml" -Raw
$token = ([regex]::Match($cfg, 'device_token\s*=\s*"([^"]+)"')).Groups[1].Value

# 健康检查（开启 Token 后两个接口都需携带 X-Device-Token）
curl.exe -sS -H "X-Device-Token: $token" http://127.0.0.1:17890/api/v1/health
# 无 Token 应返回 401；带 Token 返回 200 快照
curl.exe -sS -o NUL -w "%{http_code}`n" http://127.0.0.1:17890/api/v1/snapshot
curl.exe -sS -H "X-Device-Token: $token" http://127.0.0.1:17890/api/v1/snapshot
```

预期与验证项：

- 首次启动后约 10–20 秒内完成公开数据与活动扫描；`/api/v1/snapshot` 返回 `schema_version=1`，负载 ≤ 12 KB。
- 停止采集器后重新启动：先从 SQLite 恢复公开快照（`personal.status="disabled"`），登录态验证成功后才返回个人字段与提醒。
- 未登录时 `personal.status="disabled"`；登录后为 `ok` 并包含用户名、信任等级、未读计数、点数（`points`/`today_points`）、摘要字段与最多 5 条提醒；会话失效时变为 `expired` 且个人字段为 `null`、`alerts` 为空数组。
- 设备端每 15/60 秒拉取 `/api/v1/snapshot`；设备配置的 Token 与采集器一致时应显示真实社区统计、最新话题、活动摘要和个人提醒。个人数据仅保存在采集器内存中，不写入 SQLite 或设备。

### 4. 托盘、后台运行与退出

- 启动后任务栏通知区域显示应用图标（蓝黄环形图标）；Windows 11 可能将其收纳到“^”隐藏图标面板，可拖出固定。
- 关闭主窗口不会退出进程，而是隐藏到托盘；后台采集与本地 API 继续运行。
- 左键点击托盘图标显示主窗口；右键菜单包含“显示主窗口”“打开社区登录”“退出”；只有“退出”会停止调度器与 HTTP 服务并结束进程。
- 重复启动 exe 时单实例插件会唤起已有主窗口，不会启动第二套服务。

### 5. 常见排查

- 主窗口显示“无法访问此页面”：确认使用 `pnpm --dir collector tauri build --no-bundle` 或带 `--features custom-protocol` 构建（DEF-20261227-01）。
- 托盘无图标：确认使用包含托盘的新版 exe，并检查 Windows 11 隐藏图标面板。
- 设备显示离线/已过期：确认采集器进程运行、防火墙允许私有网络访问 17890 端口、`lan_enabled=true`、设备 `base_url` 为本机局域网 IP。
- 设备持续认证失败：确认设备 `config.json` 的 `device_token` 与 `%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml` 一致；修改后重启采集器或等待设备下一次轮询。
- 活动统计异常：查看日志中 `活动候选`（debug 级别）与 `活动扫描完成` 记录，或使用 `[[activity_overrides]]` 纠偏；不要请求第三方活动看板。
- 登录态失效：重新打开社区登录窗口完成登录，再在主窗口点击“检查登录态”。

## 文档强制规则

所有开发任务必须遵守 [文档执行规则](README.md#文档执行规则强制)。最低要求：

1. 开工前先阅读受影响文档，确认范围、契约和已知缺陷。
2. 需求、设计、接口、配置、测试策略变化时，同步更新文档，不允许代码与文档长期不一致。
3. 每个任务结束前更新 [项目记录](05-records.md) 或 [缺陷管理](06-defects.md)，并执行文档收尾检查清单。
4. 文档未同步的任务不视为完成，不进入下一里程碑。
5. Git 写操作只由用户执行；任务中助手只做只读 Git 查询，结束只报告变更文件、验证结果和建议提交信息，详见 [Git 操作规则](README.md#git-操作规则强制)。

## 开发环境

2026-12-27 在本机核对到的工具链：

| 工具 | 版本 |
| --- | --- |
| Rust / Cargo | 1.97.0 |
| Node.js | 24.18.0 |
| pnpm | 11.10.0 |
| Git | 2.54.0 |

需要安装的系统依赖：

- Windows：WebView2 Runtime（Windows 11 通常自带）、Visual Studio C++ 构建工具、Tauri 2 所需依赖。
- 前端：Node.js + pnpm。
- HoloCubic 真机、SD 卡、可用的 2.4GHz/局域网 Wi-Fi。
- 可选：设备 DevTools，用于查看设备 IP、上传应用包和调试。

v1 只支持 Windows；macOS/Linux 目前没有测试平台，不纳入 v1 构建与发布验证。

版本与构建注意事项：

- `collector/package.json` 将 `@tauri-apps/api` 与 `@tauri-apps/cli` 固定在 `~2.11.0`，与 Rust 侧 `tauri` 2.11.x 保持同一 minor；升级时需同时升级 NPM 包与 Rust crate，避免版本不匹配。
- 仓库根目录 `.cargo/config.toml` 设置 `cache.auto-clean-frequency = "never"`。Cargo 1.97 默认会清理旧缓存，在本机曾导致首次构建长时间停留在 `Cleaning`；该配置只影响本仓库构建，不改变全局缓存策略。
- `collector/src-tauri/target/` 首次编译约 399 个 crate，属于正常构建过程。

环境检查：

```pwsh
rustc --version
cargo --version
node --version
pnpm --version
git --version
```

## 目标目录结构

```text
holocubic_trae_forum_monitor/
├── README.md
├── .gitignore
├── collector/                     # 本地采集器（Tauri 2 + Rust）
│   ├── src/                       # 管理界面（Vite + TypeScript）
│   ├── src-tauri/                 # Tauri 配置与 Rust 入口
│   │   ├── Cargo.toml
│   │   ├── tests/fixtures/        # 脱敏固定样本（about/latest/search/session/notifications/summary）
│   │   └── src/
│   │       ├── main.rs
│   │       ├── lib.rs             # Tauri 入口、命令、日志与后台任务启动
│   │       ├── config.rs
│   │       ├── auth.rs            # 登录窗口、Cookie、个人数据刷新
│   │       ├── sources/           # forum_public / forum_private
│   │       ├── activities.rs      # 活动候选、分类、状态、日期解析、统计
│   │       ├── normalize.rs       # 快照结构、截断、负载预算
│   │       ├── store.rs           # SQLite 公开快照与来源状态
│   │       ├── scheduler.rs       # 公开/活动/登录态/清理调度与退避
│   │       ├── state.rs           # 内存状态、快照组装、健康汇总
│   │       └── api.rs             # axum 只读 API 与 Token 校验
│   ├── config.example.toml       # 配置示例（可提交）
│   └── config.toml                # 本机配置（忽略，不提交；实际路径在 %LOCALAPPDATA%）
├── holocubic-app/
│   └── package/                   # 部署到 /sd/apps/trae_monitor/
│       ├── app.info
│       ├── main.lua
│       ├── main.png
│       ├── info.html
│       ├── config.example.json
│       └── config.json            # 设备配置（忽略，不提交）
├── scripts/                       # 构建、部署、校验脚本（pwsh）
└── docs/
```

> 具体模块拆分以脚手架落地为准；目录变化同步更新本文和 [系统设计](03-design.md)。

## 配置约定

### 数据与日志位置

采集器运行数据不在 exe 同级目录，而在当前 Windows 用户的本地应用数据目录：

```text
%LOCALAPPDATA%\com.holocubic.trae-monitor\            # 主窗口 WebView2（EBWebView）、config.toml、collector.db、logs\
%LOCALAPPDATA%\com.holocubic.trae-monitor-login\      # 登录窗口 WebView2（EBWebView），保存论坛登录态
```

- M1 已落地 `config.toml`、`collector.db` 与按天滚动的 `logs\collector.log.YYYY-MM-DD`；启动日志记录数据目录、监听地址与 Token 是否已配置（不记录 Token 值）。
- 清空 `com.holocubic.trae-monitor-login` 可强制退出登录态；替换 exe 或移动项目目录不会影响登录态。
- 详细数据分类与安全约束见 [系统设计](03-design.md#位置)。

### 采集器配置

运行时配置位于 `%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml`，仓库只提交 `collector/config.example.toml`。示例：

```toml
# 默认只监听本机；需要 HoloCubic 访问时再开启局域网模式
bind = "127.0.0.1"
port = 17890
lan_enabled = false

# 开启 lan_enabled 后必须设置；至少 32 个字符（建议 32 字节随机值的十六进制表示）
device_token = ""

# 采集周期（秒）
forum_public_sec = 60
forum_private_sec = 60

# 活动候选发现规则（仅访问论坛公开接口，不访问第三方看板）
activity_scan_sec = 1800
activity_categories = [29, 44, 4]
activity_strong_categories = [29]
activity_search_categories = [4, 6, 29, 35, 37, 38, 43, 44, 45]
activity_keywords = [
  "活动", "大赛", "挑战赛", "创作赛", "训练营", "有奖",
  "福利", "征集", "嘉年华", "赢", "送", "抽奖", "奖品", "奖励",
]
activity_max_topics = 100
activity_live_window_days = 45

# 本地纠偏覆盖清单（可选）
# [[activity_overrides]]
# topic_id = 12345
# include = false
# status = "past"
# start = "2026-12-01"
# end = "2026-12-31"
```

- 不要提交真实 `config.toml`、Token、Cookie 或数据库。
- 开启局域网模式时设置 `lan_enabled = true`（实际监听 `0.0.0.0`）并填写至少 32 个字符的随机 Token；`bind` 在局域网模式下不生效。
- Windows 防火墙首次监听局域网端口时会提示，只允许可信私有网络。
- 配置中不得出现第三方活动看板的地址或数据源开关；活动统计只来自论坛公开接口。
- 活动规则细节与阈值见 [系统设计](03-design.md#采集端规则m1-抽样后固化)。

### HoloCubic 配置

将 `holocubic-app/package/config.example.json` 复制为 `/sd/apps/trae_monitor/config.json` 并填写：

```json
{
  "base_url": "http://192.0.2.10:17890",
  "device_token": "<与采集器一致的 Token>",
  "refresh_sec": 60,
  "stale_after_sec": 180
}
```

- v1 固定单屏布局（M2 已实现）：320×240 同屏固定三行（单行统计、最新话题/活动（仅进行中）左右分栏逐条滚动 3 秒/条、个人点数/未读私信分栏），不显示顶部标题行，状态标签悬浮右下角，底部 tips 轮播 10 秒/条；详见 [系统设计](03-design.md#页面与信息架构2026-12-27-已确认)。
- M2 不读取 `display` 配置；展示配置项（滚动节奏、条目数、区块开关等）在 M3 为默认单屏布局增加，不做整页替换/多布局切换；原 `rotation_sec`、`sections` 候选字段已作废。

## 常用命令

以下命令在仓库根目录的 pwsh 中执行：

```pwsh
# 采集器 Rust 检查与测试（仓库根目录没有 Cargo.toml，使用 manifest-path）
cargo fmt --manifest-path collector/src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path collector/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path collector/src-tauri/Cargo.toml

# 采集器前端与管理界面
pnpm --dir collector install
pnpm --dir collector build
pnpm --dir collector dev
pnpm --dir collector tauri dev

# 便携 release exe（推荐；Tauri CLI 会启用 custom-protocol 嵌入前端资源）
pnpm --dir collector tauri build --no-bundle
# 或手动构建（必须带 custom-protocol）
cargo build --manifest-path collector/src-tauri/Cargo.toml --release --features custom-protocol

# 打包 NSIS 安装包（M3 已落地）
pnpm --dir collector tauri build

# 设备端部署（M3 已改为管理界面“设备部署引导”内置推送；无需独立脚本）

# 本地接口冒烟测试（Token 从本机 config.toml 读取，见 M1 章节）
curl.exe -H "X-Device-Token: <token>" http://127.0.0.1:17890/api/v1/snapshot
```

约定：

- pwsh 脚本直接使用 `./scripts/xxx.ps1 -参数` 调用，不套旧版 `powershell -ExecutionPolicy Bypass -File`。
- 若 Tauri 脚手架使用不同包管理器或目录名，以脚手架结果为准并同步更新本文。
- 部署脚本必须支持只上传 `package/` 内文件，并默认跳过本机 `config.json`，避免覆盖设备配置；首次部署时可显式初始化配置。

### 打包与托盘（M1 已实现托盘，M3 完成安装包与引导）

- M1 已实现托盘图标、托盘菜单、关闭到托盘与单实例（见 [系统设计](03-design.md#托盘图标与后台常驻m1-已实现) 与 D-024）。
- M3 打包配置：`productName` 与 `mainBinaryName` 均为 `TRAE社区监控`，版本 `1.0.0`；`bundle.targets = ["nsis"]`，`installMode = "currentUser"`，语言 `SimpChinese`；CSP 已加固（见 [系统设计](03-design.md#本地界面安全加固)）；未配置代码签名，SmartScreen 提示如实告知。
- M3 引导安装程序：采集器主界面“设备部署引导”完成 5 步流程（准备采集器 → 连接设备 → 推送应用与配置 → 重启设备并启动应用 → 启动采集器与收尾）；应用包 8 个文件编译期嵌入 exe（`include_bytes!`），设备配置由引导生成；细节与失败路径见 [系统设计](03-design.md#引导安装程序m3-已实现)。
- 打包后验证 exe 图标、安装包图标、托盘图标来自同一套 `src-tauri/icons/` 资源；HoloCubic 的 `main.png` 单独维护。
- 托盘“退出”必须真正停止调度器、本地 HTTP 服务并释放 WebView；关闭主窗口默认只隐藏到托盘。
- 开机自启：HKCU `Run` 值 `TRAE社区监控` 指向当前 exe；卸载/移动 exe 后需重新设置或关闭。

## 开发约定

### 通用

- 遵守 [文档执行规则](README.md#文档执行规则强制)，开工前读文档，完成前更新文档与记录。
- 遵守 [Git 操作规则](README.md#git-操作规则强制)：任务执行中只查看 Git 状态与历史，不执行 `add`、`commit`、`merge`、`rebase`、`push` 等任何写操作；所有 Git 写操作由用户执行。
- 不访问、不解析、不缓存第三方活动看板的数据或脚本；活动数据只来自论坛公开接口。
- 个人数据（含提醒）只在内存中保存，不写入 SQLite、日志或设备。

### Rust

- 使用 `rustfmt` 与 `clippy -D warnings` 作为提交前门禁。
- 异步运行时使用 Tokio；网络请求使用 `reqwest`；HTTP 服务使用 `axum`；SQLite 使用 `rusqlite`（bundled）。
- 错误使用明确的错误类型（`thiserror`），在边界处转换为用户可读信息；不把 `unwrap()` 用于网络、文件、解析等可失败路径。
- 日志使用 `tracing`；禁止记录 Cookie、Token、Authorization、完整响应体、通知正文或私信内容。
- 解析器只依赖固定 JSON 结构，对缺失字段容错；新增字段先加测试夹具。
- 活动识别与统计规则必须独立实现、可配置、可测试；不得复制第三方看板代码或数据文件。
- Tauri 命令保持异步；Cookie 读取不在同步命令或事件回调中执行。
- 管理界面与登录窗口使用不同的窗口标签和权限配置；远程页面不开放 Tauri IPC。
- 登录态 401/403 时必须清空内存中的个人字段，并标记 `personal.status="expired"`。

### TypeScript / 前端

- 严格模式；只负责状态展示、配置和登录入口，不承载采集逻辑。
- 不直接请求论坛跨域接口；所有论坛访问由 Rust 侧完成。
- 不把 Token 写入 `localStorage`；配置通过 Tauri 命令读写。

### Lua（HoloCubic）

- 不污染全局命名空间；模块用局部表组织。
- 使用 `app.current().entry` 推导安装目录；资源使用包内相对路径，LVGL 路径按官方规则把 `/sd/` 映射为 `S:/`。
- 展示布局由固定单屏布局实现；v1 不做多页切换或 `display` 配置；M3 展示配置为设备 `config.json` 的 `scroll_sec`、`tips_sec`、`max_items` 三项（默认 3/10/0，越界夹取）。
- 网络请求异步执行，同一时刻最多一个在途请求；回调先检查退出标志。
- 退出时注销所有定时器（轮询、区块滚动默认 3 秒/条读 `scroll_sec`、tips 轮播默认 10 秒/条读 `tips_sec`）、调用 `key.off()`；真机验证 HOME 退出后重新打开无残留回调。
- 最新话题、活动与 tips 的当前索引保存在内存状态中；快照刷新只更新数据并收敛索引，不得重置为 0；列表为空时显示“暂无数据”。
- 设备端 Lua 环境不保证提供 `utf8` 库：字符串拆分按 UTF-8 首字节手动解码；标题换行与元信息截断按 `zh_cn_12.bin` 真实字宽估算（CJK 12px、ASCII 约 7px、行高 16px），不要按字符数估算。
- JSON 解析用 `pcall` 包裹；字段缺失时使用默认值，不直接索引可能为 `nil` 的嵌套表。
- 标题与提醒文本在渲染前截断，避免超出 320×240 单屏布局。
- 不在设备端保存论坛账号、密码或 Cookie。

### 文档与 Git

- 提交信息建议使用 Conventional Commits，例如 `docs: add feasibility analysis`、`feat(collector): add snapshot endpoint`、`fix(holocubic): handle stale snapshot`。
- 分支建议：`feat/...`、`fix/...`、`docs/...`；用户提交前确保检查通过。
- 任务执行中助手仅允许只读 Git 查询，不得执行 `git add`、`git commit`、`git merge`、`git rebase`、`git push` 等写操作；所有提交、变更、合并由用户执行。
- 任务结束时由助手列出变更文件、验证结果和建议提交信息，等待用户审阅并提交。
- 影响范围、接口、活动规则或部署方式的变更，同时更新 [项目计划](02-plan.md)、[系统设计](03-design.md)、本文和 [项目记录](05-records.md)。
- 缺陷登记到 [缺陷管理](06-defects.md)，修复说明或建议提交信息关联缺陷编号。

## 调试方法

### 采集器

- 查看日志中的应用数据目录、配置路径与数据库路径。
- 用 `curl.exe` 验证接口：

```pwsh
curl.exe -i http://127.0.0.1:17890/api/v1/health
curl.exe -i -H "X-Device-Token: <token>" http://127.0.0.1:17890/api/v1/snapshot
```

- 模拟来源失败：临时断网、修改错误 URL、返回非法 JSON 的 mock 服务；确认设备仍拿到旧公开快照且 `health.stale=true`。
- 登录态调试：先在 Tauri 登录窗口确认页面已登录，再检查 Rust 侧认证状态；不要打印 Cookie 原文。确认个人字段在会话失效后清空、`personal.alerts` 为空。
- 活动统计调试：输出候选来源、去重数量、分类结果、状态推断和月度统计；用人工抽样核对误判，不请求第三方看板。
- 点数调试：登录态访问 `/leaderboard/1.json`（个人点数）与 `/leaderboard/1.json?period=daily`（今日点数）；匿名访问时 `personal` 为空对象，`users[]` 仍含 `username`/`total_score`/`position`。日志不记录 Cookie 或完整响应体。

### HoloCubic

- 设备联网后，在 Settings 应用或通过 `wifi.sta.getip()` 确认 IP。
- 使用设备 DevTools（`http://<设备IP>/devtools/`，以设备实际开启情况为准）查看文件、上传应用包和运行调试脚本。
- 应用部署路径：`/sd/apps/trae_monitor/`；上传后在 Launcher 中重新扫描应用。
- 常见排查顺序：
  1. 设备能否 ping/访问采集器端口；
  2. `config.json` 是否存在、Token 是否一致、`display` 是否合法；
  3. 采集器是否开启局域网模式并监听正确网卡；
  4. 快照是否超过大小预算或字段不符合契约；
  5. 按 HOME 退出再进入，确认轮询/滚动定时器和请求回调已重置。

## 测试要求

任务完成前至少执行：

```pwsh
cargo fmt --manifest-path collector/src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path collector/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path collector/src-tauri/Cargo.toml
pnpm --dir collector build
```

测试数据放在各模块的 `fixtures/` 或 `tests/fixtures/`，必须脱敏：

- 论坛公开接口固定样本（话题、统计、分类、活动候选分类）；
- 论坛登录态接口固定样本（会话、通知；去除真实用户隐私内容）；
- 活动规则样本（用论坛字段构造，覆盖结束关键词、日期区间、缺失日期、跨月、置顶、去重）；
- 不包含真实 Cookie、Token、手机号、邮箱、私信内容或第三方看板数据文件。

真机回归清单（每次涉及设备端或接口契约的变更执行）：

- [ ] 首次启动、未配置引导、配置正确后恢复
- [ ] 单屏布局正常：无顶部标题行、右下角状态标签、单行 `主题/帖子 xxx/xxx` 与日活（标签与数值有间距、字号/颜色有区分、数字紧凑显示 k/m）、最新话题/活动左右分栏逐条滚动（默认 3 秒/条，快照刷新不重置索引，标题按真实字宽最多四行且占满内容区、英文单词不拆、不超出卡片，元信息完整显示分类/浏览）、活动仅展示进行中、个人点数/未读私信分栏、底部 tips 轮播（默认 10 秒/条）
- [ ] 设备配置 `scroll_sec`/`tips_sec`/`max_items` 生效（缺省按 3/10/0；越界夹取；`max_items > 0` 时每区只滚动前 N 条）
- [ ] 未读通知/未读私信非 0 时红色显示，为 0 时常规颜色；不显示最新提醒/回复话题
- [ ] 个人点数与今日点数与论坛排行榜一致；缺失或请求失败显示 `--`；未登录/失效保留左右结构（左侧 `--`，右侧引导）且不显示旧数据
- [ ] 采集器停止/恢复后的离线与自动恢复
- [ ] Token 错误提示
- [ ] 快照过期提示与旧公开数据保留
- [ ] 登录态失效后个人区域隐藏旧数据并提示重新登录
- [ ] HOME 退出后重新打开无残留定时器/回调
- [ ] 断网 5 分钟后恢复（M1 验收）
- [ ] 设备部署引导：启用局域网并生成 Token → 重启采集器生效；输入设备地址检测；推送应用与配置；已有 `config.json` 时出现覆盖/保留确认；设备重启打开应用后显示最近拉取时间与次数；开机自启开关生效

## 发布检查清单

### 采集器

- [ ] v1 仅发布 Windows 版本；未验证的 macOS/Linux 不宣称支持
- [ ] 版本号、变更记录、配置示例同步更新
- [ ] 无真实 Token/Cookie 进入安装包或仓库
- [ ] 默认监听 `127.0.0.1`；局域网模式需要显式开启
- [ ] 安装包在干净 Windows 环境可启动并按文档完成登录/配置
- [ ] 引导安装程序在干净 Windows 环境完成“安装 → 连接设备 → 推送应用与配置 → 重启设备并启动应用 → 启动采集器”全流程，失败路径有明确提示
- [ ] 登录态、个人数据与消息提醒验收通过
- [ ] 活动统计只来自论坛公开接口，配置与代码中无第三方看板请求
- [ ] 已知 S1/S2 缺陷全部关闭
- [ ] 文档收尾检查清单全部通过

### HoloCubic 应用

- [ ] `app.info` 的 `entry`、`icon`、资源路径均为包内相对路径
- [ ] 包根目录包含 `info.html` 与原始 `main.png`，`icon = main.png`
- [ ] 多语言名称/描述/界面无缺字或截断，未知语言有回退
- [ ] 真机 HOME 退出与重新打开正常
- [ ] 单屏布局、配置校验与回退正常；个人点数与非 0 未读红色展示正常
- [ ] 经 Windows 引导安装程序推送并重启设备后可正常打开应用并拉取快照
- [ ] `info.html` 写明配置方法、按键、退出方式、数据来源（forum.trae.cn）
- [ ] 换一个安装目录名启动仍可加载模块、图片和配置

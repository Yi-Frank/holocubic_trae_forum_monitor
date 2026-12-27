# 开发指南

> 状态：草案（待评审）  
> 更新日期：2026-12-27

## 当前仓库状态

仓库处于规划阶段，仅包含文档与 `.gitignore`，尚未创建 `collector` 和 `holocubic-app` 代码。本文中的构建命令是脚手架建立后的目标命令，执行前先确认对应目录与脚本已存在。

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
│   │   └── src/
│   │       ├── main.rs
│   │       ├── config.rs
│   │       ├── auth.rs
│   │       ├── sources/
│   │       ├── normalize.rs
│   │       ├── store.rs
│   │       ├── scheduler.rs
│   │       └── api.rs
│   ├── config.example.toml       # 配置示例（可提交）
│   └── config.toml                # 本机配置（忽略，不提交）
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

### 采集器配置

运行时配置位于操作系统应用数据目录，仓库只提交 `collector/config.example.toml`。示例：

```toml
# 默认只监听本机；需要 HoloCubic 访问时再开启局域网模式
bind = "127.0.0.1"
port = 17890
lan_enabled = false

# 开启 lan_enabled 后必须设置；至少 32 字节随机值
device_token = ""

# 采集周期（秒）
forum_public_sec = 60
forum_private_sec = 60
activity_board_sec = 1800

# 可选：关闭活动看板来源
activity_board_enabled = true
activity_board_url = "https://traedemo.lfzy.top/activity-board/assets/js/data.js"
```

- 不要提交真实 `config.toml`、Token、Cookie 或数据库。
- 开启局域网模式时，将 `bind` 改为 `0.0.0.0`（或具体网卡地址）、`lan_enabled = true`，并生成随机 Token。
- Windows 防火墙首次监听局域网端口时会提示，只允许可信私有网络。

### HoloCubic 配置

将 `holocubic-app/package/config.example.json` 复制为 `/sd/apps/trae_monitor/config.json` 并填写：

```json
{
  "base_url": "http://192.168.1.10:17890",
  "device_token": "<与采集器一致的 Token>",
  "refresh_sec": 60,
  "stale_after_sec": 180
}
```

## 常用命令（脚手架完成后）

以下命令在仓库根目录的 pwsh 中执行：

```pwsh
# Rust 检查与测试
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 采集器前端与管理界面
pnpm --dir collector install
pnpm --dir collector dev
pnpm --dir collector tauri dev
pnpm --dir collector tauri build

# 设备端部署（脚本落地后）
./scripts/deploy-holocubic.ps1 -DeviceIp 192.168.1.50 -Package ./holocubic-app/package

# 本地接口冒烟测试
curl.exe -H "X-Device-Token: <token>" http://127.0.0.1:17890/api/v1/snapshot
```

约定：

- pwsh 脚本直接使用 `./scripts/xxx.ps1 -参数` 调用，不套旧版 `powershell -ExecutionPolicy Bypass -File`。
- 若 Tauri 脚手架使用不同包管理器或目录名，以脚手架结果为准并同步更新本文。
- 部署脚本必须支持只上传 `package/` 内文件，并默认跳过本机 `config.json`，避免覆盖设备配置；首次部署时可显式初始化配置。

## 开发约定

### Rust

- 使用 `rustfmt` 与 `clippy -D warnings` 作为提交前门禁。
- 异步运行时使用 Tokio；网络请求使用 `reqwest`；HTTP 服务使用 `axum`；SQLite 使用 `rusqlite`（bundled）。
- 错误使用明确的错误类型（`thiserror`），在边界处转换为用户可读信息；不把 `unwrap()` 用于网络、文件、解析等可失败路径。
- 日志使用 `tracing`；禁止记录 Cookie、Token、Authorization、完整响应体。
- 解析器只依赖固定 JSON 结构，对缺失字段容错；新增字段先加测试夹具。
- Tauri 命令保持异步；Cookie 读取不在同步命令或事件回调中执行。
- 管理界面与登录窗口使用不同的窗口标签和权限配置；远程页面不开放 Tauri IPC。

### TypeScript / 前端

- 严格模式；只负责状态展示、配置和登录入口，不承载采集逻辑。
- 不直接请求论坛跨域接口；所有论坛访问由 Rust 侧完成。
- 不把 Token 写入 `localStorage`；配置通过 Tauri 命令读写。

### Lua（HoloCubic）

- 不污染全局命名空间；模块用局部表组织。
- 使用 `app.current().entry` 推导安装目录；资源使用包内相对路径，LVGL 路径按官方规则把 `/sd/` 映射为 `S:/`。
- 网络请求异步执行，同一时刻最多一个在途请求；回调先检查退出标志。
- 退出时注销定时器、调用 `key.off()`；真机验证 HOME 退出后重新打开无残留回调。
- JSON 解析用 `pcall` 包裹；字段缺失时使用默认值，不直接索引可能为 `nil` 的嵌套表。
- 列表与标题在渲染前截断，避免超出 320×240 布局。
- 不在设备端保存论坛账号、密码或 Cookie。

### 文档与提交

- 提交信息使用 Conventional Commits，例如 `docs: add feasibility analysis`、`feat(collector): add snapshot endpoint`、`fix(holocubic): handle stale snapshot`。
- 分支建议：`feat/...`、`fix/...`、`docs/...`；直接提交到 `main` 前确保检查通过。
- 影响范围、接口或部署方式的变更，同时更新 [项目计划](02-plan.md)、[系统设计](03-design.md) 和 [项目记录](05-records.md)。
- 缺陷登记到 [缺陷管理](06-defects.md)，修复提交关联缺陷编号。

## 调试方法

### 采集器

- 查看日志中的应用数据目录、配置路径与数据库路径。
- 用 `curl.exe` 验证接口：

```pwsh
curl.exe -i http://127.0.0.1:17890/api/v1/health
curl.exe -i -H "X-Device-Token: <token>" http://127.0.0.1:17890/api/v1/snapshot
```

- 模拟来源失败：临时断网、修改错误 URL、返回非法 JSON 的 mock 服务；确认设备仍拿到旧快照且 `health.stale=true`。
- 登录态调试：先在 Tauri 登录窗口确认页面已登录，再检查 Rust 侧认证状态；不要打印 Cookie 原文。

### HoloCubic

- 设备联网后，在 Settings 应用或通过 `wifi.sta.getip()` 确认 IP。
- 使用设备 DevTools（`http://<设备IP>/devtools/`，以设备实际开启情况为准）查看文件、上传应用包和运行调试脚本。
- 应用部署路径：`/sd/apps/trae_monitor/`；上传后在 Launcher 中重新扫描应用。
- 常见排查顺序：
  1. 设备能否 ping/访问采集器端口；
  2. `config.json` 是否存在、Token 是否一致；
  3. 采集器是否开启局域网模式并监听正确网卡；
  4. 快照是否超过大小预算或字段不符合契约；
  5. 按 HOME 退出再进入，确认定时器和请求回调已重置。

## 测试要求

提交前至少执行：

```pwsh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

测试数据放在各模块的 `fixtures/` 或 `tests/fixtures/`，必须脱敏：

- 论坛公开接口固定样本（可包含公开话题与统计）；
- 活动看板 `data.js` 的最小裁剪样本；
- 不包含真实 Cookie、Token、手机号、邮箱或私信内容。

真机回归清单（每次涉及设备端或接口契约的变更执行）：

- [ ] 首次启动、未配置引导、配置正确后恢复
- [ ] 正常刷新与三页切换、列表滚动
- [ ] 采集器停止/恢复后的离线与自动恢复
- [ ] Token 错误提示
- [ ] 快照过期提示与旧数据保留
- [ ] HOME 退出后重新打开无残留定时器/回调
- [ ] 登录态失效后的个人页提示（M2）
- [ ] 断网 5 分钟后恢复（M1 验收）

## 发布检查清单

### 采集器

- [ ] 版本号、变更记录、配置示例同步更新
- [ ] 无真实 Token/Cookie 进入安装包或仓库
- [ ] 默认监听 `127.0.0.1`；局域网模式需要显式开启
- [ ] 安装包在干净环境可启动并按文档完成登录/配置
- [ ] 已知 S1/S2 缺陷全部关闭

### HoloCubic 应用

- [ ] `app.info` 的 `entry`、`icon`、资源路径均为包内相对路径
- [ ] 包根目录包含 `info.html` 与原始 `main.png`，`icon = main.png`
- [ ] 多语言名称/描述/界面无缺字或截断，未知语言有回退
- [ ] 真机 HOME 退出与重新打开正常
- [ ] `info.html` 写明配置方法、按键、退出方式、数据来源与第三方活动看板署名
- [ ] 换一个安装目录名启动仍可加载模块、图片和配置

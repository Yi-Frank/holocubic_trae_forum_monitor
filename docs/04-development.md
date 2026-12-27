# 开发指南

> 状态：已确认（范围）；布局与活动规则细节待评审  
> 更新日期：2026-12-27

## 当前仓库状态

- M0-A 登录态验证原型已创建在 `collector/`（Tauri 2 + Rust + Vite/TypeScript），运行说明见 [collector/README.md](../collector/README.md)。
- `holocubic-app/` 尚未创建，将在 M0-B 设备拉取验证阶段建立。
- 构建、测试与运行命令以当前已落地目录为准；未创建的脚本与目录在命令中标注为“脚手架后生效”。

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
│   │   └── src/
│   │       ├── main.rs
│   │       ├── config.rs
│   │       ├── auth.rs
│   │       ├── sources/           # forum_public / forum_private
│   │       ├── activities.rs      # 活动候选、分类、状态、统计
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

# 活动候选发现规则（仅访问论坛公开接口，不访问第三方看板）
activity_scan_sec = 1800
activity_categories = [29, 44, 4]
activity_keywords = ["活动", "大赛", "挑战赛", "创作赛", "训练营", "有奖", "福利", "征集", "嘉年华"]
activity_max_topics = 100
```

- 不要提交真实 `config.toml`、Token、Cookie 或数据库。
- 开启局域网模式时，将 `bind` 改为 `0.0.0.0`（或具体网卡地址）、`lan_enabled = true`，并生成随机 Token。
- Windows 防火墙首次监听局域网端口时会提示，只允许可信私有网络。
- 配置中不得出现第三方活动看板的地址或数据源开关；活动统计只来自论坛公开接口。

### HoloCubic 配置

将 `holocubic-app/package/config.example.json` 复制为 `/sd/apps/trae_monitor/config.json` 并填写：

```json
{
  "base_url": "http://192.168.1.10:17890",
  "device_token": "<与采集器一致的 Token>",
  "refresh_sec": 60,
  "stale_after_sec": 180,
  "display": {
    "mode": "single_screen_cycle",
    "rotation_sec": 8,
    "sections": ["overview", "activities", "personal_alerts"]
  }
}
```

- v1 只实现 `display.mode = "single_screen_cycle"`：在 320×240 单屏内动态展示总览、活动、个人提醒。
- `display` 的具体字段名、默认值、轮播顺序与按键交互以布局评审结果为准；评审后同步更新本示例和 [系统设计](03-design.md)。
- 未知 `display.mode` 回退到默认单屏布局并提示配置错误。

## 常用命令

以下命令在仓库根目录的 pwsh 中执行（HoloCubic 应用与部署脚本尚未创建，相关命令落地后再生效）：

```pwsh
# 采集器 Rust 检查与测试（仓库根目录没有 Cargo.toml，使用 manifest-path）
cargo fmt --manifest-path collector/src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path collector/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path collector/src-tauri/Cargo.toml

# 采集器前端与管理界面
pnpm --dir collector install
pnpm --dir collector dev
pnpm --dir collector tauri dev

# 打包（M3 阶段完善）
# 直接生成可运行 exe，不生成安装包
pnpm --dir collector tauri build --debug --no-bundle
# 生成 Windows 安装包（M3 确定最终 target 后使用）
pnpm --dir collector tauri build --bundles nsis

# 设备端部署（脚本落地后）
./scripts/deploy-holocubic.ps1 -DeviceIp 192.168.1.50 -Package ./holocubic-app/package

# 本地接口冒烟测试（M1 本地 API 落地后）
curl.exe -H "X-Device-Token: <token>" http://127.0.0.1:17890/api/v1/snapshot
```

约定：

- pwsh 脚本直接使用 `./scripts/xxx.ps1 -参数` 调用，不套旧版 `powershell -ExecutionPolicy Bypass -File`。
- 若 Tauri 脚手架使用不同包管理器或目录名，以脚手架结果为准并同步更新本文。
- 部署脚本必须支持只上传 `package/` 内文件，并默认跳过本机 `config.json`，避免覆盖设备配置；首次部署时可显式初始化配置。

### 打包与托盘（M3 待实现）

- 当前 M0-A 原型只保证 `pnpm --dir collector tauri dev` 可运行；`tauri.conf.json` 的 `bundle.targets` 仍为 `"all"`，尚未启用托盘。
- 托盘图标需要给 `tauri` crate 启用 `tray-icon` feature，并在 Rust `setup` 中创建 `TrayIconBuilder`、菜单与关闭到托盘逻辑；不要只在前端或配置文件里“声明”托盘。
- 打包后验证 exe 图标、安装包图标、托盘图标来自同一套 `src-tauri/icons/` 资源；HoloCubic 的 `main.png` 单独维护。
- 托盘“退出”必须真正停止调度器、本地 HTTP 服务并释放 WebView；关闭主窗口默认只隐藏到托盘，行为见 [系统设计](03-design.md#打包与托盘m3)。
- M0-A 的 `app.security.csp` 为 `null`，仅用于开发调试；M3 发布前按设计文档加固。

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
- 展示布局由 `display` 配置驱动；v1 只实现 `single_screen_cycle`，不在页面逻辑中写死多页切换。
- 网络请求异步执行，同一时刻最多一个在途请求；回调先检查退出标志。
- 退出时注销所有定时器（轮询与轮播）、调用 `key.off()`；真机验证 HOME 退出后重新打开无残留回调。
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

### HoloCubic

- 设备联网后，在 Settings 应用或通过 `wifi.sta.getip()` 确认 IP。
- 使用设备 DevTools（`http://<设备IP>/devtools/`，以设备实际开启情况为准）查看文件、上传应用包和运行调试脚本。
- 应用部署路径：`/sd/apps/trae_monitor/`；上传后在 Launcher 中重新扫描应用。
- 常见排查顺序：
  1. 设备能否 ping/访问采集器端口；
  2. `config.json` 是否存在、Token 是否一致、`display` 是否合法；
  3. 采集器是否开启局域网模式并监听正确网卡；
  4. 快照是否超过大小预算或字段不符合契约；
  5. 按 HOME 退出再进入，确认轮询/轮播定时器和请求回调已重置。

## 测试要求

任务完成前至少执行：

```pwsh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

测试数据放在各模块的 `fixtures/` 或 `tests/fixtures/`，必须脱敏：

- 论坛公开接口固定样本（话题、统计、分类、活动候选分类）；
- 论坛登录态接口固定样本（会话、通知；去除真实用户隐私内容）；
- 活动规则样本（用论坛字段构造，覆盖结束关键词、日期区间、缺失日期、跨月、置顶、去重）；
- 不包含真实 Cookie、Token、手机号、邮箱、私信内容或第三方看板数据文件。

真机回归清单（每次涉及设备端或接口契约的变更执行）：

- [ ] 首次启动、未配置引导、配置正确后恢复
- [ ] 单屏动态展示正常，总览/活动/个人提醒按配置轮播
- [ ] 提醒优先级与状态栏提醒标记符合布局评审结论
- [ ] 采集器停止/恢复后的离线与自动恢复
- [ ] Token 错误提示
- [ ] 快照过期提示与旧公开数据保留
- [ ] 登录态失效后个人提醒区域隐藏旧数据并提示重新登录
- [ ] HOME 退出后重新打开无残留定时器/回调
- [ ] 断网 5 分钟后恢复（M1 验收）

## 发布检查清单

### 采集器

- [ ] v1 仅发布 Windows 版本；未验证的 macOS/Linux 不宣称支持
- [ ] 版本号、变更记录、配置示例同步更新
- [ ] 无真实 Token/Cookie 进入安装包或仓库
- [ ] 默认监听 `127.0.0.1`；局域网模式需要显式开启
- [ ] 安装包在干净 Windows 环境可启动并按文档完成登录/配置
- [ ] 登录态、个人数据与消息提醒验收通过
- [ ] 活动统计只来自论坛公开接口，配置与代码中无第三方看板请求
- [ ] 已知 S1/S2 缺陷全部关闭
- [ ] 文档收尾检查清单全部通过

### HoloCubic 应用

- [ ] `app.info` 的 `entry`、`icon`、资源路径均为包内相对路径
- [ ] 包根目录包含 `info.html` 与原始 `main.png`，`icon = main.png`
- [ ] 多语言名称/描述/界面无缺字或截断，未知语言有回退
- [ ] 真机 HOME 退出与重新打开正常
- [ ] 单屏动态展示、配置校验与回退正常
- [ ] `info.html` 写明配置方法、按键、退出方式、数据来源（forum.trae.cn）
- [ ] 换一个安装目录名启动仍可加载模块、图片和配置

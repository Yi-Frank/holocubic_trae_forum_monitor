# 系统设计

> 状态：草案（待评审）  
> 更新日期：2026-12-27

## 设计目标与原则

1. **本地优先**：采集、登录态和数据缓存都在用户本机完成，不引入云端中转。
2. **只读**：采集器只读取社区数据，不执行发帖、回复、点赞等写操作。
3. **设备轻量**：HoloCubic 只负责拉取一个小型快照并渲染，不解析论坛原始响应。
4. **优雅降级**：任一数据源失败时保留最后一次成功快照，并明确标记过期；登录失效不影响公开数据。
5. **最小权限**：登录窗口只用于登录，不向远程页面暴露 Tauri 特权接口；局域网接口默认关闭并需要 Token。
6. **契约稳定**：设备端依赖带版本号的快照契约，字段变更遵循兼容规则。

## 系统架构

```text
+--------------------------- 用户本机 ---------------------------+
|                                                                |
|  +---------------------- collector (Tauri 2) ----------------+  |
|  |                                                           |  |
|  |  管理界面 (Vite + TS)      登录窗口 (系统 WebView)          |  |
|  |  - 状态/配置/登录入口       - forum.trae.cn 登录与 SSO      |  |
|  |           |                        |                      |  |
|  |           v                        v                      |  |
|  |  +---------------- Rust Core ---------------------------+  |  |
|  |  | config | scheduler | auth/session | sources | store |  |  |
|  |  | normalize | health | local HTTP API (axum)           |  |  |
|  |  +------------------------------------------------------+  |  |
|  +-------------------------------+---------------------------+  |
|                                  |                              |
|                       SQLite 快照 / 配置                       |
+----------------------------------|-----------------------------+
                                   | 局域网 HTTP（只读 + Token）
                                   v
+------------------------- HoloCubic 设备 -----------------------+
|  trae_monitor (Lua + LVGL, 320x240)                            |
|  config.json -> HTTP client -> state cache -> 总览/活动/个人页   |
+----------------------------------------------------------------+

外部数据源：
- https://forum.trae.cn/*.json          （公开接口 + 登录态接口）
- https://traedemo.lfzy.top/activity-board/assets/js/data.js（可选）
```

## 组件职责

### 1. 采集器外壳（Tauri 2）

| 部分 | 职责 |
| --- | --- |
| 管理界面 | 展示采集器状态、各数据源健康状态、上次成功时间；配置监听地址/端口、设备 Token、刷新间隔；提供“登录社区”“重新登录”“立即刷新”入口 |
| 登录窗口 | 加载 `https://forum.trae.cn/`，由用户手动完成登录/SSO/验证码；不注入账号密码 |
| 托盘与生命周期 | 关闭窗口后后台运行、单实例、退出时停止调度器与 HTTP 服务（M3） |
| 权限边界 | 管理界面可调用 Tauri 命令；远程登录窗口不授予 Tauri IPC 权限，仅由 Rust 侧读取其 Cookie |

管理界面建议使用 Vite + TypeScript 的轻量实现，不引入重型前端框架。

### 2. 采集器核心（Rust）

按单一职责拆分模块：

| 模块 | 职责 | 输入/输出 |
| --- | --- | --- |
| `config` | 读取并校验运行时配置 | 配置目录中的 `config.toml` |
| `auth` | 管理登录状态，读取 WebView Cookie，生成 HTTP 客户端会话 | 登录窗口 → `AuthState` + 带 Cookie 的客户端 |
| `sources::forum_public` | 拉取并解析论坛公开接口 | HTTP JSON → 领域结构 |
| `sources::forum_private` | 拉取登录态接口 | 带会话的 HTTP JSON → 领域结构 |
| `sources::activity_board` | 拉取并解析活动看板静态快照 | JS 文本 → 活动结构 |
| `normalize` | 合并来源、截断文本、生成快照 | 领域结构 → `Snapshot` |
| `store` | SQLite 读写、快照保留策略、启动恢复 | `Snapshot` ↔ SQLite |
| `scheduler` | 定时任务、单飞、退避、健康状态 | 触发采集并更新缓存 |
| `api` | 本地只读 HTTP API、Token 校验、错误响应 | `Snapshot` → JSON 响应 |
| `health` | 汇总来源状态与错误信息 | 内存状态 + SQLite 状态 |

### 3. HoloCubic 应用（Lua + LVGL）

| 模块（Lua 文件，按实现拆分） | 职责 |
| --- | --- |
| 入口与生命周期 | 加载配置、初始化界面、注册按键与定时器、退出清理 |
| 配置 | 读取 `/sd/apps/trae_monitor/config.json`，校验并给出默认值 |
| API 客户端 | 携带 Token 请求快照，处理超时、非法 JSON、HTTP 错误 |
| 状态缓存 | 保存最近一次成功快照、上次成功时间、当前页与滚动位置 |
| 页面渲染 | 总览页、活动页、个人页；统一状态栏与错误/空状态 |
| 输入处理 | LEFT/RIGHT 切页，UP/DOWN 滚动，HOME 退出 |

## 数据流

### 公开数据（M1）

```text
scheduler 定时触发
  -> forum_public 请求 /about.json、/latest.json、/top.json、/categories.json
  -> activity_board 请求 data.js（可选）
  -> normalize 合并、截断、生成 Snapshot
  -> store 写入 SQLite，并更新内存中的最新快照
  -> HoloCubic 定时 GET /api/v1/snapshot
  -> Lua 解析并渲染；失败时保留旧快照并显示过期状态
```

### 登录态数据（M2）

```text
用户点击“登录社区”
  -> Tauri 打开登录窗口加载 forum.trae.cn
  -> 用户手动完成登录
  -> Rust 异步读取该窗口的 forum.trae.cn Cookie
  -> 用 Cookie 构造 reqwest 会话
  -> 请求 /session/current.json 验证登录态
  -> 成功后按较低频率拉取个人数据，合并进 Snapshot.personal
  -> 401/403 时标记 auth=expired，停止个人数据采集，公开数据继续
```

### 活动数据

- 活动看板快照是静态 JS 文本，采集器只解析 `DEFAULT_ACTIVITIES` 数组，不执行页面脚本。
- 解析失败或站点不可用时，保留上一次成功的活动数据，并在 `health.sources.activity_board` 标记错误。
- 活动状态以快照字段 `status` 为主，结合 `start` / `end` 日期做展示分组；分组规则写入解析器测试。

## 数据源与采集策略

| 来源 | 接口/文件 | 认证 | 建议周期 | 用途 |
| --- | --- | --- | --- | --- |
| 论坛统计 | `GET /about.json` | 无 | 300 秒 | 社区规模与活跃度 |
| 最新话题 | `GET /latest.json` | 无 | 60 秒 | 最新话题列表 |
| 热门话题 | `GET /top.json` | 无 | 300 秒 | 热门话题列表 |
| 分类 | `GET /categories.json` | 无 | 3600 秒 | 分类 ID → 名称映射 |
| 用户公开摘要 | `GET /u/{username}/summary.json` | 无 | 900 秒 | 个人公开统计（M2） |
| 当前会话 | `GET /session/current.json` | 会话 Cookie | 60 秒 | 登录状态、未读计数（M2，需验证） |
| 通知 | `GET /notifications.json` | 会话 Cookie | 60 秒 | 通知列表/未读数（M2，需验证） |
| 活动快照 | `GET /activity-board/assets/js/data.js` | 无 | 1800 秒 | 活动信息（可选） |

采集规则：

- 所有请求使用明确的项目 User-Agent，例如 `HoloCubicTraeMonitor/<version> (+local collector)`。
- 每个来源同一时刻最多一个在途请求（单飞）；失败后指数退避，初始 30 秒，上限 15 分钟。
- 收到 429 时优先遵守 `Retry-After`，不做并发重试。
- 解析器对缺失字段容错：单个话题/活动解析失败时跳过该条并计数，不使整个快照失败。
- 时间统一转换为 UTC ISO 8601 字符串；日期统一为 `YYYY-MM-DD`。

## 登录态设计

### 登录窗口

- 使用 Tauri 2 创建独立 `WebviewWindow`，加载 `https://forum.trae.cn/`。
- 用户手动完成登录，包括可能的 SSO 跳转、验证码或短信验证；采集器不读取、不保存账号密码。
- 登录窗口的远程页面不授予 Tauri IPC 权限；本地管理界面与登录窗口使用不同窗口标签和能力配置。
- 登录完成后由用户点击“我已完成登录”，或由 Rust 侧轮询检测登录态。

### Cookie 读取与复用

1. 通过 Tauri `WebviewWindow::cookies()` 异步读取登录窗口 Cookie；仅保留域名匹配 `forum.trae.cn` 的条目。
2. 将 Cookie 注入 `reqwest::cookie::Jar`，构造带会话的 HTTP 客户端；后续请求由 Rust 发出。
3. 不把 Cookie 序列化到配置文件、SQLite、日志或 HoloCubic 设备。
4. 启动时重新从系统 WebView 读取 Cookie；若系统 WebView 已持久化会话，则无需重复登录。
5. 任何登录态请求返回 401/403 时，将状态置为 `expired`，停止个人数据采集并提示重新登录；公开数据不受影响。
6. **个人数据只在内存中保存，不写入 SQLite 快照**。启动后、登录态尚未验证前，`personal.status` 为 `disabled` 且所有个人字段为 `null`。
7. 会话失效、用户退出或重新登录前，清空内存中的个人字段，不向设备返回旧的个人数据；临时采集失败但会话仍有效时，可保留上次个人值并标记 `personal.status="error"`。

### 平台注意事项（M0 必须验证）

- Windows 上不要在同步 Tauri 命令或事件处理器中调用 `cookies()`，避免 WebView2 死锁；应使用异步 Tauri 命令，必要时直接使用 WebView2 CookieManager。
- macOS WKWebView 与 Linux WebKitGTK 的 Cookie 可见性可能不同；若首发只做 Windows，代码保留平台适配层，但不在未验证平台宣称支持。
- 登录态字段（如 `/session/current.json` 的未读数）以 M0 实测为准；未验证字段在快照中保持 `null`。

### 认证状态机

```text
anonymous --打开登录窗口--> authenticating --验证成功--> authenticated
                                  |                          |
                                  | 失败/取消                | 401/403 或用户退出
                                  v                          v
                               anonymous <---------------- expired
```

## 本地 HTTP API 契约

### 监听与认证

- 默认配置：`bind = "127.0.0.1"`、`port = 17890`、`lan_enabled = false`。
- 开启 `lan_enabled` 后监听 `0.0.0.0:17890`，并强制要求 `device_token`。
- 设备请求携带请求头：`X-Device-Token: <token>`。
- Token 由采集器随机生成（至少 32 字节熵），保存在本机配置中；HoloCubic 的 `config.json` 保存同一 Token。
- 所有 `/api/v1/*` 接口在启用 Token 时校验请求头；比较使用常量时间比较。
- 仅支持 `GET`；其他方法返回 405。不启用 CORS 通配符。

### 接口

| 方法与路径 | 说明 | 成功响应 |
| --- | --- | --- |
| `GET /api/v1/health` | 采集器健康状态 | `200`，`{ "status": "ok" \| "degraded", "version": "...", "last_success_at": "..." }` |
| `GET /api/v1/snapshot` | 设备展示用完整快照 | `200`，见下方 JSON；从未成功采集过时返回 `503` |

响应头：`Content-Type: application/json; charset=utf-8`、`Cache-Control: no-store`。

错误响应格式：

```json
{
  "error": {
    "code": "unauthorized",
    "message": "missing or invalid device token"
  }
}
```

| HTTP 状态 | `code` | 场景 |
| --- | --- | --- |
| 401 | `unauthorized` | Token 缺失或错误 |
| 404 | `not_found` | 路径不存在 |
| 405 | `method_not_allowed` | 非 GET 请求 |
| 503 | `no_snapshot` | 尚无任何成功快照 |

### 快照 JSON 示例

以下数值为 2026-12-27 核对时的示例，仅用于说明结构；实际响应为动态数据。

```json
{
  "schema_version": 1,
  "generated_at": "2026-12-27T12:00:00Z",
  "community": {
    "stats": {
      "topics_count": 101978,
      "posts_count": 838976,
      "users_count": 168723,
      "active_users_last_day": 1410,
      "posts_last_day": 602
    },
    "latest_topics": [
      {
        "id": 616776,
        "title": "TRAE 2026 年终回顾「在一起又一年」社区嘉年华",
        "category": "福利活动",
        "replies": 19,
        "views": 1505,
        "likes": 1164,
        "created_at": "2026-12-23T03:51:31Z",
        "last_posted_at": "2026-12-27T11:14:06Z",
        "url": "https://forum.trae.cn/t/topic/616776"
      }
    ],
    "hot_topics": [
      {
        "id": 616776,
        "title": "TRAE 2026 年终回顾「在一起又一年」社区嘉年华",
        "category": "福利活动",
        "replies": 19,
        "views": 1505,
        "likes": 1164,
        "created_at": "2026-12-23T03:51:31Z",
        "last_posted_at": "2026-12-27T11:14:06Z",
        "url": "https://forum.trae.cn/t/topic/616776"
      }
    ]
  },
  "activities": {
    "live": [
      {
        "id": "trae-605402",
        "title": "TRAE × 抖音小游戏创作活动启动",
        "tag": "福利活动",
        "status": "live",
        "start": "2026-11-24",
        "end": "2026-12-20",
        "views": 10715,
        "posts": 252,
        "url": "https://forum.trae.cn/t/topic/605402"
      }
    ],
    "upcoming": [],
    "recent_past": []
  },
  "personal": {
    "status": "disabled",
    "username": null,
    "trust_level": null,
    "unread_notifications": null,
    "unread_private_messages": null,
    "likes_received": null,
    "likes_given": null,
    "post_count": null,
    "topic_count": null,
    "days_visited": null,
    "checked_at": null
  },
  "health": {
    "stale": false,
    "last_success_at": "2026-12-27T12:00:00Z",
    "sources": {
      "forum_public": "ok",
      "forum_private": "disabled",
      "activity_board": "ok"
    },
    "errors": []
  }
}
```

### 字段约束与兼容规则

- `schema_version`：整数；当前为 `1`。设备端遇到不支持的版本时显示“需要更新采集器/应用”，不尝试猜测字段。
- 时间字段：UTC ISO 8601；日期字段：`YYYY-MM-DD`；无法取得时用 `null`，不用空字符串伪装数据。
- 文本截断：话题/活动标题最多 60 个字符，超出截断并追加 `…`；不返回 HTML、摘要正文或用户头像。
- 列表上限：`latest_topics`、`hot_topics` 各最多 8 条；`activities.live`、`upcoming`、`recent_past` 各最多 5 条。
- 负载预算：目标 ≤ 12 KB，硬上限 16 KB（UTF-8 编码后的响应体）；超限时在归一化阶段截断并记录警告。
- 兼容变更：允许新增可选字段、枚举新增值；删除字段、修改类型或语义必须提升 `schema_version`。
- 数据缺失：`stats` 或列表在来源失败时保留旧值；若从未成功过，则对应字段为 `null` 或空数组，`health.stale=true`。
- `health.sources` 取值：`ok`、`degraded`、`error`、`disabled`；`errors` 最多 3 条，必须脱敏，不包含 Cookie、Token 或完整 URL 查询串。
- `personal.status` 取值：`disabled`（未登录或未启用）、`ok`、`expired`（曾登录但会话失效）、`error`（临时采集失败）。设备端按该字段决定个人页展示，不依赖 `null` 推断登录状态；`disabled`/`expired` 时个人字段必须为 `null`。

## 存储设计

### 位置

- 运行时配置、SQLite 数据库、日志位于操作系统应用数据目录（由 Tauri 应用标识决定），不放在仓库目录。
- 仓库只提供 `collector/config.example.toml` 示例；`collector/config.toml` 被忽略。
- HoloCubic 设备配置位于 `/sd/apps/trae_monitor/config.json`，仓库提供 `config.example.json`，实际配置不提交。

### SQLite（`rusqlite`，bundled）

MVP 表结构：

```sql
CREATE TABLE IF NOT EXISTS snapshots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  created_at TEXT NOT NULL,
  payload_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS source_state (
  source TEXT PRIMARY KEY,
  last_success_at TEXT,
  last_attempt_at TEXT,
  last_status TEXT NOT NULL,
  last_error TEXT
);
```

- 每次成功生成**公开部分**快照后写入 `snapshots`，同时更新内存中的最新快照；`personal` 部分不写入 SQLite。
- 启动时从 `snapshots` 读取最新一条恢复公开数据，并将 `personal.status` 置为 `disabled`；没有记录时 API 返回 503。
- 保留策略：保留最近 7 天且最多 500 条；启动和定时清理旧记录。
- `source_state` 用于重启后恢复健康状态；`last_error` 必须脱敏并限制长度。
- 趋势历史（M3）再新增 `metric_samples` 表，不在 MVP 预先实现。

## HoloCubic 应用设计

### 包结构

```text
holocubic-app/package/
├── app.info              # 应用元数据与多语言名称
├── main.lua              # 入口与生命周期
├── main.png              # 图标
├── info.html             # 介绍页：配置、按键、退出说明、来源说明
├── config.example.json   # 配置示例（不直接作为设备配置）
└── ...                   # 按需拆分的 Lua 模块与资源
```

设备部署路径：`/sd/apps/trae_monitor/`。应用入口通过 `app.current().entry` 推导安装目录，资源使用包内相对路径；LVGL 资源路径按官方约定将 `/sd/` 映射为 `S:/`。

### 设备配置

`/sd/apps/trae_monitor/config.json`：

```json
{
  "base_url": "http://192.168.1.10:17890",
  "device_token": "replace-with-collector-token",
  "refresh_sec": 60,
  "stale_after_sec": 180
}
```

- 缺少配置或字段非法时显示“未配置”引导页，说明将 `config.example.json` 复制为 `config.json` 并填写采集器地址与 Token。
- `refresh_sec` 最小 15 秒，默认 60 秒；`stale_after_sec` 默认 180 秒。
- Token 保存在 SD 卡上，属于物理可读的局域网共享密钥；只用于只读接口，可随时在采集器重新生成。

### 页面与信息架构

屏幕 320×240，三页横向切换：

| 页面 | 内容 | 说明 |
| --- | --- | --- |
| 总览 | 社区统计（主题数、帖子数、日活跃）、最新话题列表 | 首屏；话题单行截断，显示分类与回复数 |
| 活动 | 进行中、即将开始、近期往期 | 每项显示状态标签、标题、日期范围、热度；按状态分组后滚动 |
| 个人 | 用户名、信任等级、未读通知、未读私信、获赞/发帖等 | 未登录时显示引导文案，不显示 `null` 占位数据 |

公共布局：

- 顶部状态栏：应用名、当前页指示、连接状态点（正常/过期/离线）、数据生成时间。
- 底部提示栏：`◀ ▶ 切页  ▲ ▼ 滚动  HOME 退出`。
- 列表滚动：当前页维护 `scroll_offset`，不重绘整页；数据更新后若索引越界则回退。
- 空状态：来源无数据时显示“暂无数据”，不显示空白页面。

### 视觉规范

- 背景 `#0B0F14`，卡片 `#111820`，分隔线 `#1F2A37`。
- 主文字 `#E6EDF3`，次文字 `#8B98A8`。
- 强调色 `#22C55E`（正常/进行中），信息色 `#38BDF8`，警告色 `#F59E0B`（过期），错误色 `#EF4444`（离线/认证失效）。
- 8px 网格；字号 12（辅助）、14（正文）、20（标题）、28（关键数字）；圆角 6–8px。
- 状态不能只靠颜色表达：同时使用文字（如“已过期”“离线”）和颜色点。
- 应用图标与 `info.html` 使用同一套配色，`info.html` 内嵌 Base64 图标。

### 按键与生命周期

- `key.on(key.LEFT / key.RIGHT, ...)`：`key.SHORT` 切页，循环切换。
- `key.on(key.UP / key.DOWN, ...)`：`key.SHORT` 滚动一行；`key.LONG_REPEAT` 连续滚动。
- `key.on(key.HOME, ...)`：`key.SHORT` 调用 `app.exit()`；系统 HOME 退出路径同时生效。
- 定时器：`tmr.create()` 创建轮询定时器；回调中检查 `app.exiting()` 和运行标志，退出后忽略迟到响应。
- 退出清理：停止并注销定时器、调用 `key.off()`、将运行标志置为 `false`。
- 网络请求：同一时刻只允许一个在途请求；超时 5 秒；失败后退避（60 → 120 → 300 秒），成功后恢复 `refresh_sec`。
- 不使用阻塞式同步请求，避免卡住 LVGL 主循环。

### 状态与降级

| 状态 | 触发 | 界面表现 |
| --- | --- | --- |
| 未配置 | 配置缺失/非法 | 引导页，HOME 可退出 |
| 首次加载 | 启动后尚无快照 | “正在连接采集器…” |
| 正常 | 快照成功且未过期 | 正常数据 + 绿色状态点 |
| 过期 | 请求失败，但已有旧快照；或 `generated_at` 超过 `stale_after_sec` | 显示旧数据 + 黄色“已过期” + 上次成功时间 |
| 认证失效 | `personal.status="expired"` | 公开页正常；个人页提示在电脑端重新登录 |
| 协议不兼容 | `schema_version` 非 1 | 提示更新采集器或应用 |
| 离线 | 多次失败且从未成功 | “无法连接采集器” + 检查地址/Token 提示 |

## 安全与隐私

- 论坛 Cookie 只存在于系统 WebView 和 Rust 进程内存；不写入日志、SQLite、配置文件或设备。
- 日志对 `Cookie`、`Authorization`、`X-Device-Token`、查询参数和响应体中的敏感字段做脱敏。
- 登录窗口加载远程页面时不开放 Tauri IPC 权限；管理界面的能力配置只作用于本地页面。
- 本地 API 默认仅监听 `127.0.0.1`；开启局域网时强制 Token，且只提供只读接口。
- 局域网 HTTP 为明文传输，Token 可被同网段嗅探；仅建议在可信家庭/办公局域网使用，不暴露到公网。
- 不实现任何绕过验证码、风控、限流或访问控制的行为。
- 活动看板数据标注来源链接；上线前确认其使用条款和可接受的使用方式。

## 失败模式与降级

| 失败 | 采集器行为 | 设备行为 |
| --- | --- | --- |
| 论坛公开接口超时/5xx | 退避重试；保留旧快照；`health.sources` 标错 | 继续显示旧快照，过期后标“已过期” |
| 论坛返回非法 JSON | 记录脱敏错误；不覆盖旧快照 | 同上 |
| 登录态 401/403 | 停止个人采集，标记 `expired`，公开数据继续 | 个人页提示重新登录，公开页正常 |
| 活动看板不可用 | 保留旧活动或清空为不可用状态，不影响社区数据 | 活动页显示上次数据或“暂无数据” |
| 采集器未启动 | 无服务 | 显示离线；退避重试；保留旧数据（若本次运行已拉取过） |
| Token 错误 | 返回 401 | 提示检查 Token |
| 快照过大 | 归一化阶段截断并记录警告 | 正常解析；若仍超限则视为解析失败并保留旧数据 |
| 设备退出应用 | 无感知 | 清理定时器/按键/回调；重新打开正常初始化 |

## 测试策略

- **Rust 单元测试**：来源解析器（固定 JSON 样本）、文本截断、活动分组、快照序列化与大小预算、Token 校验、退避计算、保留策略。
- **Rust 集成测试**：用本地 mock HTTP 服务模拟论坛与活动看板；测试调度、失败降级、`/api/v1/snapshot` 契约和 503/401 响应。CI 不访问真实论坛。
- **契约测试**：将快照 JSON 示例作为 schema 校验样本；设备端解析字段与示例保持一致。
- **真机回归清单**：首次配置、正常刷新、服务端停止/恢复、Token 错误、配置缺失、HOME 退出与重开、断网 5 分钟后恢复、登录失效（M2）。
- **静态检查**：`cargo fmt --check`、`cargo clippy -- -D warnings`、前端类型检查与构建。
- **登录态验证**：M0 手动验证矩阵，记录到 [项目记录](05-records.md)；不把真实 Cookie 放入测试夹具。

## 扩展点

- 新数据源：实现来源解析器并合并进 `Snapshot`，不改变设备端协议。
- 历史趋势：M3 增加 `metric_samples` 与趋势页，设备端按 `schema_version` 兼容新增字段。
- 多设备配置：同一局域网内不同 HoloCubic 可共用同一 Token；如需隔离，再引入多 Token（不在 MVP）。
- 平台扩展：`auth` 模块按平台适配 Cookie 读取，核心采集与设备端不受影响。

## 待确认设计项

1. 管理界面是否需要中文/英文双语；MVP 默认中文。
2. 活动分组是严格按快照 `status`，还是按当前日期重新计算；MVP 先按快照 `status`，并在测试中固定规则。
3. 个人页在未登录时是否仍展示公开用户摘要；MVP 不展示，仅显示登录引导。
4. 是否允许手动刷新按键；MVP 仅自动刷新，避免与现有按键语义冲突。

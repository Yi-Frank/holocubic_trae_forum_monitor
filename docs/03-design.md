# 系统设计

> 状态：已确认（首版范围）；M1/M2 已完成，M3 未开始  
> 更新日期：2026-12-28

## 设计目标与原则

1. **本地优先**：采集、登录态、活动统计和数据缓存都在用户本机完成，不引入云端中转。
2. **只读**：采集器只读取社区数据，不执行发帖、回复、点赞等写操作。
3. **设备轻量**：HoloCubic 只负责拉取一个小型快照并按配置展示，不解析论坛原始响应。
4. **优雅降级**：公开数据失败时保留最后一次成功快照并标记过期；登录失效时清空个人数据，但不影响公开数据和活动统计。
5. **最小权限**：登录窗口只用于登录，不向远程页面暴露 Tauri 特权接口；局域网接口默认关闭并需要 Token。
6. **契约稳定**：设备端依赖带版本号的快照契约，字段变更遵循兼容规则。
7. **展示可配置**：HoloCubic 的布局由配置驱动；v1 首版先固定单屏布局，展示配置项在 M3 为默认布局增加，不做整页替换/多布局切换。
8. **统计透明**：活动识别与统计规则可解释、可配置、可测试，不读取第三方活动看板数据。

## 系统架构

```text
+--------------------------- 用户本机（Windows） ---------------------------+
|                                                                          |
|  +-------------------------- collector (Tauri 2) ---------------------+  |
|  |                                                                   |  |
|  |  管理界面 (Vite + TS)          登录窗口 (系统 WebView)              |  |
|  |  - 状态/配置/登录入口           - forum.trae.cn 登录与 SSO          |  |
|  |           |                            |                          |  |
|  |           v                            v                          |  |
|  |  +---------------------- Rust Core -----------------------------+  |  |
|  |  | config | scheduler | auth/session | forum_public/private    |  |  |
|  |  | activities (候选/分类/统计) | normalize | store | health     |  |  |
|  |  | local HTTP API (axum)                                        |  |  |
|  |  +--------------------------------------------------------------+  |  |
|  +-------------------------------+-----------------------------------+  |
|                                  |                                      |
|                   SQLite 公开快照 / 配置；个人数据仅内存                |
+----------------------------------|---------------------------------------+
                                   | 局域网 HTTP（只读 + 设备 Token）
                                   v
+---------------------------- HoloCubic 设备 -----------------------------+
|  trae_monitor (Lua + LVGL, 320x240)                                     |
|  config.json -> HTTP client -> state cache -> 单屏布局                   |
|  首版：统计单行 / 最新话题+活动左右滚动 / 个人点数+未读私信分栏            |
+-------------------------------------------------------------------------+

唯一业务数据源：
- https://forum.trae.cn/*.json（公开接口 + 登录态接口）
```

## 组件职责

### 1. 采集器外壳（Tauri 2）

| 部分 | 职责 |
| --- | --- |
| 管理界面 | 展示采集器状态、各数据源健康状态、上次成功时间；配置监听地址/端口、设备 Token、刷新间隔、活动规则；提供“登录社区”“重新登录”“立即刷新”入口 |
| 登录窗口 | 加载 `https://forum.trae.cn/`，由用户手动完成登录/SSO/验证码；不注入账号密码 |
| 托盘与生命周期 | 关闭窗口后后台运行、单实例、退出时停止调度器与 HTTP 服务（托盘与单实例 M1 已实现；M3 补安装包环境回归） |
| 权限边界 | 管理界面可调用 Tauri 命令；远程登录窗口不授予 Tauri IPC 权限，仅由 Rust 侧读取其 Cookie |

管理界面建议使用 Vite + TypeScript 的轻量实现，不引入重型前端框架。v1 只支持 Windows。

### 2. 采集器核心（Rust）

按单一职责拆分模块：

| 模块 | 职责 | 输入/输出 |
| --- | --- | --- |
| `config` | 读取并校验运行时配置，包括活动规则与设备访问配置 | 配置目录中的 `config.toml` |
| `auth` | 管理登录状态，读取 WebView Cookie，生成 HTTP 客户端会话 | 登录窗口 → `AuthState` + 带 Cookie 的客户端 |
| `sources::forum_public` | 拉取并解析论坛公开接口与活动候选接口 | HTTP JSON → 领域结构 |
| `sources::forum_private` | 拉取登录态接口（会话、通知、个人摘要） | 带会话的 HTTP JSON → 领域结构 |
| `activities` | 活动候选去重、规则分类、状态推断、月份归属、统计计算 | 论坛话题/分类 → `ActivityStats` |
| `normalize` | 合并来源、截断文本、生成快照 | 领域结构 → `Snapshot` |
| `store` | SQLite 公开快照读写、保留策略、启动恢复 | 公开 `Snapshot` ↔ SQLite |
| `scheduler` | 定时任务、单飞、退避、健康状态 | 触发采集并更新缓存 |
| `api` | 本地只读 HTTP API、Token 校验、错误响应 | `Snapshot` → JSON 响应 |
| `state` | 内存状态、公开快照组装、来源健康与错误汇总 | 内存状态 + SQLite 恢复结果 → `Snapshot`/健康摘要 |

> M1 已按上表落地，其中健康汇总与快照组装集中在 `state.rs`（未单独拆出 `health.rs`）；`sources` 拆为 `forum_public.rs` 与 `forum_private.rs`。`normalize.rs` 同时定义快照结构、截断与负载预算逻辑。

### 3. HoloCubic 应用（Lua + LVGL）

| 模块（Lua 文件，按实现拆分） | 职责 |
| --- | --- |
| 入口与生命周期 | 加载配置、初始化界面、注册按键与定时器、退出清理 |
| 配置 | 读取 `/sd/apps/trae_monitor/config.json`，校验并给出默认值，包括展示配置 |
| API 客户端 | 携带 Token 请求快照，处理超时、非法 JSON、HTTP 错误 |
| 状态缓存 | 保存最近一次成功快照、上次成功时间、当前展示区块与滚动位置 |
| 布局与渲染 | 按配置选择布局；首版为单屏固定区块 + 区块内滚动：单行统计、最新话题/活动左右双栏、个人点数/未读私信左右分栏 |
| 输入处理 | HOME 退出；v1 不实现其余按键 |

## 数据流

### 公开数据与活动统计（M1）

```text
scheduler 定时触发（每来源独立到期时间；失败按 30 秒起指数退避，上限 15 分钟）
  -> forum_public 请求 /about.json（300s）、/latest.json（forum_public_sec）、
     /top.json（300s）、/categories.json（3600s）
  -> 活动扫描（activity_scan_sec）：分类 /c/{id}.json（每分类最多 2 页）、
     /latest.json 与 /top.json 的置顶话题、受控关键词搜索（最多 10 个关键词，间隔 250ms）
  -> activities 去重、规则分类、状态推断、月份归属、汇总统计
  -> normalize 合并、截断、预算检查，生成公开 Snapshot（含 activities）
  -> store 将公开快照（personal=disabled、forum_private=disabled）写入 SQLite，并更新内存
  -> HoloCubic 定时 GET /api/v1/snapshot
  -> Lua 解析并按配置渲染；失败时保留旧快照并显示过期状态
```

实现说明：

- 单个来源失败时保留该来源上一次成功的数据，其余来源继续更新；`health.sources.forum_public` 变为 `degraded`，`health.stale=true`。
- 每轮成功更新后写入 SQLite；服务启动时先从 SQLite 恢复公开快照（`personal.status="disabled"`），待登录态验证后才返回个人数据。
- `/api/v1/snapshot` 每次响应前执行负载预算检查；超过 12 KB 目标时逐步缩短标题与列表，硬上限 16 KB。

### 登录态个人数据与提醒（M1 已实现；点数 M2 已实现）

```text
用户点击“登录社区”
  -> Tauri 打开登录窗口加载 forum.trae.cn
  -> 用户手动完成登录
  -> Rust 异步读取该窗口的 forum.trae.cn Cookie
  -> 用 Cookie 构造 reqwest 会话
  -> 请求 /session/current.json 验证登录态并读取当前用户/未读计数
  -> 请求 /notifications.json 读取最近通知，归一化为 personal.alerts
  -> 请求 /leaderboard/1.json 与 /leaderboard/1.json?period=daily 读取个人点数与今日点数（M2）
  -> 合并进内存中的 Snapshot.personal（不写入 SQLite）
  -> 401/403 时清空个人字段，标记 personal.status="expired"，公开数据与活动继续
```

## 活动识别与统计

### 参考口径（仅学习方法，不读取数据）

第三方活动看板的公开脚本体现了以下统计口径，采集端参考这些方法并独立实现：

- 活动状态：优先使用记录中的 `status`（`live` / `upcoming` / `past`）；缺失时先匹配标题/描述中的结束类关键词（如“已结束”“已开奖”“已发奖”“已截止”“活动结束”“活动回顾”“获奖公示”“已完结”），再按 `start` / `end` 日期与当前时间比较。
- 月份归属：从 `start` / `month` / `date` 中提取 `YYYY-MM`。
- 汇总统计：总数、进行中、即将开始、往期、覆盖月份数。
- 月度分布：按 `YYYY-MM` 统计活动数量，用于“活动脉搏”，展示最近最多 10 个有活动的月份。
- 排序与过滤：置顶优先；热门按浏览量，最新按时间；支持状态、年份、月份、关键词过滤。

### 采集端规则（M1 抽样后固化）

2026-12-27 对论坛真实数据抽样（分类 29 共 53 帖、分类 44/4 及关键词搜索样本）后，规则固化如下；配置项见 [开发指南](04-development.md#采集器配置)，决策记录见 [D-021/D-022](05-records.md#决策记录)。

- **候选来源**：
  - 扫描分类 `activity_categories`，默认 `[29, 44, 4]`（福利活动、官方训练营、官方公告）；每个分类最多拉取 2 页（每页 30 条，首页不足 30 条则停止）。
  - `/latest.json` 与 `/top.json` 中 `pinned=true` 或 `pinned_globally=true` 的置顶话题。
  - 关键词搜索 `activity_keywords`，默认 14 个：`活动、大赛、挑战赛、创作赛、训练营、有奖、福利、征集、嘉年华、赢、送、抽奖、奖品、奖励`；每轮最多 10 个关键词，串行间隔 250ms，遇到 429 停止本轮剩余搜索并记录降级。
- **去重与合并**：以 `topic_id` 为唯一键；多来源合并时保留/取最大 `views`、`posts_count`、`reply_count`、`like_count`，`pinned` 取或，标签取并集；最终候选按置顶优先、`created_at` 降序、浏览降序排序，最多保留 `activity_max_topics`（默认 100）条。
- **元信息排除**：标题命中以下模式之一时排除（除非覆盖清单 `include = true`）：`板块、类别、使用指南、新人必看、Q&A、答疑、问题汇总、补偿公告、服务中断、异常提示、说明及、课前说明、回放资料、结营作业、作品提交指南、赛事速递、作品集、订阅模式、结营、投稿指南`；或以“关于”开头且包含“专区/板块/类别”。
- **分类信号**：
  - 强信号：话题分类属于 `activity_strong_categories`（默认 `[29]` 福利活动），或话题带置顶信号（来自 latest/top 置顶或搜索结果 `pinned=true`）且标题/标签命中活动关键词。
  - 弱信号（扫描分类）：来自扫描分类且命中关键词，并满足高互动之一：`views ≥ 500` 或 `posts ≥ 20` 或 `likes ≥ 20`。
  - 弱信号（仅搜索结果）：来自 `activity_search_categories`（默认 `[4, 6, 29, 35, 37, 38, 43, 44, 45]` 官方/活动相关分类）且命中关键词，并满足更高互动阈值：`views ≥ 500` 或 `posts ≥ 50` 或 `likes ≥ 50`。
  - 只纳入满足强信号或弱信号且未被元信息排除的候选；覆盖清单 `include = true` 可强制纳入。
- **状态推断（优先级从高到低）**：
  1. 覆盖清单指定 `status`（`live` / `upcoming` / `past`）。
  2. 标题命中结束类关键词 → `past`：`已结束、已开奖、已发奖、已截止、活动结束、活动回顾、获奖公示、获奖名单、已完结`。
  3. 有效日期区间（覆盖清单日期优先，其次标题解析）：`today < start` → `upcoming`；`today > end` → `past`；否则 `live`。
  4. 标题命中进行中关键词（`进行中、报名中`）→ `live`。
  5. 无日期区间且无上述关键词：以 `created_at` 日期与 `today` 比较，超过 `activity_live_window_days`（默认 45 天）→ `past`，否则 `live`；无创建日期时默认 `live`。
  - `today` 取本机本地日期；`created_at` 为 UTC ISO 8601。
- **日期提取**：仅解析标题中的日期区间，支持：
  - `2026.12.1-12.31`、`2026-12-01 ~ 2027-01-15`、`2026年12月1日-12月31日` 等含年份格式；
  - `4 月 22 日 - 5 月 12 日` 等中文月日格式；
  - `（10.26-11.8）`、`5.25-6.7` 等简写月日格式；年份以 `created_at` 年份为基准，若日期偏离基准超过 180 天则自动调整到相邻年份；结束日期早于开始日期时结束年份加 1（跨年）。
  - 解析失败时 `start = created_at` 的日期（UTC）、`end = null`。不额外请求单帖详情。
- **月份归属**：优先使用 `start` 的 `YYYY-MM`；缺失时使用 `created_at` 的月份；跨月活动归入开始月份。
- **统计输出**：`stats.total = live + upcoming + past`，`stats.months` 为有活动月份数；`monthly` 取最近最多 10 个有活动月份升序；`live/upcoming/recent_past` 各最多 5 条。
- **排序**：置顶优先；`live` 按结束日期升序（`end=null` 排后）再按浏览降序；`upcoming` 按开始日期升序；`recent_past` 按结束日期降序，其次开始日期降序，再按浏览降序。
- **本地覆盖清单**：配置 `[[activity_overrides]]`，字段 `topic_id`、`include`（`true` 强制纳入 / `false` 排除）、`status`、`start`、`end`（`YYYY-MM-DD`）；加载配置时校验，非法值使配置校验失败。
- **不访问第三方看板**：采集器代码与配置中不得出现 `traedemo.lfzy.top` 的请求；测试样本使用论坛字段构造，不复制第三方数据文件。

## 数据源与采集策略

| 来源 | 接口/文件 | 认证 | 建议周期 | 用途 |
| --- | --- | --- | --- | --- |
| 论坛统计 | `GET /about.json` | 无 | 300 秒 | 社区规模与活跃度 |
| 最新话题 | `GET /latest.json` | 无 | 60 秒 | 最新话题列表、置顶候选 |
| 热门话题 | `GET /top.json` | 无 | 300 秒 | 热门话题列表、置顶候选 |
| 分类 | `GET /categories.json` | 无 | 3600 秒 | 分类 ID → 名称映射 |
| 分类话题 | `GET /c/{category_id}.json` | 无 | 1800 秒 | 活动候选发现（默认 29/44/4） |
| 关键词搜索 | `GET /search.json?q=...` | 无 | 1800 秒 | 活动候选补充；控制频率，M1 验证稳定性 |
| 用户公开摘要 | `GET /u/{username}/summary.json` | 无 | 900 秒 | 个人公开统计（M1 已实现） |
| 当前会话 | `GET /session/current.json` | 会话 Cookie | 60 秒 | 登录状态、当前用户、未读计数（M1 已实现） |
| 通知 | `GET /notifications.json` | 会话 Cookie | 60 秒 | 最近提醒与未读数（M1 已实现） |
| 个人点数 | `GET /leaderboard/1.json`、`GET /leaderboard/1.json?period=daily` | 会话 Cookie | 随个人数据周期（默认 60 秒） | 当前用户总点数与今日点数（M2 已实现） |

采集规则：

- 所有请求使用明确的项目 User-Agent，例如 `HoloCubicTraeMonitor/<version> (+local collector)`。
- 每个来源同一时刻最多一个在途请求（单飞）；失败后指数退避，初始 30 秒，上限 15 分钟。
- 收到 429 时优先遵守 `Retry-After`，不做并发重试。
- 关键词搜索和分类扫描单独限频，每轮限制请求数，避免对论坛造成压力。
- 解析器对缺失字段容错：单个话题/活动/提醒解析失败时跳过该条并计数，不使整个快照失败。
- 时间统一转换为 UTC ISO 8601 字符串；日期统一为 `YYYY-MM-DD`。

## 登录态设计

### 登录窗口

- 使用 Tauri 2 创建独立 `WebviewWindow`，加载 `https://forum.trae.cn/login`。
- 用户手动完成登录，包括可能的 SSO 跳转（如豆包/飞书账号）、验证码或短信验证；采集器不读取、不保存账号密码。
- 登录窗口的远程页面不授予 Tauri IPC 权限；本地管理界面与登录窗口使用不同窗口标签和能力配置。
- 登录窗口使用独立 WebView2 数据目录（Windows 下为 `%LOCALAPPDATA%/{identifier}-login`），与本地管理界面隔离，避免多个 WebView2 环境共用同一用户数据目录；会话通过该目录持久化。
- 窗口创建/显示命令必须是 `async` Tauri 命令，不能在同步命令或事件处理器中阻塞主线程创建窗口。
- 登录完成后由用户点击“检查登录态”，或由 Rust 侧轮询检测登录态。

### Cookie 读取与复用

1. 通过 Tauri `WebviewWindow::cookies_for_url("https://forum.trae.cn/")` 读取登录窗口 Cookie，调用放在 `spawn_blocking` 中，避免阻塞主线程或触发 WebView2 死锁；仅保留域名匹配 `trae.cn` / `forum.trae.cn` 的条目。
2. 将 Cookie 在内存中组装为 `Cookie` 请求头（或注入 `reqwest` Cookie Jar），构造带会话的 HTTP 客户端；后续请求由 Rust 发出。
3. 不把 Cookie 序列化到配置文件、SQLite、日志或 HoloCubic 设备；界面只显示 Cookie 数量，不显示名称或值。
4. 若登录窗口未打开，检查登录态时按需创建同数据目录的隐藏登录窗口读取 Cookie；系统 WebView 已持久化会话时无需重复登录。
5. 注意：登录页本身会写入匿名 Cookie，`cookie_count > 0` 不能证明已登录，必须以 `/session/current.json` 返回 `current_user` 为准。
6. 任何登录态请求返回 401/403 时，将状态置为 `expired`，停止个人数据采集、清空个人字段并提示重新登录；公开数据与活动统计不受影响。
7. **个人数据只在内存中保存，不写入 SQLite 快照**。启动后、登录态尚未验证前，`personal.status` 为 `disabled` 且所有个人字段为 `null`。
8. 会话失效、用户退出或重新登录前，清空内存中的个人字段，不向设备返回旧的个人数据；临时采集失败但会话仍有效时，可保留上次个人值并标记 `personal.status="error"`。

### 个人数据与提醒归一化（M1 已实现，点数 M2）

- **会话字段**：`/session/current.json` 的 `current_user` 提供 `username`、`trust_level`、`unread_notifications`、`unread_private_messages`；2026-12-27 实测 `unread_private_messages` 未返回，使用 `new_personal_messages_notifications_count` 作为回退；`unread_notifications` 缺失时回退 `all_unread_notifications_count`。
- **个人摘要**：`/u/{username}/summary.json` 的 `user_summary` 映射 `likes_received`、`likes_given`、`post_count`、`topic_count`、`days_visited`；`trust_level` 缺失时回退 `/u/{username}.json` 的 `/user/trust_level`。摘要或信任等级补充请求失败不判定会话失效，字段保留上一次成功值或 `null`。
- **提醒来源**：`/notifications.json?limit=10`；输出 `personal.alerts`，最多 5 条；未读优先，其次按 `created_at` 倒序。
- **每条字段**：`id`、`type`、`title`、`topic_id`、`created_at`、`read`、`url`。
- **类型映射**：`notification_type` 为字符串时直接使用；为数字时按 Discourse 语义映射（1 `mentioned`、2 `replied`、3 `quoted`、4 `edited`、5 `liked`、6 `private_message`、7 `invited_to_private_message`、8 `invitee_accepted`、9 `posted`、10 `moved_post`、11 `linked`、12 `granted_badge`、13 `invited_to_topic`、14 `custom`、15 `group_mentioned`、16 `group_message_summary`、17 `watching_first_post`、18 `topic_reminder`、19 `liked_consolidated`、20 `post_approved`、21 `code_review_commit_approved`、22 `membership_request_accepted`、23 `membership_request_consolidated`、24 `bookmark_reminder`、25 `reaction`、26 `votes_released`、27 `event_reminder`、28 `event_invitation`、29 `chat_mention`、30 `chat_message`、31 `chat_invitee_accepted`、32 `chat_quoted`、33 `chat_watched`、34 `approved_post`；未知值映射为 `unknown`）。
- **标题规则**：`title` 优先取 `data.topic_title`、`data.fancy_title`、`data.title`、通知 `title`，否则按类型生成通用中文描述（如“有人回复了你的话题”“收到多个赞”“你的帖子已通过审核”）；**不使用 `data.message`**，避免泄露通知/私信正文；标题最多 60 字符。
- **私信脱敏**：`private_message` 与 `invited_to_private_message` 的标题固定为“收到新私信”，`url` 为 `null`，不展示私信标题或链接。
- **个人点数（M2 已实现并真机确认，口径已确认）**：
  - 来源：登录态请求 `GET /leaderboard/1.json`（个人点数）与 `GET /leaderboard/1.json?period=daily`（今日点数），均取当前用户的 `total_score`。
  - 2026-12-27 匿名探测：两个接口均返回 200，响应包含 `leaderboard`、`users[]`（每项含 `username`、`total_score`、`position`）与 `personal`；匿名时 `personal` 为空对象 `{}`（见 [项目记录 E-018](05-records.md#调研证据)）。
  - 登录态响应结构（由 discourse-gamification 插件前端脚本确认，见 [E-019](05-records.md#调研证据)）：`personal.user.total_score` 为当前用户点数，`personal.position` 为排名；`users[]` 中当前用户同样带 `total_score`。
  - 取值：优先读取 `personal.user.total_score`；若缺失，则按当前 `username` 在 `users[]` 中匹配 `total_score`；仍无结果或请求失败时为 `null`。2026-12-27 本机登录态实测快照返回 `points` 与 `today_points` 正常（见 V-011）。
  - 快照字段：`personal.points`（个人点数）、`personal.today_points`（今日点数），类型为无符号整数或 `null`；新增可选字段，`schema_version` 保持 `1`。
  - 失败与状态：点数请求失败不判定会话失效，保留上一次成功值或 `null`；`disabled`/`expired` 时必须为 `null`；仅保存在采集器内存，不写入 SQLite、日志或设备。
- **状态约束**：当 `personal.status` 为 `disabled` 或 `expired` 时，`alerts` 必须为空数组，所有个人字段（含 `points`、`today_points`）必须为 `null`；`error` 时保留上一次成功的个人值与提醒，`checked_at` 保留上次成功时间。

### 平台注意事项（已验证）

- v1 只支持 Windows；macOS/Linux 后续兼容，目前没有测试平台，不在 v1 宣称支持。
- Windows 上不要在同步 Tauri 命令或事件处理器中调用 `cookies()` 或创建窗口，避免 WebView2 死锁；应使用异步 Tauri 命令，必要时直接使用 WebView2 CookieManager。
- 2026-12-27 M0-A 观察：匿名请求 `/session/current.json` 返回 404、`/notifications.json` 返回 403；登录页会写入匿名 Cookie。登录判断必须结合会话接口结果。
- 2026-12-27 M1 观察：`current_user` 包含 `unread_notifications`、`all_unread_notifications_count`、`new_personal_messages_notifications_count`，未包含 `unread_private_messages`；实际通知类型出现 5（liked）、19（liked_consolidated）、20（post_approved）等数字值；`/u/{username}/summary.json` 可携带 Cookie 正常返回摘要字段。
- 登录态字段（如 `/session/current.json` 的未读数、`/notifications.json` 的字段）以实测为准；未验证字段在快照中保持 `null` 或空数组。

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

以下数值为 2026-12-27 核对时的示例，仅用于说明结构；实际响应为动态数据，`alerts` 条目为示意。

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
    "stats": {
      "total": 100,
      "live": 11,
      "upcoming": 0,
      "past": 89,
      "months": 15
    },
    "monthly": [
      {
        "month": "2026-12",
        "count": 10
      }
    ],
    "live": [
      {
        "topic_id": 616776,
        "title": "TRAE 2026 年终回顾「在一起又一年」社区嘉年华",
        "tag": "福利活动",
        "status": "live",
        "start": "2026-12-23",
        "end": null,
        "views": 1505,
        "posts": 263,
        "pinned": true,
        "url": "https://forum.trae.cn/t/topic/616776"
      }
    ],
    "upcoming": [],
    "recent_past": []
  },
  "personal": {
    "status": "ok",
    "username": "TRAE-小阳",
    "trust_level": 4,
    "unread_notifications": 2,
    "unread_private_messages": 1,
    "points": 12345,
    "today_points": 120,
    "likes_received": 7269,
    "likes_given": 267,
    "post_count": 1612,
    "topic_count": 188,
    "days_visited": 286,
    "checked_at": "2026-12-27T12:00:00Z",
    "alerts": [
      {
        "id": 9000001,
        "type": "replied",
        "title": "有人回复了你的话题",
        "topic_id": 616776,
        "created_at": "2026-12-27T11:30:00Z",
        "read": false,
        "url": "https://forum.trae.cn/t/topic/616776"
      }
    ]
  },
  "health": {
    "stale": false,
    "last_success_at": "2026-12-27T12:00:00Z",
    "sources": {
      "forum_public": "ok",
      "forum_private": "ok"
    },
    "errors": []
  }
}
```

### 字段约束与兼容规则

- `schema_version`：整数；当前为 `1`。设备端遇到不支持的版本时显示“需要更新采集器/应用”，不尝试猜测字段。
- 时间字段：UTC ISO 8601；日期字段：`YYYY-MM-DD`；无法取得时用 `null`，不用空字符串伪装数据。
- 文本截断：话题/活动/提醒标题最多 60 个字符，超出截断并追加 `…`；不返回 HTML、摘要正文、通知正文、私信内容或用户头像。
- 列表上限：`latest_topics`、`hot_topics` 各最多 8 条；`activities.live`、`upcoming`、`recent_past` 各最多 5 条；`activities.monthly` 最多 10 条；`personal.alerts` 最多 5 条。
- 活动统计：`stats.total = live + upcoming + past`（同一活动只属于一个状态）；`stats.months` 为有活动的不同月份数；`monthly` 按月份升序，只包含有活动的月份。
- 活动排序：置顶优先；`live` 按结束日期升序（`end=null` 排后）再按浏览降序；`upcoming` 按开始日期升序；`recent_past` 按结束日期降序。
- 负载预算：目标 ≤ 12 KB，硬上限 16 KB（UTF-8 编码后的响应体）；超限时在归一化阶段截断并记录警告。
- 兼容变更：允许新增可选字段、枚举新增值；删除字段、修改类型或语义必须提升 `schema_version`。
- 数据缺失：公开统计或列表在来源失败时保留旧值；若从未成功过，则对应字段为 `null` 或空数组，`health.stale=true`。
- `health.sources` 取值：`ok`、`degraded`、`error`、`disabled`；当前来源为 `forum_public`、`forum_private`；`errors` 最多 3 条，必须脱敏，不包含 Cookie、Token 或完整 URL 查询串。
- `personal.status` 取值：`disabled`（未登录或未启用）、`ok`、`expired`（曾登录但会话失效）、`error`（临时采集失败）。设备端按该字段决定个人展示，不依赖 `null` 推断登录状态；`disabled`/`expired` 时个人字段必须为 `null`，`alerts` 必须为空数组。
- `personal.points`、`personal.today_points`（M2 新增可选字段）：无符号整数或 `null`；`disabled`/`expired` 时必须为 `null`；`error` 时保留上次成功值；设备端遇到缺失字段按 `null` 处理并显示 `--`，不视为协议错误。

## 存储设计

### 位置

采集器数据**不写入 exe 同级目录**，也不写入仓库目录；统一由 Tauri 应用标识 `com.holocubic.trae-monitor` 决定。Windows 下 `%LOCALAPPDATA%` 对应 `C:\Users\<用户名>\AppData\Local`。

| 数据 | 路径 | 说明 |
| --- | --- | --- |
| 主窗口 WebView2 数据 | `%LOCALAPPDATA%\com.holocubic.trae-monitor\EBWebView` | Tauri 在 Windows 上强制使用的 WebView2 用户数据目录 |
| 登录窗口 WebView2 数据 | `%LOCALAPPDATA%\com.holocubic.trae-monitor-login\EBWebView` | 登录窗口独立数据目录；持久化论坛 Cookie/会话，由 WebView2 管理 |
| 采集器配置 | `%LOCALAPPDATA%\com.holocubic.trae-monitor\config.toml` | 运行时配置；首次启动自动生成默认仅本机配置；仓库只提供 `config.example.toml` 示例，真实配置不提交 |
| SQLite 数据库 | `%LOCALAPPDATA%\com.holocubic.trae-monitor\collector.db` | 只保存公开快照与来源状态；个人数据不写入 |
| 日志 | `%LOCALAPPDATA%\com.holocubic.trae-monitor\logs\collector.log.YYYY-MM-DD` | 使用 `tracing` 按天滚动落盘；已脱敏，不记录 Cookie、Token、通知正文或私信内容 |
| HoloCubic 设备配置 | 设备 `/sd/apps/trae_monitor/config.json` | 仓库提供 `config.example.json`，实际配置不提交 |

说明：

- M1 已实现 `config.toml`、`collector.db` 与按天滚动日志；启动时记录数据目录、监听地址与 Token 是否已配置（不记录 Token 值）。
- 删除 `com.holocubic.trae-monitor-login` 目录等同于清除本地登录态；替换或移动 exe 不影响这些数据。
- 个人数据（含提醒、点数）只在进程内存中保存，不写入上述任何目录或设备。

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

- 每次成功生成**公开部分**快照（含 `community`、`activities`、公开 `health`）后写入 `snapshots`，同时更新内存中的最新快照；`personal` 部分不写入 SQLite。
- 启动时从 `snapshots` 读取最新一条恢复公开数据，并将 `personal.status` 置为 `disabled`；没有记录时 API 返回 503。
- 保留策略：保留最近 7 天且最多 500 条；启动和定时清理旧记录。
- `source_state` 用于重启后恢复健康状态；`last_error` 必须脱敏并限制长度。
- 趋势历史（M3 之后按需）再新增 `metric_samples` 表，不在 MVP 预先实现。

## HoloCubic 应用设计

### 包结构

```text
holocubic-app/package/
├── app.info              # 应用元数据与多语言名称
├── main.lua              # 入口与生命周期
├── main.png              # 图标
├── info.html             # 介绍页：配置、按键、退出说明、数据来源说明
├── config.example.json   # 配置示例（不直接作为设备配置）
├── font/                 # 中文字体（Noto Sans CJK，OFL）与许可证
└── ...                   # 按需拆分的 Lua 模块与资源
```

设备部署路径：`/sd/apps/trae_monitor/`。应用入口通过 `app.current().entry` 推导安装目录，资源使用包内相对路径；LVGL 资源路径按官方约定将 `/sd/` 映射为 `S:/`。

M0-B 原型说明：M0-B 的 `main.lua` 曾为单屏静态原型，仅用于验证设备拉取、解析、渲染、降级与恢复；M2 已按下方“页面与信息架构”重构为正式首版固定单屏布局，M3 在设备配置中增加滚动间隔、tips 间隔与每区条数三项展示配置（Q-011 确认的“精简三项”）。中文字体从官方示例的 OFL 字体资源引入，许可证随包附带。

### 设备配置

`/sd/apps/trae_monitor/config.json` 的字段（M3）：

```json
{
  "base_url": "http://192.0.2.10:17890",
  "device_token": "replace-with-collector-token",
  "refresh_sec": 60,
  "stale_after_sec": 180,
  "scroll_sec": 3,
  "tips_sec": 10,
  "max_items": 0
}
```

- 缺少配置或字段非法时显示“未配置”引导页，说明将 `config.example.json` 复制为 `config.json` 并填写采集器地址与 Token。
- `refresh_sec` 最小 15 秒，默认 60 秒；`stale_after_sec` 默认 180 秒。
- 展示配置（M3 精简三项，写入设备 `config.json`，由采集器设备部署引导生成）：
  - `scroll_sec`：最新话题/活动滚动间隔秒数，默认 3，范围 1–60（设备端越界时夹取）。
  - `tips_sec`：底部 tips 轮播间隔秒数，默认 10，范围 1–120。
  - `max_items`：最新话题/活动各自最多展示条数，默认 0 表示不限制（取快照返回的全部条目），范围 0–50。
  - 旧设备配置缺少这三项时按默认值运行，无需迁移。
- Token 保存在 SD 卡上，属于物理可读的局域网共享密钥；只用于只读接口，可随时在采集器重新生成。
- `display` 为可配置展示模型；v1 首版固定单屏布局，不读取 `display` 配置。原“区块轮播”方向已由 2026-12-27 用户建议替代（同屏固定区块 + 区块内滚动），原候选字段 `rotation_sec`、`sections` 作废；M3 只开放上述三项展示配置，不做整页替换/多布局切换，也不提供区块开关。

### 页面与信息架构（2026-12-27 已确认）

- **固定单屏布局**：320×240 单屏固定三行，不整页轮播；动态效果来自区块内逐条滚动与定时刷新。不显示顶部标题行。v1/M2 先固定布局，展示配置项留到 M3。M2 已实现并经用户真机确认显示正常。
  1. **状态标签**：右下角悬浮小型标签（与底部 tips 同行右侧），显示连接状态（正常/已过期/离线/连接中），使用小号字；不再占用顶部与标题行空间，统计行上移、中排双栏高度增加。
  2. **社区统计行**：压缩高度的单行区域，显示 `主题/帖子 xxx/xxx` 与 `日活 xxx`；标题（“主题/帖子”“日活”）使用次文字色小号字，数值使用强调色大号字区分，标签与数值之间保留明显间距，不再使用三列大数字卡片；数字统一使用紧凑表示（见视觉规范）。
  3. **中排左右双栏**：
     - 左栏“最新话题”：`community.latest_topics`（最多 8 条）逐条展示，每条展示标题与必要元信息（分类/回复/浏览，按空间裁剪）。
     - 右栏“活动”：仅展示 `activities.live`（进行中）逐条内容，不展示 `upcoming`/`recent_past`；栏头显示进行中数量（`活动 进行中 N`），无进行中时显示“暂无进行中活动”；每条展示标题与必要元信息（结束日期/浏览，按空间裁剪）。
     - **标题与溢出控制**：标题内容区宽 138px（左右 3px 内边距），按 `zh_cn_12` 真实字宽（CJK 约 12px、ASCII 约 7px、空格 3px、行高 16px）换行，最多四行、固定高度 64px，行宽尽量填满；ASCII 单词尽量不拆开；超出末尾加省略号。元信息单行按像素宽度截断：话题显示“分类 · 浏览 N”，活动显示“浏览 N · 至 MM-DD”，避免截断分类等关键信息。
     - **滚动规则**：两个区域逐条定时上移，一次一条，默认 3 秒/条（`scroll_sec` 可配置），到末尾循环；快照刷新只更新列表数据，不得重置当前条目索引；列表变短时索引收敛到有效范围；`max_items > 0` 时只取列表前 N 条。
  4. **个人区域左右分栏**：
     - 左侧“个人点数”：展示个人点数（`personal.points`）与今日点数（`personal.today_points`）。
     - 右侧“未读/私信”：展示未读通知与未读私信计数；非 0 计数使用错误色 `#EF4444`，为 0 时使用次文字色；不再展示最新提醒/回复话题。
     - `personal.status` 为 `disabled`/`expired` 时保留左右结构：左侧点数显示 `--` 占位，右侧显示登录引导/重新登录提示，不显示旧个人数据；`error` 时显示上次数值，并在底部 tips 增加“个人数据获取异常，显示上次数据”。
- **底部 tips 行**：保留底部提示行，改为 tips 轮播；多条 tips 时一次显示一条、默认 10 秒/条（`tips_sec` 可配置）循环；tips 至少包含“HOME 退出”与当前刷新/重试节奏提示（如“每 15 秒刷新”“15 秒后重试”）。
- **配置能力**：M3 已为默认单屏布局开放 `scroll_sec`、`tips_sec`、`max_items` 三项配置；v1 不做整页替换/多布局切换。
- **空状态**：区块无数据时显示“暂无数据”，不显示空白页面；`personal.status` 为 `disabled`/`expired` 时保留左右结构并显示登录引导，不显示 `null` 占位。

### 视觉规范

- 背景 `#080D1A`，卡片 `#101B2E`，分隔线 `#263B5E`。
- 主文字 `#F2F7FF`，次文字 `#9FB0C8`。
- 强调色 `#2BE08F`（正常/今日点数/日活），信息色 `#3CCBFF`（标题/个人点数/主题帖子），警告色 `#FFB224`（过期/失效提示），错误色 `#FF5A5A`（离线/认证失效/非 0 未读计数）。
- 8px 网格；字号 12（辅助/标签）、14（正文）、20（标题）、28（关键数字）；圆角 6–8px。
- 状态标签位于右下角，使用小号字（12 号或更小）与状态色，不占用独立标题行；底部 tips 在其左侧。
- 统计区标题与数值使用不同字号与颜色区分（标签次文字色 12 号，数值强调色 16 号）。
- 未读通知/未读私信计数非 0 时使用错误色 `#FF5A5A`，为 0 时使用次文字色 `#9FB0C8`。
- 状态不能只靠颜色表达：同时使用文字（如“已过期”“离线”“未登录”）和颜色点。
- **数字紧凑表示**：设备端所有业务数字（主题/帖子、日活、个人点数、今日点数、未读/私信、回复/浏览等）统一使用紧凑格式：`< 1000` 原样显示；`1,000–999,999` 用 `k`（`102023 → 102k`、`1505 → 1.5k`、`19155 → 19k`）；`≥ 1,000,000` 用 `m`（`1234567 → 1.2m`），确保 320×240 屏幕内完整显示。
- **字体度量**：`font/zh_cn_12.bin` 字号 12、行高 16px；实测 CJK 字宽约 12px，ASCII 字母/数字约 7–8px（`m/w` 约 11px），空格 3px。标题换行与元信息截断按上述真实像素宽度计算，避免按字符数估算导致提前折行或溢出；UTF-8 字符拆分由 `main.lua` 按首字节手动解码，不依赖固件是否提供 Lua `utf8` 库。
- 应用图标与 `info.html` 使用同一套配色，`info.html` 内嵌 Base64 图标。

### 按键与生命周期

- `key.on(key.HOME, ...)`：`key.SHORT` 调用 `app.exit()`；系统 HOME 退出路径同时生效。
- 其余按键 v1 不实现（仅 HOME 退出）；手动刷新/滚动控制等按键后续按需确认。
- 定时器：`tmr.create()` 创建轮询、区块滚动（最新话题/活动，默认 3 秒/条，读 `scroll_sec`）与 tips 轮播（默认 10 秒/条，读 `tips_sec`）定时器；回调中检查 `app.exiting()` 和运行标志，退出后忽略迟到响应。
- 滚动状态：最新话题、活动与 tips 的当前索引保存在内存状态中；快照刷新只替换数据并收敛索引，不重置为 0。
- 退出清理：停止并注销所有定时器、调用 `key.off()`、将运行标志置为 `false`。
- 网络请求：同一时刻只允许一个在途请求；超时 5 秒；失败后退避（60 → 120 → 300 秒），成功后恢复 `refresh_sec`。
- 不使用阻塞式同步请求，避免卡住 LVGL 主循环。

### 状态与降级

| 状态 | 触发 | 界面表现 |
| --- | --- | --- |
| 未配置 | 配置缺失/非法 | 引导页，HOME 可退出 |
| 首次加载 | 启动后尚无快照 | “正在连接采集器…” |
| 正常 | 快照成功且未过期 | 正常数据 + 右下角绿色“正常”标签 |
| 过期 | 请求失败，但已有旧快照；或 `generated_at` 超过 `stale_after_sec` | 显示旧公开数据 + 右下角黄色“已过期”标签 |
| 认证失效 | `personal.status="expired"` | 公开/活动正常；保留左右结构，左侧点数显示 `--`，右侧提示在电脑端重新登录 |
| 未登录 | `personal.status="disabled"` | 公开/活动正常；保留左右结构，左侧点数显示 `--`，右侧显示登录引导 |
| 协议不兼容 | `schema_version` 非 1 | 提示更新采集器或应用 |
| 离线 | 多次失败且从未成功 | “无法连接采集器” + 检查地址/Token 提示 |

## 安全与隐私

- 论坛 Cookie 只存在于系统 WebView 和 Rust 进程内存；不写入日志、SQLite、配置文件或设备。
- 个人数据（含提醒与点数）只在内存中保存；会话失效时立即清空，不写入 SQLite。
- 日志对 `Cookie`、`Authorization`、`X-Device-Token`、查询参数和响应体中的敏感字段做脱敏。
- 登录窗口加载远程页面时不开放 Tauri IPC 权限；管理界面的能力配置只作用于本地页面。
- 本地 API 默认仅监听 `127.0.0.1`；开启局域网时强制 Token，且只提供只读接口。
- 局域网 HTTP 为明文传输，Token 可被同网段嗅探；仅建议在可信家庭/办公局域网使用，不暴露到公网。
- 不实现任何绕过验证码、风控、限流或访问控制的行为。
- 不请求、不解析、不缓存第三方活动看板的数据或脚本；只参考公开可见的统计方法并独立实现。

## 失败模式与降级

| 失败 | 采集器行为 | 设备行为 |
| --- | --- | --- |
| 论坛公开接口超时/5xx | 退避重试；保留旧公开快照；`health.sources` 标错 | 继续显示旧公开数据，过期后标“已过期” |
| 论坛返回非法 JSON | 记录脱敏错误；不覆盖旧快照 | 同上 |
| 登录态 401/403 | 清空个人字段，标记 `personal.status="expired"`，公开数据继续 | 个人区域提示重新登录，公开/活动正常 |
| 通知接口临时失败（会话仍有效） | 保留上次个人值，标记 `personal.status="error"`；公开数据继续 | 显示上次个人值并标记过期/异常 |
| 点数接口失败（会话仍有效） | 保留上次点数或 `null`，不判定会话失效；其他个人字段与公开数据继续 | 点数显示上次值或 `--`，不视为协议错误 |
| 活动规则误判或候选不足 | 记录候选数、分类结果与警告；保留上次统计或输出空统计；支持本地覆盖纠偏 | 活动区块显示统计或“暂无数据”，不影响其他区块 |
| 采集器未启动 | 无服务 | 显示离线；退避重试；保留旧数据（若本次运行已拉取过） |
| Token 错误 | 返回 401 | 提示检查 Token |
| 快照过大 | 归一化阶段截断并记录警告 | 正常解析；若仍超限则视为解析失败并保留旧数据 |
| 设备退出应用 | 无感知 | 清理定时器/按键/回调；重新打开正常初始化 |

## 测试策略

- **Rust 单元测试（M1 45 项，M2 新增 2 项，共 47 项）**：公开接口解析器、活动候选/分类/状态/月份/日期解析/覆盖规则、提醒归一化与类型映射、点数归一化（`personal.user.total_score` 与 `users[]` 回退）、文本截断、快照序列化与大小预算、Token 校验、退避计算、SQLite 保留策略与启动恢复、个人数据清空。
- **Rust 集成测试**：用 axum 本地 mock 服务模拟论坛公开接口、登录态接口、通知接口与排行榜接口，验证 HTTP 解析、429 `Retry-After`、认证错误映射、`/api/v1/health`、`/api/v1/snapshot` 契约及 401/404/405/503 响应；CI 不访问真实论坛。
- **活动规则测试**：固定样本覆盖结束关键词、日期区间、跨月与跨年、缺失日期与 45 天窗口、置顶排序、去重、月度统计、元信息排除、搜索分类白名单与人工覆盖。
- **契约测试**：快照 JSON 结构与示例字段一致；设备端解析字段与示例保持一致；响应体 ≤ 12 KB。
- **真机回归清单**：首次配置、正常刷新、单屏布局（无顶部标题行、右下角状态标签、单行统计且标题/数值有间距与区分、数字紧凑显示 k/m、最新话题/活动左右分栏逐条滚动 3 秒/条且刷新不重置索引、活动仅进行中、标题最多四行且占满内容区、英文单词不拆开、不超出卡片、元信息完整显示分类与浏览、个人点数/未读私信分栏、非 0 未读红色、底部 tips 10 秒/条）、服务端停止/恢复、Token 错误、配置缺失、HOME 退出与重开、断网 5 分钟后恢复、登录失效与个人数据隐藏（保留左右结构）、点数缺失/失败显示 `--`。
- **M3 引导安装程序验证**：干净 Windows 环境 + 真机完成“安装采集器 → 连接设备 → 推送应用与配置 → 重启设备并启动应用 → 启动采集器”全流程，并覆盖设备不可达、上传失败、重启超时等失败路径。
- **静态检查**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、前端 `pnpm build`。
- **登录态验证**：M0/M1 手动与自动化验证矩阵记录到 [项目记录](05-records.md)；不把真实 Cookie 放入测试夹具。

## 打包与托盘（托盘 M1 已实现，安装包与引导安装 M3）

托盘图标、关闭到托盘与单实例已在 M1 实现；以下为 M3 需要落地的安装包、引导安装程序与安全加固设计及验证项。

### Windows 打包

- **交付形态**：
  - 可独立运行的 exe（`--no-bundle`），用于本地直接运行与排障。
  - 安装包使用 NSIS（`bundle.targets = ["nsis"]`），安装模式 `currentUser`（安装到用户目录，无需管理员权限），语言 `SimpChinese`；MSI 按需补充。
- **二进制命名**：对外统一为“TRAE社区监控”（`productName` 与 `mainBinaryName` 均为 `TRAE社区监控`，窗口标题、托盘 tooltip、管理界面标题、登录窗口标题同步；Cargo 包名仍为 `collector`）。与设备端应用同名（D-034、D-035）。
- **图标**：安装包/exe/托盘统一使用 `src-tauri/icons/icon.ico`（或由同一源图生成的多尺寸图标）；HoloCubic 应用的 `main.png` 独立维护，不混用。
- **WebView2**：Windows 11 通常自带 WebView2 Runtime；安装包按 Tauri 默认策略处理 WebView2 依赖，并在干净 Windows 环境验证缺少/已有 WebView2 两种情况。
- **签名与提示**：v1 不默认配置代码签名；未签名 exe 可能触发 SmartScreen 提示，发布说明中如实告知，不宣称“已签名/免警告”。
- **版本信息**：M3 发布版本统一为 `1.0.0`（`Cargo.toml`、`tauri.conf.json`、`package.json` 一致）；HoloCubic 应用包版本独立为 `0.1.0`（`app.info`）。

### 托盘图标与后台常驻（M1 已实现）

- **启用方式**：`tauri` crate 启用 `tray-icon` feature，在应用 `setup` 中创建 `TrayIconBuilder`；图标使用 `app.default_window_icon()`（`src-tauri/icons/` 应用图标），tooltip 为“TRAE社区监控 · 后台运行中”。
- **托盘菜单**：
  - “显示主窗口”：显示、取消最小化并聚焦主窗口。
  - “打开社区登录”：显示/创建登录窗口。
  - “退出”：设置退出标志后调用 `app.exit(0)`，确保调度器、本地 HTTP 服务与 WebView 正常释放。
- **交互**：左键点击托盘图标显示主窗口；右键打开菜单。
- **关闭行为**：拦截主窗口 `CloseRequested`，默认隐藏到托盘而不是退出；只有托盘“退出”或显式退出路径才真正结束进程。
- **单实例**：接入 `tauri-plugin-single-instance`；重复启动时唤起并聚焦已有主窗口，不启动第二套采集器/HTTP 服务。
- **登录窗口**：关闭登录窗口后仍可按需创建同数据目录的隐藏窗口读取 Cookie；真正退出应用时清理所有窗口。
- **验证**：M1 已验证托盘图标显示、关闭到托盘后后台继续运行、单实例唤起；托盘“退出”与 M3 安装包场景、Explorer 重启后图标恢复与高 DPI 显示在后续回归。

### 引导安装程序（M3 已实现）

目标：降低首次部署门槛，由 Windows 端采集器主界面引导完成设备连接、应用推送与启动确认。细节已按 2026-12-27 用户确认（Q-011）。

主界面新增“设备部署引导”卡片，按 5 个步骤展示（实现于 `collector/src-tauri/src/deploy.rs`、`collector/src/main.ts`、`collector/index.html`）：

1. **准备采集器（局域网模式）**：
   - 检测 `lan_enabled` 与 `device_token`；未就绪时提供“启用局域网并生成 Token”按钮：写入 `config.toml` 的 `lan_enabled = true`，缺少 Token 时用 `getrandom` 生成 32 字节随机值（64 位十六进制）；保留配置中的其他键。
   - 写入后需重启采集器生效，提供“重启采集器”按钮：通过 `cmd /C ping ... & start`（使用 `CommandExt::raw_arg` 原样传参，避免 MSVC 引号转义破坏命令）延迟约 2 秒启动新实例，旧实例 400ms 后退出（释放单实例锁与端口）。
2. **连接 HoloCubic 设备**：
   - 用户手动输入设备地址（IP 或 `IP:端口`，默认补 `http://`，仅允许主机/端口字符），点击“检测设备”调用设备 `GET /api/system/fs/stat?path=/sd/apps/trae_monitor/app.info` 与 `config.json`、`main.lua` 的 stat，显示可达性、是否已安装、是否需要更新（`main.lua` 大小与内嵌版本不一致）以及 `config.json` 是否存在。
   - 设备地址保存到 `%LOCALAPPDATA%\com.holocubic.trae-monitor\guide.json`（同时保存三项展示配置）。
3. **推送应用与设备配置**：
   - 应用包 8 个文件在编译期通过 `include_bytes!` 嵌入 exe（`main.lua`、`app.info`、`info.html`、`main.png`、`config.example.json`、`font/zh_cn_12.bin`、`font/zh_cn_16.bin`、`font/OFL-NotoSansCJK.txt`，约 850 KB）。
   - 点击“检查并推送到设备”先调用 `prepare_push` 生成计划：计算本机到设备网卡的本机 IP（UDP connect 选路，不发包），得到采集器地址 `http://<本机IP>:<port>`；若设备已存在 `config.json`，界面展示其大小并让用户选择“覆盖设备 config.json”或“保留现有配置”（用户确认前不写入）。
   - 推送时依次调用 `POST /api/system/fs/mkdir` 确保 `/sd/apps/trae_monitor` 与 `font` 目录存在，再 `PUT /api/system/fs/upload` 上传全部文件（单文件超时 20 秒），最后按用户选择写入或保留 `config.json`。
   - 生成的设备 `config.json`：`base_url` 为采集器局域网地址、`device_token` 为采集器 Token、`refresh_sec=60`、`stale_after_sec=180`、`scroll_sec`/`tips_sec`/`max_items` 取界面三项（范围 1–60 / 1–120 / 0–50）。
   - 设备未开启局域网或缺少 Token 时拒绝推送并提示先完成步骤 01。
4. **重启设备并启动应用**：
   - 实测设备固件无重启接口（`/api/system/reboot`、`/api/system/restart` 均 404）且无文件读取接口（`/api/system/fs/read` 404），因此只展示手动步骤：重启设备 → Launcher 短按 `DOWN` 重新扫描并打开“TRAE社区监控” → 等待首次拉取。
   - 采集器在每次有效 Token 的 `/api/v1/snapshot` 请求时记录最近拉取时间与累计次数（`device_last_pull_at`、`device_pull_count`，内存态）；界面轮询显示最近拉取时间，推送后的新拉取会标记“设备已成功连接并拉取快照”，5 分钟内有拉取则部署状态显示“设备在线”。
5. **启动采集器与收尾**：
   - 展示采集器运行状态，提供“打开社区登录窗口”与“开机自动启动采集器”开关（HKCU `Run` 键值名 `TRAE社区监控`，值为当前 exe 路径）。

失败路径与兜底：设备不可达/超时（6 秒超时提示检查地址与网络）、上传失败（提示具体文件名与错误）、未开启局域网（提示先完成步骤 01）、`config.json` 冲突（用户确认覆盖或保留）、设备未拉取（展示手动步骤与最近拉取时间；保留 `info.html` 手动配置说明）。

约束：不上传任何 Cookie、账号或个人信息（设备仅保存设备 Token 与展示配置）；日志不记录设备 Token 明文；覆盖已有 `config.json` 必须由用户显式确认。

### 开机自启与运行统计（M3 已实现）

- **开机自启**：使用 `winreg` 读写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下名为 `TRAE社区监控` 的字符串值（当前 exe 路径）；管理界面步骤 05 提供开关，非 Windows 平台返回不支持。
- **请求统计**：`RequestMetrics` 统计论坛 HTTP 请求总数、失败数与最近失败时间；公开与私信客户端在 `get_json` 统一埋点，管理界面“论坛请求 总数 / 失败”展示。
- **私信刷新单飞**：`Collector.private_refreshing` 原子标志保证后台循环与手动“检查登录态”不会并发请求论坛；并发调用返回“个人数据正在刷新，请稍候再试”。
- **响应缓存与退避**：继续使用来源失败保留旧值、`stale` 标记、`Retry-After` 与指数退避（30 秒起，上限 15 分钟）；个人数据刷新失败保留上次值。
- **设备拉取记录**：`/api/v1/snapshot` 授权通过且成功返回快照时记录最近拉取时间与累计次数，用于引导流程确认设备已连接。

### 本地界面安全加固

- `app.security.csp` 已由 `null` 改为：`default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src ipc: http://ipc.localhost`，仅允许本地资源、内联样式与 Tauri IPC，不放开远程脚本。
- 托盘菜单不展示账号、通知正文或 Token；登录窗口继续保持无 Tauri IPC 权限。

## 扩展点

- 新数据源：实现来源解析器并合并进 `Snapshot`，不改变设备端协议。
- 新展示布局：v1 不做整页替换/多布局切换；后续版本再扩展布局模块，复用同一快照契约。
- 历史趋势：后续增加 `metric_samples` 与趋势展示，设备端按 `schema_version` 兼容新增字段。
- 多设备配置：同一局域网内不同 HoloCubic 可共用同一 Token；如需隔离，再引入多 Token（不在 MVP）。
- 平台扩展：`auth` 模块按平台适配 Cookie 读取，核心采集与设备端不受影响。

## 待确认设计项

1. ~~**Q-008 单屏布局细节**~~：已在 2026-12-27 确认，见[页面与信息架构](#页面与信息架构2026-12-27-已确认)与 [D-027](05-records.md#决策记录)。
2. ~~**Q-009 活动规则细节**~~：已在 M1 抽样确认并固化，见[采集端规则](#采集端规则m1-抽样后固化)、[D-021/D-022](05-records.md#决策记录) 与 `collector/config.example.toml`。
3. ~~**Q-010 个人点数口径**~~：已在 2026-12-27 确认，见[个人数据与提醒归一化](#个人数据与提醒归一化m1-已实现点数-m2)与 [D-026](05-records.md#决策记录)。
4. ~~**Q-011 M3 引导安装程序细节**~~：已在 2026-12-27 确认并实现：手动输入设备地址 + 自动检测；设备已有 `config.json` 时询问用户是否覆盖；设备无重启接口，引导手动重启并检测设备拉取；M3 展示配置为 `scroll_sec`/`tips_sec`/`max_items` 三项；Windows 对外名称“TRAE社区监控”；见[引导安装程序](#引导安装程序m3-已实现)与 [D-035](05-records.md#决策记录)。
5. 管理界面是否需要中文/英文双语；v1 默认中文。
6. 是否允许手动刷新按键；v1 仅自动刷新，避免与布局按键冲突。
7. 未登录时个人区域是否展示公开用户摘要；v1 不展示，仅显示登录引导。

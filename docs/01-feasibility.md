# 可行性分析

> 状态：已确认（范围）；M0/M1/M2 已完成，M3 未开始  
> 核对日期：2026-12-27

## 结论

**项目可行，但首版（v1）必须包含登录态个人数据与消息提醒，登录态链路是 v1 的硬门槛。**

理由：

1. HoloCubic 官方应用模型支持 Lua 应用、Wi-Fi、HTTP 请求、JSON 解析和 LVGL 界面，且已有通过局域网 HTTP 拉取电脑端数据的官方示例。
2. TRAE 社区基于 Discourse，公开 JSON API 可直接获取话题、统计、分类和用户摘要；登录态接口需要会话 Cookie。
3. 本地采集器使用 Rust + Tauri 2 可以复用系统 WebView 完成登录，并由 Rust 侧完成公开数据、个人数据、提醒和活动统计。
4. 活动识别与统计在采集端基于论坛数据实现，不读取第三方活动看板数据。
5. 最大不确定性集中在“WebView 登录态读取与长期复用”。由于登录态是 v1 必须项，M0 必须先验证该链路；若失败，需要调整登录方案或重新确认范围，不能把纯公开数据版本当作 v1 交付。

推进顺序：

```text
M0 登录态链路 + 设备拉取 + 活动统计规则验证（硬门槛）
        ↓
M1 采集器基础、公开数据、采集端活动统计、本地 API
        ↓
M2 登录态个人数据、消息提醒、HoloCubic 单屏布局（v1 必须）
        ↓
M3 可配置布局、稳定性与 Windows 首版发布
```

## 参考资料与核对结果

### 1. HoloCubic 应用开发资料

来源：[clocteck/holocubic-apps](https://github.com/clocteck/holocubic-apps)（README、README_LUA、README_APP_RELEASE、示例应用）。

已确认的事实：

- 应用以 `package/` 为部署包，复制到设备 `/sd/apps/<app-id>/`，再由 Launcher 扫描加载。
- 应用必需 `app.info` 与入口 Lua 文件；`app.info` 使用 `key = value` 格式，声明 `entry`、`icon`、`kind`、`category`、`catalog_scope`、多语言名称和描述等。
- 应用可使用 `http.get/post/request` 访问外部接口，使用 `sjson` 编解码 JSON，使用 `tmr` 定时器，使用 `key.on` 接收按键，使用 `lv_*`（LVGL）绘制界面。
- 设备支持 `wifi` Station 模式，可通过 `wifi.sta.getip()` 获取 IP。
- 官方示例 `holo_pc_monitor` 面向 320×240 屏幕，直接通过局域网 HTTP 连接电脑端 AIDA64 RemoteSensor，说明“HoloCubic 拉取电脑端本地服务”的链路可行。
- 应用退出需要正确清理定时器、按键回调和网络请求；`README_APP_RELEASE.md` 要求真机验证 HOME 退出和重新打开后的资源释放。
- 发布检查清单要求运行包根目录包含 `info.html` 和原始 `main.png`，`app.info` 填写 `icon = main.png`；多语言、手柄退出、资源相对路径都要核对。
- 真机实测固件 HTTP 接口（2026-12-27，E-020）：
  - 可用：`PUT /api/system/fs/upload?path=...`（上传文件）、`POST /api/system/fs/mkdir?path=...`（创建目录，已存在时幂等返回 ok）、`GET /api/system/fs/list?path=...`、`GET /api/system/fs/stat?path=...`（不存在返回 404 JSON）。
  - 不可用（404）：`/api/system/fs/read`（无法读取设备文件内容）、`/api/system/reboot`、`/api/system/restart`、`/api/system/info`、`/api/system/status`、`/api/system/device`、`/api/system/version`。
  - 因此引导安装程序只能检测文件是否存在/大小、写入文件，无法读取设备现有 `config.json` 内容或调用接口重启；设备配置冲突由“检测存在后询问用户”处理，重启设备与应用启动由用户手动完成。

对设计的约束：

- 设备端只做“拉取 + 按配置展示”，不保存社区账号密码或 Cookie。
- 设备端 JSON 负载要小，由采集器预先聚合和截断。
- 应用要处理断网、超时、服务端未启动、数据过期，并保留最近一次成功数据。
- 屏幕为 320×240，单屏信息密度需要克制；首版采用固定单屏布局 + 区块内逐条滚动，布局与滚动细节已确认，见 [项目计划](02-plan.md#问题与确认状态) Q-008 与 [系统设计](03-design.md#页面与信息架构2026-12-27-已确认)。

### 2. TRAE 社区站点

来源：[forum.trae.cn](https://forum.trae.cn/latest)。

2026-12-27 实测（匿名请求）：

| 接口 | 结果 | 可用字段示例 |
| --- | --- | --- |
| `GET /latest.json` | 200 | `topic_list.topics[]`，每页 30 条；含标题、回复数、浏览、点赞、发帖时间、分类 ID 等 |
| `GET /about.json` | 200 | `about.stats`：主题数、帖子数、用户数、日/周/月活跃用户、点赞数等 |
| `GET /categories.json` | 200 | 分类 ID、名称、层级 |
| `GET /top.json` | 200 | 热门主题列表，结构接近 `latest.json` |
| `GET /u/{username}/summary.json` | 200 | 用户公开摘要：获赞、发赞、发帖数、阅读数、访问天数等 |
| `GET /c/{category_id}.json` | 200 | 分类主题列表；已实测 `29`（福利活动）、`44`（官方训练营）、`4`（官方公告） |
| `GET /search.json?q=...` | 200 | 搜索结果，可用于活动候选发现；需控制频率并验证稳定性 |
| `GET /session/current.json` | 404 | 匿名请求返回 404；登录后返回 `current_user`（M0/M1 已验证） |
| `GET /notifications.json` | 403 | 需要登录态，匿名请求被拒绝（M0/M1 已验证登录后可访问） |
| `GET /leaderboard/1.json`、`?period=daily` | 200 | 匿名返回 `leaderboard`、`users[]`（`username`/`total_score`/`position`）与 `personal`（匿名时为空对象）；登录态个人点数结构待 M2 实测 |

实测样本（仅用于说明字段存在，数值会变化）：`/about.json` 返回 `topics_count=101978`、`posts_count=838976`、`users_count=168723`、`active_users_last_day=1410`；`/c/29.json` 返回“福利活动”分类主题，包含置顶帖、标题中带“已结束/已开奖”等状态词的活动帖。

对设计的约束：

- 公开数据足以支撑社区总览、热门/最新话题、活动候选发现和公开用户摘要。
- 个人通知、未读消息、消息提醒必须依赖登录态，是 v1 必须项。
- 论坛接口可能变更或限流，采集器需要固定 User-Agent、控制频率、处理 429/5xx、缓存最后一次成功结果。

### 3. 第三方活动看板：仅作统计方法参考

来源：[traedemo.lfzy.top/activity-board](https://traedemo.lfzy.top/activity-board/)、`assets/js/data.js`、`assets/js/统计-stats.js`、`assets/js/app.js`。

核对结果：

- 页面数据来自静态脚本 `assets/js/data.js`，不是实时后端 API；2026-12-27 拉取到的快照标注日期为 2026.12.22，包含 100 条人工/AI 整理的活动记录。
- 活动状态口径：优先使用记录中的 `status`（`live` / `upcoming` / `past`）；缺失时先匹配标题/描述中的结束类关键词（如“已结束”“已开奖”“已截止”“活动回顾”“获奖公示”），再按 `start` / `end` 日期与当前时间比较推断。
- 月份归属：从 `start` / `month` / `date` 中提取 `YYYY-MM`，用于按月分组和统计。
- 汇总统计：`all`、`live`、`upcoming`、`past`、`months` 数量；月度活动数量用于“活动脉搏”图，默认展示最近 10 个月。
- 列表排序：置顶优先，其次按“最新”或“热门（views）”排序；支持按状态、年份、月份和关键词过滤。

**用户已确认：不读取、不抓取、不依赖该看板的数据；只参考其统计方法，由采集端基于论坛数据自行采集和统计。**

对设计的约束：

- 采集器不请求 `traedemo.lfzy.top` 的任何数据或脚本。
- 活动候选来自论坛公开接口（分类、置顶、关键词搜索等），由采集端完成去重、分类、状态推断和统计。
- 统计口径要透明、可测试；规则表（分类、关键词、日期解析、状态推断）可配置，并在文档中说明。
- 不复制第三方站点的数据与代码；实现采用独立编写的规则和测试样本。

### 4. Tauri 2 与系统 WebView

来源：[Tauri 2 文档](https://v2.tauri.app/start/)、[Tauri `WebviewWindow` 文档](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html)。

核对结果：

- Tauri 2 使用系统 WebView（Windows 为 WebView2，macOS 为 WKWebView，Linux 为 WebKitGTK），应用不打包完整浏览器内核。
- `tauri::webview::WebviewWindow` 文档提供 `cookies()`，可读取运行时 Cookie 存储中的 Cookie，包括 HttpOnly 与 Secure Cookie。
- 文档同时提示：在 Windows 上，于同步命令或事件处理器中调用 `cookies()` 可能与 WebView2 发生死锁；应使用异步命令或直接使用 WebView2 CookieManager。

对设计的约束：

- v1 只支持 Windows；macOS/Linux 后续兼容，目前没有测试平台，不在 v1 宣称支持。
- 登录窗口与采集核心解耦：WebView 只负责登录和维持会话，采集由 Rust HTTP 客户端完成。
- Cookie 读取必须放在异步路径中验证，不能假设跨平台行为一致。
- 需要验证登录跳转、Cookie 刷新、应用重启后的会话保持、通知/提醒字段，以及 403 后的重新登录流程。

## 技术路径评估

### 路径 A：Tauri 桌面采集器 + Rust 采集 + HoloCubic Lua 应用（采用）

- 登录：系统 WebView 打开 `forum.trae.cn`，用户手动完成登录。
- 采集：Rust 读取 WebView 中 `forum.trae.cn` 的 Cookie，用 `reqwest` 调用论坛 JSON API；公开接口无需 Cookie。
- 统计：Rust 侧基于论坛数据识别活动并计算统计，不读取第三方看板。
- 服务：Rust 内置 HTTP 服务（如 `axum`），只读暴露 `/api/v1/snapshot`。
- 展示：HoloCubic Lua 应用定时 `http.get` 拉取快照，按配置单屏展示并用 LVGL 渲染。

优点：符合原始思路；技术栈统一在 Rust/Tauri；设备端简单；登录态不出本机。  
风险：Windows WebView Cookie 读取与登录流程；论坛登录可能有验证码或 SSO 跳转；会话过期行为需验证。

### 路径 B：浏览器扩展采集 + 本地服务

- 用浏览器扩展在已登录的浏览器页面中读取接口，再通过本地 WebSocket/HTTP 发给采集器。

优点：直接复用用户日常浏览器登录态。  
缺点：需要用户安装扩展并保持浏览器运行；扩展权限和商店发布成本高；与“Tauri 集成系统浏览器内核”的原始设想不一致。

### 路径 C：纯 HTTP 采集，不集成 WebView

- 只采集匿名公开接口，不提供登录态功能。

优点：实现最简单、最稳定。  
缺点：无法获取通知、未读消息等个人数据，不满足 v1 必须项。

**结论：采用路径 A。路径 C 只能作为 M1 的技术中间态，不能作为 v1 交付；路径 B 暂不采用。若 M0 证明路径 A 在 Windows 上无法稳定实现，必须先与用户讨论替代登录方案或调整首版范围。**

## 关键风险与应对

| 风险 | 可能性 | 影响 | 应对 | 验证方式 |
| --- | --- | --- | --- | --- |
| WebView 登录后无法稳定读取 Cookie | 中 | 高（阻断 v1） | 优先验证 Tauri `cookies()`；失败则用 WebView2 CookieManager；仍失败则提出替代登录方案并重新确认范围 | M0 登录验证原型 |
| 登录涉及验证码、短信或 SSO 弹窗 | 中 | 中 | 登录全程交给系统 WebView，由用户手动完成；采集器只检测登录结果 | 真机手动登录验证 |
| 会话过期或接口返回 403 | 高 | 中 | 检测 401/403，标记登录失效，清空个人数据并提示重新登录；公开数据继续 | 清理 Cookie 后回归 |
| 个人提醒字段与接口不一致 | 中 | 中 | M0 实测 `/session/current.json`、`/notifications.json` 字段；未验证字段不进入契约 | M0 契约验证 |
| 论坛接口字段变化 | 中 | 中 | 解析器对缺失字段容错；保存固定样本做契约测试；失败时保留旧公开快照 | 固定样本测试 + 线上巡检 |
| 请求过于频繁被限流 | 中 | 中 | 设置最小轮询间隔、单飞请求、指数退避、遵守 `Retry-After` | 限流模拟 |
| 活动识别规则误判或漏判 | 中 | 中 | 规则透明可配置；候选多来源去重；状态/日期规则有固定测试样本；允许本地覆盖清单 | M1 规则验证与人工抽样 |
| 活动统计口径与用户预期不一致 | 中 | 中 | 统计定义写入设计文档与设备说明；展示口径可追溯 | 设计评审 + 数据核对 |
| HoloCubic 内存或网络受限 | 中 | 中 | 限制负载大小、话题和活动条数；只解析必要字段；超时和退避 | 真机联调与负载测量 |
| 局域网 API 被非授权设备访问 | 低 | 中 | 默认只监听 `127.0.0.1`；开启局域网访问时要求 Token；只提供只读接口 | 安全自查与接口测试 |
| M3 引导安装程序跨设备推送/重启失败 | 中 | 中 | 已实测固件文件接口（`fs/upload`、`fs/mkdir`、`fs/stat` 可用；无重启/读取接口，E-020）；引导界面提供明确失败提示、手动重启步骤与保留配置选项；本机与真机推送及用户真机确认已通过（V-013、V-014），干净 Windows 安装复验待发布前执行（V-012） | M3 真机全流程验证（V-012、V-014） |

## 必须先完成的验证（M0）

### 验证 1：登录态与个人提醒链路（v1 硬门槛）

1. 在 Tauri 2 中打开 `https://forum.trae.cn/` 登录页。
2. 用户手动完成登录，确认页面显示已登录。
3. 异步读取 `forum.trae.cn` 的 Cookie。
4. 用 Rust HTTP 客户端携带这些 Cookie 请求 `/session/current.json` 与 `/notifications.json`，确认返回 200，并记录当前用户信息、未读计数和通知字段。
5. 构造或等待至少一条未读通知，确认能归一化为 `personal.alerts` 所需的标题、类型、时间、话题链接和已读状态。
6. 重启采集器，确认会话仍可用；清理 Cookie 后确认能检测到失效、清空个人数据并提示重新登录。

通过标准：上述步骤全部成功，Cookie 不写入日志或配置文件，个人提醒字段能够落入设计契约。

### 验证 2：HoloCubic 设备拉取

1. 在电脑上启动一个临时只读 HTTP 服务，返回符合设计文档的快照 JSON。
2. 在 HoloCubic 上运行最小 Lua 应用，通过 `http.get` 拉取并 `sjson.decode`。
3. 在 320×240 屏幕上渲染至少一个统计数字、一条话题标题和一条个人提醒。
4. 断开电脑服务，确认应用显示离线/过期状态且不崩溃；恢复服务后自动恢复。

通过标准：真机完成一次拉取、解析、渲染、失败降级和恢复。

### 验证 3：公开数据与活动统计规则

1. 采集 `/about.json`、`/latest.json`、`/categories.json`、`/top.json`，以及活动候选分类（如 `/c/29.json`、`/c/44.json`、`/c/4.json`）。
2. 用采集端规则生成活动候选、状态分类和统计（总数、进行中、即将开始、往期、覆盖月份、月度分布）。
3. 人工抽样核对状态推断与日期归属，记录误判样本并调整规则。
4. 模拟 429、500、超时和非法 JSON，确认保留旧快照并记录健康状态。

通过标准：规则输出可解释、可测试；活动数据全部来自论坛接口；失败时设备仍能拿到最后一次成功快照。

## 明确不做的事

- 不实现论坛发帖、回复、点赞、关注等写操作。
- 不绕过验证码、风控或访问限制。
- 不在设备端保存论坛账号、密码或 Cookie。
- 不读取、不抓取、不依赖第三方活动看板的数据或脚本；只参考其统计方法。
- 不默认把本地服务暴露到公网；局域网访问必须显式开启并带 Token。
- 不在 M0/M1 阶段引入云端中转服务。
- v1 不承诺 macOS/Linux 支持；没有测试平台的系统不做“已支持”声明。

## Go / No-Go 条件

- **Go（v1 可交付）**：登录态链路与个人提醒验证通过；HoloCubic 真机拉取通过；公开数据与采集端活动统计稳定；单屏布局与配置生效。
- **No-Go（v1 阻断）**：登录态链路在 Windows 上无法稳定实现，或无法可靠识别失效/清空个人数据。此时必须提出替代登录方案（例如浏览器扩展路径）或与用户重新确认首版范围，不得静默降级为纯公开数据版本。

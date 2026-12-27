# 可行性分析

> 状态：草案（待评审）  
> 核对日期：2026-12-27

## 结论

**项目可行，建议进入验证与实现阶段。**

理由：

1. HoloCubic 官方应用模型支持 Lua 应用、Wi-Fi、HTTP 请求、JSON 解析和 LVGL 界面，且已有通过局域网 HTTP 拉取电脑端数据的官方示例。
2. TRAE 社区基于 Discourse，公开 JSON API 可直接获取话题、统计、分类和用户摘要；登录态接口需要会话 Cookie。
3. 本地采集器使用 Rust + Tauri 2 可以复用系统 WebView 完成登录，并由 Rust 侧完成采集、清洗、聚合和本地 HTTP 服务。
4. 最大不确定性集中在“WebView 登录态读取与长期复用”，不影响先交付匿名公开数据版本。

建议按以下顺序推进：

```text
公开数据 MVP（低风险，先形成端到端闭环）
        ↓
登录态个人数据（先做验证原型，通过后再纳入正式范围）
        ↓
稳定性、历史趋势与发布体验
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

对设计的约束：

- 设备端只做“拉取 + 展示”，不保存社区账号密码或 Cookie。
- 设备端 JSON 负载要小，由采集器预先聚合和截断。
- 应用要处理断网、超时、服务端未启动、数据过期，并保留最近一次成功数据。
- 屏幕为 320×240，页面信息密度需要克制。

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
| `GET /notifications.json` | 403 | 需要登录态，匿名请求被拒绝 |

实测样本（仅用于说明字段存在，数值会变化）：`/about.json` 返回 `topics_count=101978`、`posts_count=838976`、`users_count=168723`、`active_users_last_day=1410`。

对设计的约束：

- 公开数据足以支撑社区总览、热门/最新话题和公开用户摘要。
- 个人通知、未读消息等需要登录态，必须作为独立验证项。
- 论坛接口可能变更或限流，采集器需要固定 User-Agent、控制频率、处理 429/5xx、缓存最后一次成功结果。

### 3. TRAE 社区活动看板

来源：[traedemo.lfzy.top/activity-board](https://traedemo.lfzy.top/activity-board/)。

核对结果：

- 页面数据来自静态脚本 `assets/js/data.js`，不是实时后端 API。
- 文件内是 `DEFAULT_ACTIVITIES` 数组，字段包括 `id`、`title`、`tag`、`status`（`live` / `upcoming` / `past`）、`desc`、`date`、`start`、`end`、`link`、`location`、`source`、`views`、`posts`、`pinned`、`createdAt` 等。
- 2026-12-27 拉取到的快照标注日期为 2026.12.22，包含 100 条活动记录。
- 该站点是第三方站点，数据由看板后台整理后发布，可能存在滞后、口径差异或不可用。

对设计的约束：

- 活动看板只作为可选数据源和补充信息，论坛接口仍是主数据源。
- 采集器应把活动看板标记为独立来源；该来源失败时不影响社区数据。
- 设备端展示活动信息时应保留来源标识和链接，不把第三方整理结果伪装成官方实时数据。

### 4. Tauri 2 与系统 WebView

来源：[Tauri 2 文档](https://v2.tauri.app/start/)、[Tauri `WebviewWindow` 文档](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html)。

核对结果：

- Tauri 2 使用系统 WebView（Windows 为 WebView2，macOS 为 WKWebView，Linux 为 WebKitGTK），应用不打包完整浏览器内核。
- `tauri::webview::WebviewWindow` 文档提供 `cookies()`，可读取运行时 Cookie 存储中的 Cookie，包括 HttpOnly 与 Secure Cookie。
- 文档同时提示：在 Windows 上，于同步命令或事件处理器中调用 `cookies()` 可能与 WebView2 发生死锁；应使用异步命令或直接使用 WebView2 CookieManager。

对设计的约束：

- 登录窗口与采集核心解耦：WebView 只负责登录和维持会话，采集由 Rust HTTP 客户端完成。
- Cookie 读取必须放在异步路径中验证，不能假设跨平台行为一致。
- 需要验证登录跳转、Cookie 刷新、应用重启后的会话保持，以及 403 后的重新登录流程。

## 技术路径评估

### 路径 A：Tauri 桌面采集器 + Rust 采集 + HoloCubic Lua 应用（推荐）

- 登录：系统 WebView 打开 `forum.trae.cn`，用户手动完成登录。
- 采集：Rust 读取 WebView 中 `forum.trae.cn` 的 Cookie，用 `reqwest` 调用论坛 JSON API；公开接口无需 Cookie。
- 服务：Rust 内置 HTTP 服务（如 `axum`），只读暴露 `/api/v1/snapshot`。
- 展示：HoloCubic Lua 应用定时 `http.get` 拉取快照并用 LVGL 渲染。

优点：符合原始思路；技术栈统一在 Rust/Tauri；设备端简单；登录态不出本机。  
风险：WebView Cookie 跨平台差异；论坛登录流程可能有验证码或 SSO 跳转；需要验证会话过期行为。

### 路径 B：浏览器扩展采集 + 本地服务

- 用浏览器扩展在已登录的浏览器页面中读取接口，再通过本地 WebSocket/HTTP 发给采集器。

优点：直接复用用户日常浏览器登录态。  
缺点：需要用户安装扩展并保持浏览器运行；扩展权限和商店发布成本高；与“Tauri 集成系统浏览器内核”的原始设想不一致。

### 路径 C：纯 HTTP 采集，不集成 WebView

- 只采集匿名公开接口，不提供登录态功能。

优点：实现最简单、最稳定。  
缺点：无法获取通知、未读消息等个人数据；不能完整覆盖“登录后监控”的需求。

**建议：以路径 A 为主，公开数据阶段不依赖登录；路径 C 作为登录验证失败时的降级方案。路径 B 暂不采用。**

## 关键风险与应对

| 风险 | 可能性 | 影响 | 应对 | 验证方式 |
| --- | --- | --- | --- | --- |
| WebView 登录后无法稳定读取 Cookie | 中 | 高 | 优先验证 Tauri `cookies()`；失败则用平台 WebView CookieManager；仍失败则降级为公开数据 | M0 登录验证原型 |
| 登录涉及验证码、短信或 SSO 弹窗 | 中 | 中 | 登录全程交给系统 WebView，由用户手动完成；采集器只检测登录结果 | 真机手动登录验证 |
| 会话过期或接口返回 403 | 高 | 中 | 检测 401/403，标记登录失效，界面提示重新登录；保留公开数据 | 清理 Cookie 后回归 |
| 论坛接口字段变化 | 中 | 中 | 解析器对缺失字段容错；保存原始响应样本做契约测试；失败时保留旧快照 | 固定样本测试 + 线上巡检 |
| 请求过于频繁被限流 | 中 | 中 | 设置最小轮询间隔、单飞请求、指数退避、遵守 `Retry-After` | 压测/限流模拟 |
| 活动看板不可用或口径变化 | 中 | 低 | 作为可选来源；失败不影响主数据；保留来源标识 | 断网/404 模拟 |
| HoloCubic 内存或网络受限 | 中 | 中 | 限制负载大小、话题和活动条数；只解析必要字段；超时和退避 | 真机联调与负载测量 |
| 局域网 API 被非授权设备访问 | 低 | 中 | 默认只监听 `127.0.0.1`；开启局域网访问时要求 Token；只提供只读接口 | 安全自查与接口测试 |
| 第三方站点使用条款或稳定性限制 | 低 | 低 | 控制频率、标注来源；必要时关闭该数据源 | 上线前核对 |

## 必须先完成的验证（M0）

### 验证 1：登录态链路

1. 在 Tauri 2 中打开 `https://forum.trae.cn/` 登录页。
2. 用户手动完成登录，确认页面显示已登录。
3. 异步读取 `forum.trae.cn` 的 Cookie。
4. 用 Rust HTTP 客户端携带这些 Cookie 请求 `/session/current.json` 和 `/notifications.json`，确认返回 200 且包含当前用户信息。
5. 重启采集器，确认会话仍可用；清理 Cookie 后确认能检测到失效并提示重新登录。

通过标准：上述步骤全部成功，且 Cookie 不写入日志或配置文件。

### 验证 2：HoloCubic 设备拉取

1. 在电脑上启动一个临时只读 HTTP 服务，返回符合设计文档的快照 JSON。
2. 在 HoloCubic 上运行最小 Lua 应用，通过 `http.get` 拉取并 `sjson.decode`。
3. 在 320×240 屏幕上渲染至少一个统计数字和一条话题标题。
4. 断开电脑服务，确认应用显示离线/过期状态且不崩溃；恢复服务后自动恢复。

通过标准：真机完成一次拉取、解析、渲染、失败降级和恢复。

### 验证 3：公开数据采集

1. 采集 `/about.json`、`/latest.json`、`/categories.json`、`/top.json`。
2. 归一化为快照 JSON，确认字段完整、大小在预算内。
3. 模拟 429、500、超时和非法 JSON，确认保留旧快照并记录健康状态。

通过标准：连续运行无未处理异常，失败时设备仍能拿到最后一次成功快照。

## 明确不做的事

- 不实现论坛发帖、回复、点赞、关注等写操作。
- 不绕过验证码、风控或访问限制。
- 不在设备端保存论坛账号、密码或 Cookie。
- 不把第三方活动看板作为唯一数据源。
- 不默认把本地服务暴露到公网；局域网访问必须显式开启并带 Token。
- 不在 M0/M1 阶段引入云端中转服务。

## Go / No-Go 条件

- **Go（进入公开数据 MVP）**：HoloCubic 真机拉取验证通过，且公开接口采集稳定。
- **Go（纳入登录态功能）**：登录态链路验证通过，会话可跨重启保持，并能可靠识别失效。
- **No-Go / 降级**：若登录态链路在目标平台无法稳定实现，则产品降级为纯公开数据监控，不阻塞整体交付。

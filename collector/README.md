# collector

HoloCubic TRAE 社区监控采集器（Tauri 2 + Rust + Vite/TypeScript）。

## 当前阶段

M0-A：登录态验证原型。

- “打开社区登录窗口”会创建独立的系统 WebView 窗口并加载 `https://forum.trae.cn/login`。
- “检查登录态”由 Rust 异步读取论坛 Cookie，调用 `/session/current.json` 与 `/notifications.json`，并显示脱敏结果。
- 登录窗口使用独立 WebView2 数据目录并持久化会话；登录窗口关闭后，检查登录态会按需创建同数据目录的隐藏窗口读取 Cookie。
- 登录窗口不授予 Tauri IPC 权限；Cookie 内容不会显示在界面或日志中。

## 运行

在 `collector/` 目录执行：

```pwsh
pnpm install
pnpm tauri dev
```

首次运行需要编译 Rust 依赖。登录窗口打开后，请手动完成 TRAE 社区登录，再回到主窗口点击“检查登录态”。

## 手动验证项

1. 打开登录窗口并完成登录。
2. 主窗口点击“检查登录态”，确认：
   - 显示用户名、信任等级、未读通知、未读私信；
   - `/session/current.json` 与 `/notifications.json` 均返回 200；
   - 验证结果中出现 `sessionKeys`、`notificationKeys`、`alerts` 字段。
3. 关闭并重新启动采集器，不打开登录窗口，直接点击“检查登录态”，确认会话保持（Cookie 来源为 `login`）。
4. 在登录窗口退出社区登录，或在论坛页面使会话失效，再次检查，确认能识别失效。

> 验证结果中只显示字段名和脱敏摘要，不显示 Cookie 值、通知正文或私信内容。

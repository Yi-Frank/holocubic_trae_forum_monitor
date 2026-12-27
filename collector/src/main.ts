import { invoke } from "@tauri-apps/api/core";

type DashboardHealth = {
  status: string;
  lastSuccessAt: string | null;
  stale: boolean;
  forumPublic: string;
  forumPrivate: string;
  errors: string[];
};

type DashboardPersonal = {
  status: string;
  username: string | null;
  trustLevel: number | null;
  unreadNotifications: number | null;
  unreadPrivateMessages: number | null;
  points: number | null;
  todayPoints: number | null;
  likesReceived: number | null;
  likesGiven: number | null;
  postCount: number | null;
  topicCount: number | null;
  daysVisited: number | null;
  checkedAt: string | null;
  alerts: Array<{
    id: number | null;
    type: string;
    title: string;
    topic_id: number | null;
    created_at: string | null;
    read: boolean;
    url: string | null;
  }>;
};

type DashboardStatus = {
  version: string;
  configPath: string;
  dataDir: string;
  bind: string;
  port: number;
  lanEnabled: boolean;
  tokenConfigured: boolean;
  configError: string | null;
  apiError: string | null;
  snapshotReady: boolean;
  generatedAt: string | null;
  community: {
    topics_count: number | null;
    posts_count: number | null;
    users_count: number | null;
    active_users_last_day: number | null;
    posts_last_day: number | null;
  };
  activities: {
    total: number;
    live: number;
    upcoming: number;
    past: number;
    months: number;
  };
  personal: DashboardPersonal;
  health: DashboardHealth;
};

type SessionCheck = {
  ok: boolean;
  stage: string;
  cookieCount: number;
  personalStatus: string;
  username: string | null;
  trustLevel: number | null;
  unreadNotifications: number | null;
  unreadPrivateMessages: number | null;
  alertCount: number;
  message: string;
};

const $ = <T extends HTMLElement>(selector: string): T => {
  const element = document.querySelector<T>(selector);
  if (!element) {
    throw new Error(`Missing element: ${selector}`);
  }
  return element;
};

const collectorPill = $<HTMLSpanElement>("#collector-pill");
const listenAddrEl = $<HTMLElement>("#listen-addr");
const lanModeEl = $<HTMLElement>("#lan-mode");
const tokenStateEl = $<HTMLElement>("#token-state");
const lastSuccessEl = $<HTMLElement>("#last-success");
const publicSourceEl = $<HTMLElement>("#public-source");
const privateSourceEl = $<HTMLElement>("#private-source");
const summaryEl = $<HTMLParagraphElement>("#summary");
const communityTopicsEl = $<HTMLElement>("#community-topics");
const communityActiveEl = $<HTMLElement>("#community-active");
const activityLiveEl = $<HTMLElement>("#activity-live");
const activityPastEl = $<HTMLElement>("#activity-past");
const personalStatusEl = $<HTMLElement>("#personal-status");
const personalUnreadEl = $<HTMLElement>("#personal-unread");
const personalPointsEl = $<HTMLElement>("#personal-points");
const resultEl = $<HTMLPreElement>("#result");
const logEl = $<HTMLDivElement>("#log");
const openLoginBtn = $<HTMLButtonElement>("#open-login");
const checkSessionBtn = $<HTMLButtonElement>("#check-session");
const refreshStatusBtn = $<HTMLButtonElement>("#refresh-status");
const clearLogBtn = $<HTMLButtonElement>("#clear-log");

let statusTimer: number | null = null;

function formatTime(date: Date): string {
  return date.toLocaleTimeString("zh-CN", { hour12: false });
}

function formatValue(value: number | null | undefined): string {
  if (value === null || value === undefined) {
    return "—";
  }
  return value.toLocaleString("zh-CN");
}

function formatTimestamp(value: string | null): string {
  if (!value) {
    return "—";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleString("zh-CN", { hour12: false });
}

function appendLog(message: string, tone: "info" | "ok" | "warn" | "error" = "info") {
  const row = document.createElement("div");
  row.className = `log-row ${tone}`;
  const time = document.createElement("span");
  time.className = "log-time";
  time.textContent = formatTime(new Date());
  const text = document.createElement("span");
  text.className = "log-text";
  text.textContent = message;
  row.append(time, text);
  logEl.append(row);
  logEl.scrollTop = logEl.scrollHeight;
}

function setPill(element: HTMLSpanElement, state: "idle" | "ok" | "warn" | "error", label: string) {
  element.className = `pill ${state}`;
  element.textContent = label;
}

function sourceLabel(value: string): string {
  switch (value) {
    case "ok":
      return "正常";
    case "degraded":
      return "降级";
    case "error":
      return "异常";
    case "disabled":
      return "未启用";
    default:
      return value || "—";
  }
}

function personalStatusLabel(value: string): string {
  switch (value) {
    case "ok":
      return "已登录";
    case "expired":
      return "已失效";
    case "error":
      return "获取异常";
    case "disabled":
      return "未登录";
    default:
      return value || "—";
  }
}

function renderDashboard(status: DashboardStatus) {
  const healthy = status.health.status === "ok" && !status.health.stale;
  if (status.configError || status.apiError) {
    setPill(collectorPill, "error", "配置/接口异常");
  } else if (!status.snapshotReady) {
    setPill(collectorPill, "warn", "等待首次采集");
  } else if (healthy) {
    setPill(collectorPill, "ok", "运行正常");
  } else {
    setPill(collectorPill, "warn", "降级运行");
  }

  listenAddrEl.textContent = `${status.bind}:${status.port}`;
  lanModeEl.textContent = status.lanEnabled ? "已开启" : "仅本机";
  tokenStateEl.textContent = status.tokenConfigured ? "已配置" : "未配置";
  lastSuccessEl.textContent = formatTimestamp(status.health.lastSuccessAt);
  publicSourceEl.textContent = sourceLabel(status.health.forumPublic);
  privateSourceEl.textContent = sourceLabel(status.health.forumPrivate);

  const notes: string[] = [];
  if (status.configError) {
    notes.push(`配置错误：${status.configError}`);
  }
  if (status.apiError) {
    notes.push(`接口错误：${status.apiError}`);
  }
  if (!status.snapshotReady) {
    notes.push("尚未成功生成公开快照；HoloCubic 请求 /api/v1/snapshot 将返回 503。");
  }
  if (status.health.errors.length > 0) {
    notes.push(`最近错误：${status.health.errors.join("；")}`);
  }
  notes.push(`配置：${status.configPath}`);
  summaryEl.textContent = notes.join(" ");

  communityTopicsEl.textContent = `${formatValue(status.community.topics_count)} / ${formatValue(
    status.community.posts_count,
  )}`;
  communityActiveEl.textContent = `${formatValue(status.community.active_users_last_day)} / ${formatValue(
    status.community.posts_last_day,
  )}`;
  activityLiveEl.textContent = `${formatValue(status.activities.total)} / ${formatValue(
    status.activities.live,
  )}`;
  activityPastEl.textContent = `${formatValue(status.activities.past)} / ${formatValue(
    status.activities.months,
  )}`;
  personalStatusEl.textContent = `${personalStatusLabel(status.personal.status)}${
    status.personal.username ? ` · ${status.personal.username}` : ""
  }`;
  personalUnreadEl.textContent = `${formatValue(status.personal.unreadNotifications)} / ${formatValue(
    status.personal.unreadPrivateMessages,
  )}`;
  personalPointsEl.textContent = `${formatValue(status.personal.points)} / ${formatValue(
    status.personal.todayPoints,
  )}`;
  resultEl.textContent = JSON.stringify(status, null, 2);
}

async function refreshDashboard(silent = false) {
  try {
    const status = await invoke<DashboardStatus>("get_dashboard");
    renderDashboard(status);
    if (!silent) {
      appendLog(
        `采集器状态：${status.health.status}，公开来源 ${status.health.forumPublic}，个人来源 ${status.health.forumPrivate}`,
        status.health.status === "ok" ? "ok" : "warn",
      );
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    setPill(collectorPill, "error", "读取失败");
    summaryEl.textContent = `读取采集器状态失败：${message}`;
    if (!silent) {
      appendLog(`读取采集器状态失败：${message}`, "error");
    }
  }
}

async function handleOpenLogin() {
  openLoginBtn.disabled = true;
  try {
    appendLog("正在打开 TRAE 社区登录窗口…");
    await invoke("open_login_window");
    appendLog("登录窗口已打开；完成登录后回到本窗口点击“检查登录态”。", "ok");
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`打开登录窗口失败：${message}`, "error");
  } finally {
    openLoginBtn.disabled = false;
  }
}

async function handleCheckSession() {
  checkSessionBtn.disabled = true;
  try {
    appendLog("正在读取 Cookie 并检查登录态…");
    const result = await invoke<SessionCheck>("check_session");
    appendLog(
      `Cookie ${result.cookieCount} 个；个人状态 ${result.personalStatus}；提醒 ${result.alertCount} 条`,
      result.ok ? "ok" : "warn",
    );
    appendLog(result.message, result.ok ? "ok" : "warn");
    await refreshDashboard(true);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`检查登录态失败：${message}`, "error");
  } finally {
    checkSessionBtn.disabled = false;
  }
}

window.addEventListener("DOMContentLoaded", () => {
  appendLog("M1 采集器控制台已就绪，正在读取状态…");
  openLoginBtn.addEventListener("click", () => {
    void handleOpenLogin();
  });
  checkSessionBtn.addEventListener("click", () => {
    void handleCheckSession();
  });
  refreshStatusBtn.addEventListener("click", () => {
    void refreshDashboard();
  });
  clearLogBtn.addEventListener("click", () => {
    logEl.replaceChildren();
  });
  void refreshDashboard(true);
  statusTimer = window.setInterval(() => {
    void refreshDashboard(true);
  }, 5000);
  window.addEventListener("beforeunload", () => {
    if (statusTimer !== null) {
      window.clearInterval(statusTimer);
    }
  });
});

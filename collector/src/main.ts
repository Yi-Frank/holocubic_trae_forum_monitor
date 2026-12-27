import { invoke } from "@tauri-apps/api/core";

type AlertPreview = {
  id: number | null;
  notificationType: unknown;
  title: string | null;
  topicId: number | null;
  postNumber: number | null;
  createdAt: string | null;
  read: boolean | null;
  url: string | null;
  dataKeys: string[];
};

type SessionCheck = {
  ok: boolean;
  stage: string;
  cookieSource: string;
  cookieCount: number;
  sessionStatus: number | null;
  notificationsStatus: number | null;
  username: string | null;
  name: string | null;
  trustLevel: number | null;
  unreadNotifications: number | null;
  unreadPrivateMessages: number | null;
  notificationCount: number;
  notificationsTotalRows: number | null;
  alerts: AlertPreview[];
  sessionKeys: string[];
  notificationKeys: string[];
  message: string;
};

const $ = <T extends HTMLElement>(selector: string): T => {
  const element = document.querySelector<T>(selector);
  if (!element) {
    throw new Error(`Missing element: ${selector}`);
  }
  return element;
};

const statusPill = $<HTMLSpanElement>("#status-pill");
const usernameEl = $<HTMLElement>("#username");
const trustLevelEl = $<HTMLElement>("#trust-level");
const unreadNotificationsEl = $<HTMLElement>("#unread-notifications");
const unreadPrivateMessagesEl = $<HTMLElement>("#unread-private-messages");
const cookieCountEl = $<HTMLElement>("#cookie-count");
const apiStatusEl = $<HTMLElement>("#api-status");
const summaryEl = $<HTMLParagraphElement>("#summary");
const resultEl = $<HTMLPreElement>("#result");
const logEl = $<HTMLDivElement>("#log");
const openLoginBtn = $<HTMLButtonElement>("#open-login");
const checkSessionBtn = $<HTMLButtonElement>("#check-session");
const clearLogBtn = $<HTMLButtonElement>("#clear-log");

function formatTime(date: Date): string {
  return date.toLocaleTimeString("zh-CN", { hour12: false });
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

function setStatus(state: "idle" | "ok" | "warn" | "error", label: string) {
  statusPill.className = `pill ${state}`;
  statusPill.textContent = label;
}

function resetMetrics() {
  usernameEl.textContent = "—";
  trustLevelEl.textContent = "—";
  unreadNotificationsEl.textContent = "—";
  unreadPrivateMessagesEl.textContent = "—";
  cookieCountEl.textContent = "—";
  apiStatusEl.textContent = "—";
}

function formatApiStatus(result: SessionCheck): string {
  if (result.sessionStatus === null && result.notificationsStatus === null) {
    return "未请求";
  }
  const session = result.sessionStatus === null ? "未请求" : `session ${result.sessionStatus}`;
  const notifications =
    result.notificationsStatus === null
      ? "未请求"
      : `notifications ${result.notificationsStatus}`;
  return `${session} / ${notifications}`;
}

function renderResult(result: SessionCheck) {
  if (result.ok) {
    setStatus("ok", "已登录");
    usernameEl.textContent = result.username ?? "—";
    trustLevelEl.textContent = result.trustLevel === null ? "—" : String(result.trustLevel);
    unreadNotificationsEl.textContent =
      result.unreadNotifications === null ? "—" : String(result.unreadNotifications);
    unreadPrivateMessagesEl.textContent =
      result.unreadPrivateMessages === null ? "—" : String(result.unreadPrivateMessages);
  } else {
    resetMetrics();
    const warn = result.stage === "session" || result.stage === "notifications";
    setStatus(warn ? "warn" : "error", warn ? "未登录/失效" : "未检测到登录态");
  }

  cookieCountEl.textContent = `${result.cookieCount} 个（来源：${result.cookieSource}）`;
  apiStatusEl.textContent = formatApiStatus(result);
  summaryEl.textContent = result.message;
  resultEl.textContent = JSON.stringify(result, null, 2);
}

async function handleOpenLogin() {
  openLoginBtn.disabled = true;
  try {
    appendLog("正在打开 TRAE 社区登录窗口…");
    await invoke("open_login_window");
    appendLog("登录窗口已打开；请完成登录后回到本窗口点击“检查登录态”。", "ok");
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`打开登录窗口失败：${message}`, "error");
    setStatus("error", "打开失败");
    summaryEl.textContent = message;
  } finally {
    openLoginBtn.disabled = false;
  }
}

async function handleCheckSession() {
  checkSessionBtn.disabled = true;
  setStatus("idle", "检测中");
  summaryEl.textContent = "正在读取 Cookie 并请求论坛接口…";
  try {
    appendLog("开始检查登录态…");
    const result = await invoke<SessionCheck>("check_session");
    renderResult(result);
    appendLog(`Cookie 数量：${result.cookieCount}（来源：${result.cookieSource}）`);
    appendLog(result.message, result.ok ? "ok" : "warn");
    if (result.ok) {
      appendLog(
        `已解析通知 ${result.notificationCount} 条；会话字段：${result.sessionKeys.join(", ") || "无"}`,
      );
      appendLog(`通知字段：${result.notificationKeys.join(", ") || "无"}`);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`检查登录态失败：${message}`, "error");
    setStatus("error", "检查失败");
    summaryEl.textContent = message;
    resultEl.textContent = JSON.stringify({ error: message }, null, 2);
  } finally {
    checkSessionBtn.disabled = false;
  }
}

window.addEventListener("DOMContentLoaded", () => {
  resetMetrics();
  appendLog("M0-A 原型已就绪。点击“打开社区登录窗口”开始。");
  openLoginBtn.addEventListener("click", () => {
    void handleOpenLogin();
  });
  checkSessionBtn.addEventListener("click", () => {
    void handleCheckSession();
  });
  clearLogBtn.addEventListener("click", () => {
    logEl.replaceChildren();
  });
});

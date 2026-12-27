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

type RequestMetrics = {
  total: number;
  failed: number;
  lastErrorAt: string | null;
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
  requests: RequestMetrics;
  deviceLastPullAt: string | null;
  devicePullCount: number;
  autostart: boolean;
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

type PlanFile = {
  name: string;
  size: number;
};

type DeployStatus = {
  appVersion: string;
  lanEnabled: boolean;
  tokenConfigured: boolean;
  port: number;
  host: string;
  localIp: string | null;
  scrollSec: number;
  tipsSec: number;
  maxItems: number;
  deviceLastPullAt: string | null;
  devicePullCount: number;
  autostart: boolean;
  appFiles: PlanFile[];
  appTotalBytes: number;
};

type DeviceProbe = {
  host: string;
  baseUrl: string;
  reachable: boolean;
  appInstalled: boolean;
  appOutdated: boolean;
  appSize: number | null;
  configExists: boolean;
  configSize: number | null;
  message: string;
};

type PushPlan = {
  host: string;
  collectorBaseUrl: string;
  device: DeviceProbe;
  files: PlanFile[];
  totalBytes: number;
  scrollSec: number;
  tipsSec: number;
  maxItems: number;
};

type PushReport = {
  host: string;
  uploaded: string[];
  bytesUploaded: number;
  configWritten: boolean;
  configKept: boolean;
  collectorBaseUrl: string;
  message: string;
};

type LanEnableResult = {
  tokenGenerated: boolean;
  restartRequired: boolean;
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
const requestStatsEl = $<HTMLElement>("#request-stats");
const devicePullEl = $<HTMLElement>("#device-pull");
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

const deployPill = $<HTMLSpanElement>("#deploy-pill");
const collectorReadyText = $<HTMLParagraphElement>("#collector-ready-text");
const enableLanBtn = $<HTMLButtonElement>("#enable-lan");
const restartBtn = $<HTMLButtonElement>("#restart-collector");
const lanResultText = $<HTMLParagraphElement>("#lan-result-text");
const hostInput = $<HTMLInputElement>("#device-host");
const detectBtn = $<HTMLButtonElement>("#detect-device");
const probeText = $<HTMLParagraphElement>("#device-probe-text");
const appFilesInfo = $<HTMLSpanElement>("#app-files-info");
const scrollInput = $<HTMLInputElement>("#scroll-sec");
const tipsInput = $<HTMLInputElement>("#tips-sec");
const maxInput = $<HTMLInputElement>("#max-items");
const pushBtn = $<HTMLButtonElement>("#push-device");
const configConflict = $<HTMLDivElement>("#config-conflict");
const configConflictText = $<HTMLParagraphElement>("#config-conflict-text");
const overwriteYesBtn = $<HTMLButtonElement>("#overwrite-yes");
const overwriteNoBtn = $<HTMLButtonElement>("#overwrite-no");
const pushResultText = $<HTMLParagraphElement>("#push-result-text");
const pullStatusText = $<HTMLParagraphElement>("#pull-status-text");
const finishLoginBtn = $<HTMLButtonElement>("#finish-login");
const autostartToggle = $<HTMLInputElement>("#autostart-toggle");

let statusTimer: number | null = null;
let deployStatus: DeployStatus | null = null;
let prefsFilled = false;
let pendingPlan: PushPlan | null = null;
let baselinePullCount = 0;
let pushCompletedAt: string | null = null;

function formatTime(date: Date): string {
  return date.toLocaleTimeString("zh-CN", { hour12: false });
}

function formatValue(value: number | null | undefined): string {
  if (value === null || value === undefined) {
    return "—";
  }
  return value.toLocaleString("zh-CN");
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`;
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

function clampNumber(raw: string, min: number, max: number, fallback: number): number {
  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed)) {
    return fallback;
  }
  return Math.min(max, Math.max(min, parsed));
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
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

function setStepResult(element: HTMLElement, text: string, tone: "idle" | "ok" | "warn" | "error") {
  element.textContent = text;
  element.className = tone === "idle" ? "step-result" : `step-result ${tone}`;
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
  requestStatsEl.textContent = `${formatValue(status.requests.total)} / ${formatValue(
    status.requests.failed,
  )}`;
  requestStatsEl.title = status.requests.lastErrorAt
    ? `最近失败：${formatTimestamp(status.requests.lastErrorAt)}`
    : "尚无失败请求";
  devicePullEl.textContent = `${status.deviceLastPullAt ? formatTimestamp(status.deviceLastPullAt) : "—"} / ${formatValue(
    status.devicePullCount,
  )}`;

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

function renderDeployStatus(status: DeployStatus) {
  deployStatus = status;
  const ready = status.lanEnabled && status.tokenConfigured;
  const lanAddress = status.localIp
    ? `http://${status.localIp}:${status.port}`
    : `http://<本机局域网 IP>:${status.port}`;

  if (ready) {
    setStepResult(
      collectorReadyText,
      `局域网模式已开启，监听 0.0.0.0:${status.port}；本机地址 ${lanAddress}。`,
      "ok",
    );
  } else {
    setStepResult(
      collectorReadyText,
      "尚未开启局域网模式：请点击“启用局域网并生成 Token”，然后点击“重启采集器”使其生效。",
      "warn",
    );
  }
  enableLanBtn.disabled = ready;
  appFilesInfo.textContent = `${status.appFiles.length} 个文件 · ${formatBytes(status.appTotalBytes)} · 应用版本 ${status.appVersion}`;

  if (!prefsFilled) {
    if (status.host) {
      hostInput.value = status.host;
    }
    scrollInput.value = String(status.scrollSec);
    tipsInput.value = String(status.tipsSec);
    maxInput.value = String(status.maxItems);
    prefsFilled = true;
  }

  const lastPull = status.deviceLastPullAt;
  const lastPullMs = lastPull ? Date.parse(lastPull) : Number.NaN;
  const pullRecent = Number.isFinite(lastPullMs) && Date.now() - lastPullMs < 5 * 60 * 1000;
  const pullAfterPush =
    pushCompletedAt !== null &&
    (status.devicePullCount > baselinePullCount ||
      (lastPull !== null && Date.parse(lastPull) >= Date.parse(pushCompletedAt)));

  if (lastPull) {
    const suffix = pullAfterPush ? "；设备已成功连接并拉取快照" : "";
    setStepResult(
      pullStatusText,
      `最近设备拉取：${formatTimestamp(lastPull)}（累计 ${status.devicePullCount} 次）${suffix}`,
      pullAfterPush || pullRecent ? "ok" : "warn",
    );
  } else {
    setStepResult(pullStatusText, "尚未检测到设备拉取", "idle");
  }

  if (ready && pullRecent) {
    setPill(deployPill, "ok", "设备在线");
  } else if (ready) {
    setPill(deployPill, "warn", "等待设备拉取");
  } else {
    setPill(deployPill, "idle", "等待配置");
  }

  autostartToggle.checked = status.autostart;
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
    const message = errorMessage(error);
    setPill(collectorPill, "error", "读取失败");
    summaryEl.textContent = `读取采集器状态失败：${message}`;
    if (!silent) {
      appendLog(`读取采集器状态失败：${message}`, "error");
    }
  }
}

async function refreshDeployStatus(silent = true) {
  try {
    const status = await invoke<DeployStatus>("get_deploy_status");
    renderDeployStatus(status);
  } catch (error) {
    const message = errorMessage(error);
    if (!silent) {
      appendLog(`读取部署引导状态失败：${message}`, "error");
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
    appendLog(`打开登录窗口失败：${errorMessage(error)}`, "error");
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
    appendLog(`检查登录态失败：${errorMessage(error)}`, "error");
  } finally {
    checkSessionBtn.disabled = false;
  }
}

async function handleEnableLan() {
  enableLanBtn.disabled = true;
  try {
    appendLog("正在写入局域网配置并生成设备 Token…");
    const result = await invoke<LanEnableResult>("enable_lan_mode");
    lanResultText.hidden = false;
    setStepResult(lanResultText, result.message, "ok");
    appendLog(result.message, "ok");
    appendLog("请点击“重启采集器”使新配置生效（窗口会自动重新打开）。", "warn");
  } catch (error) {
    lanResultText.hidden = false;
    setStepResult(lanResultText, `启用失败：${errorMessage(error)}`, "error");
    appendLog(`启用局域网模式失败：${errorMessage(error)}`, "error");
  } finally {
    enableLanBtn.disabled = false;
    await refreshDeployStatus();
  }
}

async function handleRestartCollector() {
  restartBtn.disabled = true;
  appendLog("正在重启采集器：约 2 秒后新实例自动启动…", "warn");
  try {
    await invoke("restart_collector");
  } catch (error) {
    restartBtn.disabled = false;
    appendLog(`重启采集器失败：${errorMessage(error)}`, "error");
  }
}

async function handleDetectDevice() {
  const host = hostInput.value.trim();
  if (!host) {
    setStepResult(probeText, "请先填写 HoloCubic 设备地址", "warn");
    return;
  }
  detectBtn.disabled = true;
  try {
    appendLog(`正在检测设备 ${host}…`);
    const probe = await invoke<DeviceProbe>("detect_device", { host });
    setStepResult(
      probeText,
      probe.reachable ? `${probe.message}（${probe.baseUrl}）` : probe.message,
      probe.reachable ? "ok" : "error",
    );
    appendLog(`设备检测：${probe.message}`, probe.reachable ? "ok" : "error");
    if (probe.reachable) {
      hostInput.value = probe.host;
      await refreshDeployStatus();
    }
  } catch (error) {
    setStepResult(probeText, `检测失败：${errorMessage(error)}`, "error");
    appendLog(`检测设备失败：${errorMessage(error)}`, "error");
  } finally {
    detectBtn.disabled = false;
  }
}

async function executePush(plan: PushPlan, overwriteConfig: boolean) {
  pushBtn.disabled = true;
  overwriteYesBtn.disabled = true;
  overwriteNoBtn.disabled = true;
  try {
    appendLog(`正在推送 ${plan.files.length} 个应用文件到 ${plan.host}…`);
    const report = await invoke<PushReport>("push_device_app", {
      host: plan.host,
      overwriteConfig,
      scrollSec: plan.scrollSec,
      tipsSec: plan.tipsSec,
      maxItems: plan.maxItems,
    });
    configConflict.hidden = true;
    pendingPlan = null;
    pushCompletedAt = new Date().toISOString();
    baselinePullCount = deployStatus?.devicePullCount ?? 0;
    setStepResult(
      pushResultText,
      `${report.message}（上传 ${report.uploaded.length} 个文件，${formatBytes(report.bytesUploaded)}；采集器地址 ${report.collectorBaseUrl}）`,
      "ok",
    );
    appendLog(report.message, "ok");
    await refreshDeployStatus();
  } catch (error) {
    const message = errorMessage(error);
    setStepResult(pushResultText, `推送失败：${message}`, "error");
    appendLog(`推送失败：${message}`, "error");
  } finally {
    pushBtn.disabled = false;
    overwriteYesBtn.disabled = false;
    overwriteNoBtn.disabled = false;
  }
}

async function handlePushDevice() {
  const host = hostInput.value.trim();
  if (!host) {
    setStepResult(pushResultText, "请先填写并检测 HoloCubic 设备地址", "warn");
    return;
  }
  if (!deployStatus || !deployStatus.lanEnabled || !deployStatus.tokenConfigured) {
    setStepResult(
      pushResultText,
      "请先在步骤 01 启用局域网模式并重启采集器，再推送设备配置",
      "warn",
    );
    appendLog("采集器尚未开启局域网模式或未配置 Token，无法生成设备配置。", "warn");
    return;
  }
  pushBtn.disabled = true;
  configConflict.hidden = true;
  try {
    const scrollSec = clampNumber(scrollInput.value, 1, 60, 3);
    const tipsSec = clampNumber(tipsInput.value, 1, 120, 10);
    const maxItems = clampNumber(maxInput.value, 0, 50, 0);
    scrollInput.value = String(scrollSec);
    tipsInput.value = String(tipsSec);
    maxInput.value = String(maxItems);

    appendLog("正在检查设备并生成推送计划…");
    const plan = await invoke<PushPlan>("prepare_push", {
      host,
      scrollSec,
      tipsSec,
      maxItems,
    });
    pendingPlan = plan;
    setStepResult(probeText, `${plan.device.message}（${plan.host}）`, "ok");
    if (plan.device.configExists) {
      configConflict.hidden = false;
      configConflictText.textContent = `设备上已存在 config.json（${formatBytes(
        plan.device.configSize ?? 0,
      )}）。是否用采集器生成的配置覆盖？新配置将指向 ${plan.collectorBaseUrl}，展示配置为滚动 ${plan.scrollSec} 秒 / tips ${plan.tipsSec} 秒 / 每区 ${plan.maxItems} 条。`;
      setStepResult(pushResultText, "等待确认是否覆盖设备 config.json", "warn");
      appendLog("设备已存在 config.json，等待确认是否覆盖。", "warn");
      return;
    }
    await executePush(plan, false);
  } catch (error) {
    const message = errorMessage(error);
    setStepResult(pushResultText, `检查失败：${message}`, "error");
    appendLog(`准备推送失败：${message}`, "error");
  } finally {
    pushBtn.disabled = false;
  }
}

async function handleAutostartChange() {
  const enabled = autostartToggle.checked;
  autostartToggle.disabled = true;
  try {
    const actual = await invoke<boolean>("set_autostart", { enabled });
    autostartToggle.checked = actual;
    appendLog(actual ? "已开启开机自启" : "已关闭开机自启", "ok");
  } catch (error) {
    autostartToggle.checked = !enabled;
    appendLog(`设置开机自启失败：${errorMessage(error)}`, "error");
  } finally {
    autostartToggle.disabled = false;
  }
}

window.addEventListener("DOMContentLoaded", () => {
  appendLog("M3 采集器控制台已就绪，正在读取状态…");
  openLoginBtn.addEventListener("click", () => {
    void handleOpenLogin();
  });
  finishLoginBtn.addEventListener("click", () => {
    void handleOpenLogin();
  });
  checkSessionBtn.addEventListener("click", () => {
    void handleCheckSession();
  });
  refreshStatusBtn.addEventListener("click", () => {
    void refreshDashboard();
    void refreshDeployStatus(false);
  });
  clearLogBtn.addEventListener("click", () => {
    logEl.replaceChildren();
  });
  enableLanBtn.addEventListener("click", () => {
    void handleEnableLan();
  });
  restartBtn.addEventListener("click", () => {
    void handleRestartCollector();
  });
  detectBtn.addEventListener("click", () => {
    void handleDetectDevice();
  });
  pushBtn.addEventListener("click", () => {
    void handlePushDevice();
  });
  overwriteYesBtn.addEventListener("click", () => {
    if (pendingPlan) {
      void executePush(pendingPlan, true);
    }
  });
  overwriteNoBtn.addEventListener("click", () => {
    if (pendingPlan) {
      void executePush(pendingPlan, false);
    }
  });
  autostartToggle.addEventListener("change", () => {
    void handleAutostartChange();
  });

  void refreshDashboard(true);
  void refreshDeployStatus();
  statusTimer = window.setInterval(() => {
    void refreshDashboard(true);
    void refreshDeployStatus();
  }, 5000);
  window.addEventListener("beforeunload", () => {
    if (statusTimer !== null) {
      window.clearInterval(statusTimer);
    }
  });
});

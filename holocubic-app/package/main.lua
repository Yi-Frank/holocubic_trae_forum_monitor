-- TRAE Community Monitor for HoloCubic
-- M0-B: minimal single-screen device pull prototype.
-- Data source: local collector / temporary M0-B snapshot server.

local entry = "/sd/apps/trae_monitor/main.lua"
if app and app.current then
  local ok, info = pcall(app.current)
  if ok and type(info) == "table" and type(info.entry) == "string" then
    entry = info.entry
  end
end
local APP_DIR = entry:match("^(.*/)[^/]+$") or "/sd/apps/trae_monitor/"

if _G.__trae_monitor and _G.__trae_monitor.stop then
  pcall(_G.__trae_monitor.stop)
end

local MAIN = (rawget(_G, "LV_PART_MAIN") or 0) | (rawget(_G, "LV_STATE_DEFAULT") or 0)
local ALIGN_LEFT = rawget(_G, "LV_TEXT_ALIGN_LEFT") or 0
local ALIGN_RIGHT = rawget(_G, "LV_TEXT_ALIGN_RIGHT") or 2
local FLAG_SCROLLABLE = rawget(_G, "LV_OBJ_FLAG_SCROLLABLE")
local LONG_CLIP = rawget(_G, "LV_LABEL_LONG_CLIP") or rawget(_G, "LABEL_LONG_CLIP")

local C = {
  bg = 0x0B0F14,
  card = 0x111820,
  border = 0x1F2A37,
  text = 0xE6EDF3,
  muted = 0x8B98A8,
  green = 0x22C55E,
  cyan = 0x38BDF8,
  amber = 0xF59E0B,
  red = 0xEF4444,
}

local state = {
  stopped = false,
  config = nil,
  snapshot = nil,
  last_ok_ms = 0,
  failures = 0,
  inflight = false,
  poll_timer = nil,
  tick_timer = nil,
  fonts = {},
  font = {},
  ui = {},
  status = "init",
}

local function now_ms()
  if type(millis) == "function" then
    local ok, value = pcall(millis)
    if ok and type(value) == "number" then
      return value
    end
  end
  if tmr and tmr.now then
    local ok, value = pcall(tmr.now)
    if ok and type(value) == "number" then
      return math.floor(value / 1000)
    end
  end
  return 0
end

local function exiting()
  if state.stopped then
    return true
  end
  if app and app.exiting then
    local ok, value = pcall(app.exiting)
    if ok and value then
      return true
    end
  end
  return false
end

local function get(root, ...)
  local current = root
  for _, key in ipairs({ ... }) do
    if type(current) ~= "table" then
      return nil
    end
    current = current[key]
  end
  return current
end

local function fmt_int(value)
  if type(value) ~= "number" then
    return "--"
  end
  local text = tostring(math.floor(value))
  local out = text:reverse():gsub("(%d%d%d)", "%1,"):reverse()
  if out:sub(1, 1) == "," then
    out = out:sub(2)
  end
  return out
end

local function truncate_utf8(text, max_chars)
  if type(text) ~= "string" then
    return ""
  end
  if utf8 and utf8.len and utf8.offset then
    local ok, length = pcall(utf8.len, text)
    if ok and length and length > max_chars then
      local pos = utf8.offset(text, max_chars + 1)
      if pos then
        return text:sub(1, pos - 1) .. "…"
      end
    end
  end
  return text
end

local function set_text(label, text)
  if label and lv_label_set_text then
    pcall(lv_label_set_text, label, tostring(text or ""))
  end
end

local function set_color(obj, color)
  if obj and lv_obj_set_style_text_color then
    pcall(lv_obj_set_style_text_color, obj, color, MAIN)
  end
end

local function make_label(parent, text, x, y, width, font, color, align)
  if not lv_label_create then
    return nil
  end
  local label = lv_label_create(parent)
  pcall(lv_obj_set_pos, label, x, y)
  if lv_obj_set_width then
    pcall(lv_obj_set_width, label, width)
  end
  if LONG_CLIP and lv_label_set_long_mode then
    pcall(lv_label_set_long_mode, label, LONG_CLIP)
  end
  pcall(lv_label_set_text, label, tostring(text or ""))
  if lv_obj_set_style_text_color then
    pcall(lv_obj_set_style_text_color, label, color or C.text, MAIN)
  end
  if lv_obj_set_style_text_font and font then
    pcall(lv_obj_set_style_text_font, label, font, MAIN)
  end
  if align and lv_obj_set_style_text_align then
    pcall(lv_obj_set_style_text_align, label, align, MAIN)
  end
  return label
end

local function make_card(parent, x, y, width, height)
  local card = lv_obj_create(parent)
  pcall(lv_obj_set_pos, card, x, y)
  if lv_obj_set_size then
    pcall(lv_obj_set_size, card, width, height)
  else
    pcall(lv_obj_set_width, card, width)
    pcall(lv_obj_set_height, card, height)
  end
  if lv_obj_set_style_bg_color then
    pcall(lv_obj_set_style_bg_color, card, C.card, MAIN)
  end
  if lv_obj_set_style_bg_opa then
    pcall(lv_obj_set_style_bg_opa, card, 255, MAIN)
  end
  if lv_obj_set_style_radius then
    pcall(lv_obj_set_style_radius, card, 8, MAIN)
  end
  if lv_obj_set_style_border_width then
    pcall(lv_obj_set_style_border_width, card, 1, MAIN)
  end
  if lv_obj_set_style_border_color then
    pcall(lv_obj_set_style_border_color, card, C.border, MAIN)
  end
  if lv_obj_set_style_pad_all then
    pcall(lv_obj_set_style_pad_all, card, 0, MAIN)
  end
  if FLAG_SCROLLABLE and lv_obj_clear_flag then
    pcall(lv_obj_clear_flag, card, FLAG_SCROLLABLE)
  end
  return card
end

local function clear_root()
  local root = lv_scr_act()
  if lv_obj_clean then
    pcall(lv_obj_clean, root)
  elseif lv_clear then
    pcall(lv_clear)
  end
  if lv_obj_set_style_bg_color then
    pcall(lv_obj_set_style_bg_color, root, C.bg, MAIN)
  end
  if lv_obj_set_style_bg_opa then
    pcall(lv_obj_set_style_bg_opa, root, 255, MAIN)
  end
  if FLAG_SCROLLABLE and lv_obj_clear_flag then
    pcall(lv_obj_clear_flag, root, FLAG_SCROLLABLE)
  end
  return root
end

local function load_font(relative_path, fallback)
  local path = APP_DIR .. relative_path
  if lv_font_load and file and file.exists and file.exists(path) then
    local ok, handle = pcall(lv_font_load, path)
    if ok and type(handle) == "number" and handle > 0 then
      state.fonts[#state.fonts + 1] = handle
      return handle
    end
  end
  return fallback
end

local function init_fonts()
  local num12 = rawget(_G, "LV_FONT_MONTSERRAT_12") or 12
  local num16 = rawget(_G, "LV_FONT_MONTSERRAT_16") or 16
  local num20 = rawget(_G, "LV_FONT_MONTSERRAT_20") or 20
  state.font = {
    zh12 = load_font("font/zh_cn_12.bin", num12),
    zh16 = load_font("font/zh_cn_16.bin", num16),
    num12 = num12,
    num16 = num16,
    num20 = num20,
  }
end

local function load_config()
  local path = APP_DIR .. "config.json"
  if not (file and file.exists and file.exists(path)) then
    return nil, "未找到 config.json"
  end
  local raw = file.getcontents(path)
  if type(raw) ~= "string" or raw == "" then
    return nil, "config.json 为空"
  end
  local ok, cfg = pcall(sjson.decode, raw)
  if not ok or type(cfg) ~= "table" then
    return nil, "config.json 解析失败"
  end
  if type(cfg.base_url) ~= "string" or cfg.base_url == "" then
    return nil, "config.json 缺少 base_url"
  end
  cfg.base_url = cfg.base_url:gsub("/+$", "")
  cfg.refresh_sec = tonumber(cfg.refresh_sec) or 15
  if cfg.refresh_sec < 5 then
    cfg.refresh_sec = 5
  end
  cfg.stale_after_sec = tonumber(cfg.stale_after_sec) or math.max(cfg.refresh_sec * 3, 30)
  if type(cfg.device_token) ~= "string" then
    cfg.device_token = ""
  end
  return cfg
end

local function set_status(key, text, color)
  state.status = key
  if state.ui and state.ui.status then
    set_text(state.ui.status, text)
    set_color(state.ui.status, color)
  end
end

local function build_setup_screen(message)
  local root = clear_root()
  local f = state.font
  make_label(root, "TRAE 社区监控", 12, 16, 296, f.zh16, C.text, ALIGN_LEFT)
  make_card(root, 12, 52, 296, 122)
  make_label(root, "M0-B 设备拉取验证", 24, 64, 272, f.zh12, C.cyan, ALIGN_LEFT)
  make_label(root, message or "未配置", 24, 86, 272, f.zh12, C.amber, ALIGN_LEFT)
  make_label(root, "请将 config.example.json 复制为 config.json", 24, 112, 272, f.zh12, C.muted, ALIGN_LEFT)
  make_label(root, "并填写 base_url 与 device_token", 24, 130, 272, f.zh12, C.muted, ALIGN_LEFT)
  make_label(root, "HOME 退出", 12, 224, 296, f.zh12, C.muted, ALIGN_LEFT)
end

local function build_ui()
  local root = clear_root()
  local f = state.font
  local ui = {}

  ui.title = make_label(root, "TRAE 社区监控", 12, 8, 180, f.zh16, C.text, ALIGN_LEFT)
  ui.status = make_label(root, "○ 连接中", 208, 10, 100, f.zh12, C.muted, ALIGN_RIGHT)

  local divider = lv_obj_create(root)
  pcall(lv_obj_set_pos, divider, 12, 30)
  if lv_obj_set_size then
    pcall(lv_obj_set_size, divider, 296, 1)
  else
    pcall(lv_obj_set_width, divider, 296)
    pcall(lv_obj_set_height, divider, 1)
  end
  pcall(lv_obj_set_style_bg_color, divider, C.border, MAIN)
  pcall(lv_obj_set_style_bg_opa, divider, 255, MAIN)
  pcall(lv_obj_set_style_border_width, divider, 0, MAIN)
  pcall(lv_obj_set_style_radius, divider, 0, MAIN)
  pcall(lv_obj_set_style_pad_all, divider, 0, MAIN)

  local overview = make_card(root, 12, 36, 296, 48)
  make_label(overview, "主题", 8, 4, 88, f.zh12, C.muted, ALIGN_LEFT)
  ui.topics = make_label(overview, "--", 8, 18, 88, f.num20, C.text, ALIGN_LEFT)
  make_label(overview, "帖子", 108, 4, 88, f.zh12, C.muted, ALIGN_LEFT)
  ui.posts = make_label(overview, "--", 108, 18, 88, f.num20, C.text, ALIGN_LEFT)
  make_label(overview, "日活", 208, 4, 80, f.zh12, C.muted, ALIGN_LEFT)
  ui.active = make_label(overview, "--", 208, 18, 80, f.num20, C.green, ALIGN_LEFT)

  local topic = make_card(root, 12, 88, 296, 52)
  make_label(topic, "最新话题", 8, 4, 120, f.zh12, C.muted, ALIGN_LEFT)
  ui.topic_title = make_label(topic, "等待数据…", 8, 20, 280, f.zh12, C.text, ALIGN_LEFT)
  ui.topic_meta = make_label(topic, "--", 8, 36, 280, f.zh12, C.muted, ALIGN_LEFT)

  local activity = make_card(root, 12, 144, 296, 30)
  ui.activity = make_label(activity, "活动  --", 8, 6, 280, f.zh12, C.cyan, ALIGN_LEFT)

  local personal = make_card(root, 12, 178, 296, 44)
  ui.personal_head = make_label(personal, "个人提醒  --", 8, 4, 280, f.zh12, C.muted, ALIGN_LEFT)
  ui.personal_alert = make_label(personal, "等待数据…", 8, 21, 280, f.zh12, C.text, ALIGN_LEFT)

  ui.footer = make_label(root, "HOME 退出 · 自动刷新", 12, 226, 296, f.zh12, C.muted, ALIGN_LEFT)
  state.ui = ui
end

local function apply_snapshot(doc)
  local ui = state.ui
  if not ui or not ui.topics then
    return
  end

  local stats = get(doc, "community", "stats") or {}
  set_text(ui.topics, fmt_int(stats.topics_count))
  set_text(ui.posts, fmt_int(stats.posts_count))
  set_text(ui.active, fmt_int(stats.active_users_last_day))

  local latest = get(doc, "community", "latest_topics", 1)
  if type(latest) == "table" then
    set_text(ui.topic_title, truncate_utf8(latest.title or "（无标题）", 22))
    local meta = {}
    if type(latest.category) == "string" and latest.category ~= "" then
      meta[#meta + 1] = latest.category
    end
    if type(latest.replies) == "number" then
      meta[#meta + 1] = "回复 " .. tostring(latest.replies)
    end
    if type(latest.views) == "number" then
      meta[#meta + 1] = "浏览 " .. tostring(latest.views)
    end
    set_text(ui.topic_meta, #meta > 0 and table.concat(meta, " · ") or "暂无话题信息")
  else
    set_text(ui.topic_title, "暂无最新话题")
    set_text(ui.topic_meta, "--")
  end

  local act_stats = get(doc, "activities", "stats") or {}
  local monthly = get(doc, "activities", "monthly")
  local month_count = 0
  if type(monthly) == "table" and type(monthly[#monthly]) == "table" then
    month_count = tonumber(monthly[#monthly].count) or 0
  end
  set_text(
    ui.activity,
    string.format(
      "活动  进行中 %s · 往期 %s · 本月 %d",
      tostring(act_stats.live or 0),
      tostring(act_stats.past or 0),
      month_count
    )
  )

  local personal = get(doc, "personal") or {}
  local pstatus = personal.status or "disabled"
  local head = "个人提醒  未登录"
  local alert_text = "在电脑端完成登录后显示提醒"
  if pstatus == "ok" then
    head = string.format(
      "个人提醒  未读 %s · 私信 %s",
      tostring(personal.unread_notifications or 0),
      tostring(personal.unread_private_messages or 0)
    )
    alert_text = "暂无新提醒"
    local alert = get(personal, "alerts", 1)
    if type(alert) == "table" and type(alert.title) == "string" and alert.title ~= "" then
      alert_text = truncate_utf8(alert.title, 26)
    end
  elseif pstatus == "expired" then
    head = "个人提醒  登录已失效"
    alert_text = "请在电脑端重新登录"
  elseif pstatus == "error" then
    head = "个人提醒  获取异常"
    alert_text = "提醒接口暂不可用"
  end
  set_text(ui.personal_head, head)
  set_text(ui.personal_alert, alert_text)
end

local schedule_poll
local handle_failure
local handle_response
local request_snapshot

schedule_poll = function(delay_ms)
  if exiting() then
    return
  end
  if state.poll_timer then
    pcall(function()
      state.poll_timer:unregister()
    end)
    state.poll_timer = nil
  end
  if not (tmr and tmr.create) then
    return
  end
  state.poll_timer = tmr.create()
  state.poll_timer:alarm(delay_ms, tmr.ALARM_SINGLE, function()
    state.poll_timer = nil
    if not exiting() then
      request_snapshot()
    end
  end)
end

handle_failure = function(reason)
  state.failures = state.failures + 1
  if state.snapshot then
    set_status("stale", "● 已过期", C.amber)
  else
    set_status("offline", "● 离线", C.red)
  end
  local base = state.config and state.config.refresh_sec or 15
  local delay = base
  if state.failures == 2 then
    delay = math.max(base * 2, 30)
  elseif state.failures >= 3 then
    delay = math.max(base * 4, 60)
  end
  if state.ui and state.ui.footer then
    set_text(state.ui.footer, string.format("HOME 退出 · %d 秒后重试", delay))
  end
  if reason then
    print("[trae-monitor] request failed:", reason)
  end
  schedule_poll(delay * 1000)
end

handle_response = function(code, body)
  if code ~= 200 or type(body) ~= "string" or body == "" then
    handle_failure("HTTP " .. tostring(code))
    return
  end
  local ok, doc = pcall(sjson.decode, body)
  if not ok or type(doc) ~= "table" then
    handle_failure("JSON parse error")
    return
  end
  if doc.schema_version ~= 1 then
    handle_failure("schema_version unsupported")
    return
  end
  state.snapshot = doc
  state.last_ok_ms = now_ms()
  state.failures = 0
  apply_snapshot(doc)
  set_status("online", "● 在线", C.green)
  if state.ui and state.ui.footer then
    set_text(state.ui.footer, string.format("HOME 退出 · 每 %d 秒刷新", state.config.refresh_sec))
  end
  schedule_poll(state.config.refresh_sec * 1000)
end

request_snapshot = function()
  if exiting() or state.inflight then
    return
  end
  state.inflight = true
  local headers = { ["Accept"] = "application/json" }
  if state.config.device_token and state.config.device_token ~= "" then
    headers["X-Device-Token"] = state.config.device_token
  end
  local url = state.config.base_url .. "/api/v1/snapshot"
  local ok, err = pcall(function()
    http.get(url, { headers = headers, timeout = 5000 }, function(code, body)
      state.inflight = false
      if exiting() then
        return
      end
      handle_response(code, body)
    end)
  end)
  if not ok then
    state.inflight = false
    handle_failure(tostring(err))
  end
end

local function start_tick()
  if not (tmr and tmr.create) then
    return
  end
  state.tick_timer = tmr.create()
  state.tick_timer:alarm(1000, tmr.ALARM_AUTO, function()
    if exiting() or not state.snapshot or state.last_ok_ms <= 0 then
      return
    end
    local stale_ms = (state.config.stale_after_sec or 45) * 1000
    if now_ms() - state.last_ok_ms > stale_ms then
      set_status("stale", "● 已过期", C.amber)
    end
  end)
end

local function stop()
  if state.stopped then
    return
  end
  state.stopped = true
  for _, name in ipairs({ "poll_timer", "tick_timer" }) do
    local timer = state[name]
    if timer then
      pcall(function()
        timer:unregister()
      end)
    end
    state[name] = nil
  end
  if key and key.off then
    pcall(key.off)
  end
  if lv_font_free then
    for _, handle in ipairs(state.fonts) do
      pcall(lv_font_free, handle)
    end
  end
  state.fonts = {}
end

_G.__trae_monitor = { stop = stop }

if key and key.on and key.HOME then
  key.on(key.HOME, function(evt_type)
    if evt_type == key.SHORT then
      stop()
      if app and app.exit then
        app.exit()
      end
    end
  end)
end

local function main()
  if not lv_scr_act or not lv_label_create then
    return
  end
  init_fonts()

  local cfg, config_err = load_config()
  if not cfg then
    build_setup_screen(config_err)
    return
  end
  if not http or not http.get then
    build_setup_screen("缺少 http 模块")
    return
  end
  if not tmr or not tmr.create then
    build_setup_screen("缺少 tmr 模块")
    return
  end

  state.config = cfg
  build_ui()
  start_tick()
  request_snapshot()
end

main()

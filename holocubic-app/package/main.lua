-- TRAE Community Monitor for HoloCubic
-- M2: fixed single-screen layout.
-- Data source: local collector /api/v1/snapshot.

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

-- 默认展示节奏；可在 config.json 中通过 scroll_sec / tips_sec / max_items 覆盖。
local DEFAULT_SCROLL_SEC = 3
local DEFAULT_TIPS_SEC = 10
local DEFAULT_MAX_ITEMS = 0

local C = {
  bg = 0x080D1A,
  card = 0x101B2E,
  border = 0x263B5E,
  text = 0xF2F7FF,
  muted = 0x9FB0C8,
  green = 0x2BE08F,
  cyan = 0x3CCBFF,
  amber = 0xFFB224,
  red = 0xFF5A5A,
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
  scroll_timer = nil,
  tips_timer = nil,
  fonts = {},
  font = {},
  ui = {},
  status = "init",
  lists = {
    topics = {},
    activities = {},
    topic_index = 0,
    activity_index = 0,
  },
  tips = {
    items = {},
    index = 0,
  },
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

-- 数字统一使用紧凑表示（k/m），保证在 320×240 屏幕上完整显示。
local function fmt_compact(value)
  if type(value) ~= "number" then
    return "--"
  end
  value = math.floor(value)
  if value < 1000 then
    return tostring(value)
  end
  local unit
  local suffix
  if value >= 1000000 then
    unit = value / 1000000
    suffix = "m"
  else
    unit = value / 1000
    if unit >= 999.5 then
      return "1m"
    end
    suffix = "k"
  end
  if unit < 10 then
    local rounded = math.floor(unit * 10 + 0.5) / 10
    if rounded >= 10 then
      return string.format("%.0f%s", math.floor(rounded + 0.5), suffix)
    end
    local text = string.format("%.1f", rounded)
    text = text:gsub("%.0$", "")
    return text .. suffix
  end
  return string.format("%.0f%s", math.floor(unit + 0.5), suffix)
end

-- 手动按 UTF-8 首字节拆分字符，不依赖固件是否提供 Lua utf8 库。
local function split_chars(text)
  local chars = {}
  local index = 1
  local length = #text
  while index <= length do
    local byte = string.byte(text, index) or 0
    local char_len = 1
    if byte >= 240 then
      char_len = 4
    elseif byte >= 224 then
      char_len = 3
    elseif byte >= 192 then
      char_len = 2
    end
    if index + char_len - 1 > length then
      char_len = 1
    end
    chars[#chars + 1] = string.sub(text, index, index + char_len - 1)
    index = index + char_len
  end
  return chars
end

-- 按 zh_cn_12.bin 的真实字宽估算：CJK 约 12px，ASCII 约 7px，空格 3px。
local function char_px(ch)
  if #ch > 1 then
    return 12
  end
  local byte = string.byte(ch, 1) or 0
  if byte < 128 then
    if ch == " " then
      return 3
    end
    if ch == "." or ch == "," or ch == ":" or ch == ";" or ch == "!" or ch == "'" then
      return 4
    end
    if ch == "/" or ch == "(" or ch == ")" or ch == "-" or ch == "[" or ch == "]" then
      return 5
    end
    if ch == "m" or ch == "M" or ch == "W" or ch == "w" then
      return 11
    end
    if ch >= "A" and ch <= "Z" then
      return 8
    end
    return 7
  end
  return 12
end

local function text_px(text)
  local width = 0
  for _, ch in ipairs(split_chars(text)) do
    width = width + char_px(ch)
  end
  return width
end

local function fit_width(text, max_px)
  if type(text) ~= "string" then
    return ""
  end
  local out = {}
  local width = 0
  for _, ch in ipairs(split_chars(text)) do
    local char_width = char_px(ch)
    if width + char_width > max_px then
      while #out > 0 and out[#out] == " " do
        out[#out] = nil
      end
      while width > max_px - 12 and #out > 0 do
        local removed = table.remove(out)
        width = width - char_px(removed)
      end
      out[#out + 1] = "…"
      break
    end
    out[#out + 1] = ch
    width = width + char_width
  end
  return table.concat(out)
end

local function tokenize(text)
  local tokens = {}
  local word = nil
  for _, ch in ipairs(split_chars(text)) do
    local byte = string.byte(ch, 1) or 0
    local is_word = byte < 128
      and ((ch >= "0" and ch <= "9") or (ch >= "A" and ch <= "Z") or (ch >= "a" and ch <= "z"))
    if is_word then
      if word then
        word[#word + 1] = ch
      else
        word = { ch }
      end
    else
      if word then
        tokens[#tokens + 1] = table.concat(word)
        word = nil
      end
      tokens[#tokens + 1] = ch
    end
  end
  if word then
    tokens[#tokens + 1] = table.concat(word)
  end
  return tokens
end

-- 按真实像素宽度换行，最多 max_lines 行；ASCII 单词尽量不拆开。
local function wrap_lines_px(text, max_px, max_lines)
  if type(text) ~= "string" then
    return ""
  end
  max_lines = max_lines or 4
  local tokens = tokenize(text:gsub("%s+", " "))
  local lines = { { parts = {}, width = 0 } }
  local line_index = 1
  local truncated = false
  local function new_line()
    if line_index >= max_lines then
      return false
    end
    line_index = line_index + 1
    lines[line_index] = { parts = {}, width = 0 }
    return true
  end
  local function append_piece(piece)
    local line = lines[line_index]
    line.parts[#line.parts + 1] = piece
    line.width = line.width + text_px(piece)
  end
  for _, token in ipairs(tokens) do
    local token_width = text_px(token)
    local line = lines[line_index]
    if token == " " then
      if line.width > 0 and line.width + token_width <= max_px then
        append_piece(token)
      end
    elseif line.width + token_width <= max_px then
      append_piece(token)
    else
      if line.width > 0 then
        local last = line.parts[#line.parts]
        if last == " " then
          line.parts[#line.parts] = nil
          line.width = line.width - 3
        end
        if not new_line() then
          truncated = true
          break
        end
        line = lines[line_index]
      end
      if token_width <= max_px then
        append_piece(token)
      else
        for _, ch in ipairs(split_chars(token)) do
          local char_width = char_px(ch)
          if line.width + char_width > max_px and line.width > 0 then
            if not new_line() then
              truncated = true
              break
            end
            line = lines[line_index]
          end
          append_piece(ch)
        end
        if truncated then
          break
        end
      end
    end
  end
  local out = {}
  for index = 1, #lines do
    local line_text = table.concat(lines[index].parts)
    if index == #lines and truncated then
      local line_parts = lines[index].parts
      local width = lines[index].width
      while width > max_px - 12 and #line_parts > 0 do
        local removed = table.remove(line_parts)
        width = width - text_px(removed)
      end
      while #line_parts > 0 and line_parts[#line_parts] == " " do
        line_parts[#line_parts] = nil
      end
      line_text = table.concat(line_parts) .. "…"
    end
    out[#out + 1] = line_text
  end
  return table.concat(out, "\n")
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

local function make_label(parent, text, x, y, width, font, color, align, long_mode, height)
  if not lv_label_create then
    return nil
  end
  local label = lv_label_create(parent)
  pcall(lv_obj_set_pos, label, x, y)
  if lv_obj_set_width then
    pcall(lv_obj_set_width, label, width)
  end
  if height and lv_obj_set_height then
    pcall(lv_obj_set_height, label, height)
  end
  if long_mode == nil then
    long_mode = LONG_CLIP
  end
  if long_mode and lv_label_set_long_mode then
    pcall(lv_label_set_long_mode, label, long_mode)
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
  state.font = {
    zh12 = load_font("font/zh_cn_12.bin", num12),
    zh16 = load_font("font/zh_cn_16.bin", num16),
    num16 = num16,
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
  cfg.scroll_sec = math.floor(tonumber(cfg.scroll_sec) or DEFAULT_SCROLL_SEC)
  if cfg.scroll_sec < 1 then
    cfg.scroll_sec = 1
  elseif cfg.scroll_sec > 60 then
    cfg.scroll_sec = 60
  end
  cfg.tips_sec = math.floor(tonumber(cfg.tips_sec) or DEFAULT_TIPS_SEC)
  if cfg.tips_sec < 1 then
    cfg.tips_sec = 1
  elseif cfg.tips_sec > 120 then
    cfg.tips_sec = 120
  end
  cfg.max_items = math.floor(tonumber(cfg.max_items) or DEFAULT_MAX_ITEMS)
  if cfg.max_items < 0 then
    cfg.max_items = 0
  elseif cfg.max_items > 50 then
    cfg.max_items = 50
  end
  return cfg
end

-- max_items = 0 表示不限制，取快照返回的全部条目。
local function limit_items(list, max_items)
  if type(max_items) ~= "number" or max_items <= 0 or #list <= max_items then
    return list
  end
  local trimmed = {}
  for index = 1, max_items do
    trimmed[index] = list[index]
  end
  return trimmed
end

local function set_status(key, text, color)
  state.status = key
  if state.ui and state.ui.status then
    set_text(state.ui.status, text)
    set_color(state.ui.status, color)
  end
end

local function render_tip()
  if not (state.ui and state.ui.footer) then
    return
  end
  local items = state.tips.items
  if #items == 0 then
    set_text(state.ui.footer, "HOME 退出")
    return
  end
  state.tips.index = state.tips.index % #items
  set_text(state.ui.footer, fit_width(items[state.tips.index + 1], 228))
end

local function set_tips(items)
  state.tips.items = items or {}
  if #state.tips.items > 0 then
    state.tips.index = state.tips.index % #state.tips.items
  else
    state.tips.index = 0
  end
  render_tip()
end

local function advance_tip()
  local items = state.tips.items
  if #items <= 1 then
    return
  end
  state.tips.index = (state.tips.index + 1) % #items
  render_tip()
end

local function clamp_index(index, count)
  if count <= 0 then
    return 0
  end
  if index < 0 then
    return 0
  end
  if index >= count then
    return count - 1
  end
  return index
end

local function collect_activities(doc)
  local list = {}
  local act = get(doc, "activities") or {}
  if type(act.live) == "table" then
    for _, item in ipairs(act.live) do
      if type(item) == "table" then
        list[#list + 1] = item
      end
    end
  end
  return list
end

local function render_topic_item()
  local ui = state.ui
  if not (ui and ui.topic_title) then
    return
  end
  local items = state.lists.topics
  local count = #items
  if count == 0 then
    set_text(ui.topic_head, "最新话题")
    set_text(ui.topic_title, "暂无最新话题")
    set_text(ui.topic_meta, "--")
    return
  end
  state.lists.topic_index = clamp_index(state.lists.topic_index, count)
  local item = items[state.lists.topic_index + 1]
  if type(item) ~= "table" then
    set_text(ui.topic_head, "最新话题")
    set_text(ui.topic_title, "暂无最新话题")
    set_text(ui.topic_meta, "--")
    return
  end
  set_text(ui.topic_head, string.format("最新话题 %d/%d", state.lists.topic_index + 1, count))
  set_text(ui.topic_title, wrap_lines_px(item.title or "（无标题）", 136, 4))
  local meta = {}
  if type(item.category) == "string" and item.category ~= "" then
    meta[#meta + 1] = item.category
  end
  if type(item.views) == "number" then
    meta[#meta + 1] = "浏览 " .. fmt_compact(item.views)
  end
  set_text(ui.topic_meta, #meta > 0 and fit_width(table.concat(meta, " · "), 136) or "--")
end

local function render_activity_item()
  local ui = state.ui
  if not (ui and ui.activity_title) then
    return
  end
  local items = state.lists.activities
  local count = #items
  if count == 0 then
    set_text(ui.activity_title, "暂无进行中活动")
    set_text(ui.activity_meta, "--")
    return
  end
  state.lists.activity_index = clamp_index(state.lists.activity_index, count)
  local item = items[state.lists.activity_index + 1]
  if type(item) ~= "table" then
    set_text(ui.activity_title, "暂无进行中活动")
    set_text(ui.activity_meta, "--")
    return
  end
  set_text(ui.activity_title, wrap_lines_px(item.title or "（无标题）", 136, 4))
  local meta = {}
  if type(item.views) == "number" then
    meta[#meta + 1] = "浏览 " .. fmt_compact(item.views)
  end
  if type(item["end"]) == "string" and #item["end"] >= 10 then
    meta[#meta + 1] = "至 " .. item["end"]:sub(6)
  end
  set_text(ui.activity_meta, #meta > 0 and fit_width(table.concat(meta, " · "), 136) or "进行中")
end

local function advance_lists()
  local topics = state.lists.topics
  if #topics > 1 then
    state.lists.topic_index = (state.lists.topic_index + 1) % #topics
    render_topic_item()
  end
  local acts = state.lists.activities
  if #acts > 1 then
    state.lists.activity_index = (state.lists.activity_index + 1) % #acts
    render_activity_item()
  end
end

local function render_personal(doc)
  local ui = state.ui
  if not (ui and ui.points_value) then
    return
  end
  local personal = get(doc, "personal") or {}
  local pstatus = personal.status or "disabled"
  if pstatus == "disabled" or pstatus == "expired" then
    set_text(ui.points_value, "--")
    set_text(ui.today_value, "--")
    set_color(ui.points_value, C.muted)
    set_color(ui.today_value, C.muted)
    set_text(ui.unread_label, "")
    set_text(ui.unread_value, "")
    set_text(ui.pm_label, "")
    set_text(ui.pm_value, "")
    if pstatus == "expired" then
      set_text(ui.personal_hint, "登录已失效\n请在电脑端重新登录")
      set_color(ui.personal_hint, C.amber)
    else
      set_text(ui.personal_hint, "未登录\n请在电脑端登录社区")
      set_color(ui.personal_hint, C.muted)
    end
    return
  end

  set_text(ui.personal_hint, "")
  local points = personal.points
  local today_points = personal.today_points
  set_text(ui.points_value, fmt_compact(points))
  set_text(ui.today_value, fmt_compact(today_points))
  set_color(ui.points_value, type(points) == "number" and C.cyan or C.muted)
  set_color(ui.today_value, type(today_points) == "number" and C.green or C.muted)

  local unread = personal.unread_notifications
  local pm = personal.unread_private_messages
  set_text(ui.unread_label, "未读")
  set_text(ui.pm_label, "私信")
  set_text(ui.unread_value, fmt_compact(unread))
  set_text(ui.pm_value, fmt_compact(pm))
  set_color(ui.unread_value, (type(unread) == "number" and unread > 0) and C.red or C.muted)
  set_color(ui.pm_value, (type(pm) == "number" and pm > 0) and C.red or C.muted)
end

local function update_tips(doc)
  local refresh = (state.config and state.config.refresh_sec) or 15
  local items = { "HOME 退出", string.format("每 %d 秒刷新", refresh) }
  local pstatus = get(doc, "personal", "status") or "disabled"
  if pstatus == "expired" then
    items[#items + 1] = "登录已失效，请在电脑端重新登录"
  elseif pstatus == "disabled" then
    items[#items + 1] = "在电脑端登录社区可查看个人点数与未读"
  elseif pstatus == "error" then
    items[#items + 1] = "个人数据获取异常，显示上次数据"
  end
  set_tips(items)
end

local function build_setup_screen(message)
  local root = clear_root()
  local f = state.font
  make_label(root, "TRAE社区监控", 12, 16, 296, f.zh16, C.text, ALIGN_LEFT)
  make_card(root, 12, 52, 296, 122)
  make_label(root, "设备配置", 24, 64, 272, f.zh12, C.cyan, ALIGN_LEFT)
  make_label(root, message or "未配置", 24, 86, 272, f.zh12, C.amber, ALIGN_LEFT)
  make_label(root, "请将 config.example.json 复制为 config.json", 24, 112, 272, f.zh12, C.muted, ALIGN_LEFT)
  make_label(root, "并填写 base_url 与 device_token", 24, 130, 272, f.zh12, C.muted, ALIGN_LEFT)
  make_label(root, "HOME 退出", 12, 224, 296, f.zh12, C.muted, ALIGN_LEFT)
end

local function build_ui()
  local root = clear_root()
  local f = state.font
  local ui = {}

  local stats = make_card(root, 12, 8, 296, 26)
  make_label(stats, "主题/帖子", 6, 5, 56, f.zh12, C.muted, ALIGN_LEFT)
  ui.stats_topics = make_label(stats, "--/--", 68, 3, 136, f.num16, C.cyan, ALIGN_LEFT)
  make_label(stats, "日活", 212, 5, 24, f.zh12, C.muted, ALIGN_LEFT)
  ui.stats_active = make_label(stats, "--", 242, 3, 46, f.num16, C.green, ALIGN_LEFT)

  local topic = make_card(root, 12, 40, 144, 118)
  ui.topic_head = make_label(topic, "最新话题", 8, 4, 128, f.zh12, C.cyan, ALIGN_LEFT)
  ui.topic_title = make_label(topic, "等待数据…", 3, 22, 138, f.zh12, C.text, ALIGN_LEFT, LONG_CLIP, 64)
  ui.topic_meta = make_label(topic, "--", 3, 92, 138, f.zh12, C.muted, ALIGN_LEFT, LONG_CLIP, 16)

  local activity = make_card(root, 164, 40, 144, 118)
  ui.activity_head = make_label(activity, "活动", 8, 4, 128, f.zh12, C.cyan, ALIGN_LEFT)
  ui.activity_title = make_label(activity, "等待数据…", 3, 22, 138, f.zh12, C.text, ALIGN_LEFT, LONG_CLIP, 64)
  ui.activity_meta = make_label(activity, "--", 3, 92, 138, f.zh12, C.muted, ALIGN_LEFT, LONG_CLIP, 16)

  local points = make_card(root, 12, 164, 144, 44)
  make_label(points, "个人点数", 8, 4, 60, f.zh12, C.muted, ALIGN_LEFT)
  ui.points_value = make_label(points, "--", 70, 2, 66, f.num16, C.muted, ALIGN_LEFT)
  make_label(points, "今日点数", 8, 24, 60, f.zh12, C.muted, ALIGN_LEFT)
  ui.today_value = make_label(points, "--", 70, 22, 66, f.num16, C.muted, ALIGN_LEFT)

  local unread = make_card(root, 164, 164, 144, 44)
  ui.unread_label = make_label(unread, "未读", 8, 4, 40, f.zh12, C.muted, ALIGN_LEFT)
  ui.unread_value = make_label(unread, "--", 52, 0, 80, f.num16, C.muted, ALIGN_LEFT)
  ui.pm_label = make_label(unread, "私信", 8, 24, 40, f.zh12, C.muted, ALIGN_LEFT)
  ui.pm_value = make_label(unread, "--", 52, 20, 80, f.num16, C.muted, ALIGN_LEFT)
  ui.personal_hint = make_label(unread, "", 8, 6, 128, f.zh12, C.muted, ALIGN_LEFT, LONG_CLIP, 38)

  ui.footer = make_label(root, "HOME 退出", 12, 216, 232, f.zh12, C.muted, ALIGN_LEFT)
  ui.status = make_label(root, "连接中", 252, 216, 56, f.zh12, C.muted, ALIGN_RIGHT)
  state.ui = ui
  set_tips({ "HOME 退出", "正在连接采集器…" })
end

local function apply_snapshot(doc)
  local ui = state.ui
  if not (ui and ui.stats_topics) then
    return
  end

  local stats = get(doc, "community", "stats") or {}
  local topics_text = string.format("%s/%s", fmt_compact(stats.topics_count), fmt_compact(stats.posts_count))
  local active_text = fmt_compact(stats.active_users_last_day)
  set_text(ui.stats_topics, topics_text)
  set_text(ui.stats_active, active_text)

  local max_items = (state.config and state.config.max_items) or DEFAULT_MAX_ITEMS
  local topics = get(doc, "community", "latest_topics")
  state.lists.topics = limit_items(type(topics) == "table" and topics or {}, max_items)
  state.lists.activities = limit_items(collect_activities(doc), max_items)
  state.lists.topic_index = clamp_index(state.lists.topic_index, #state.lists.topics)
  state.lists.activity_index = clamp_index(state.lists.activity_index, #state.lists.activities)
  render_topic_item()
  render_activity_item()

  local act_stats = get(doc, "activities", "stats") or {}
  set_text(
    ui.activity_head,
    string.format("活动 进行中 %d", tonumber(act_stats.live) or 0)
  )

  render_personal(doc)
  update_tips(doc)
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
  set_tips({ "HOME 退出", string.format("%d 秒后重试", delay) })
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
  set_status("online", "● 正常", C.green)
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

local function start_scroll_timer()
  if not (tmr and tmr.create) then
    return
  end
  state.scroll_timer = tmr.create()
  local interval_ms = ((state.config and state.config.scroll_sec) or DEFAULT_SCROLL_SEC) * 1000
  state.scroll_timer:alarm(interval_ms, tmr.ALARM_AUTO, function()
    if exiting() or not state.snapshot then
      return
    end
    advance_lists()
  end)
end

local function start_tips_timer()
  if not (tmr and tmr.create) then
    return
  end
  state.tips_timer = tmr.create()
  local interval_ms = ((state.config and state.config.tips_sec) or DEFAULT_TIPS_SEC) * 1000
  state.tips_timer:alarm(interval_ms, tmr.ALARM_AUTO, function()
    if exiting() then
      return
    end
    advance_tip()
  end)
end

local function stop()
  if state.stopped then
    return
  end
  state.stopped = true
  for _, name in ipairs({ "poll_timer", "tick_timer", "scroll_timer", "tips_timer" }) do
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
  start_scroll_timer()
  start_tips_timer()
  request_snapshot()
end

main()

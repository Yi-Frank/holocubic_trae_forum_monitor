use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const FORUM_ORIGIN: &str = "https://forum.trae.cn";
const FORUM_HOME_URL: &str = "https://forum.trae.cn/";
const FORUM_LOGIN_URL: &str = "https://forum.trae.cn/login";
const SESSION_URL: &str = "https://forum.trae.cn/session/current.json";
const NOTIFICATIONS_URL: &str = "https://forum.trae.cn/notifications.json?limit=10";
const USER_AGENT: &str = "HoloCubicTraeMonitor/0.1.0 (+local collector)";
const HTTP_TIMEOUT_SECS: u64 = 15;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AlertPreview {
    id: Option<u64>,
    notification_type: Option<Value>,
    title: Option<String>,
    topic_id: Option<u64>,
    post_number: Option<u64>,
    created_at: Option<String>,
    read: Option<bool>,
    url: Option<String>,
    data_keys: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionCheck {
    ok: bool,
    stage: String,
    cookie_source: String,
    cookie_count: usize,
    session_status: Option<u16>,
    notifications_status: Option<u16>,
    username: Option<String>,
    name: Option<String>,
    trust_level: Option<u64>,
    unread_notifications: Option<u64>,
    unread_private_messages: Option<u64>,
    notification_count: usize,
    notifications_total_rows: Option<u64>,
    alerts: Vec<AlertPreview>,
    session_keys: Vec<String>,
    notification_keys: Vec<String>,
    message: String,
}

fn value_u64(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

fn value_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn object_keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

fn first_non_empty_string(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(ToOwned::to_owned)
    })
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut shortened: String = text.chars().take(max_chars).collect();
        shortened.push('…');
        shortened
    }
}

fn build_alert_preview(notification: &Value) -> AlertPreview {
    let data = notification.get("data").cloned().unwrap_or(Value::Null);
    let topic_id = value_u64(notification, "topic_id").or_else(|| value_u64(&data, "topic_id"));
    let title = first_non_empty_string(
        &data,
        &[
            "topic_title",
            "fancy_title",
            "title",
            "message",
            "display_username",
        ],
    )
    .or_else(|| first_non_empty_string(notification, &["title"]))
    .map(|text| truncate_chars(&text, 120));

    AlertPreview {
        id: value_u64(notification, "id"),
        notification_type: notification.get("notification_type").cloned(),
        title,
        topic_id,
        post_number: value_u64(notification, "post_number"),
        created_at: value_str(notification, "created_at"),
        read: notification.get("read").and_then(Value::as_bool),
        url: topic_id.map(|id| format!("{FORUM_ORIGIN}/t/topic/{id}")),
        data_keys: object_keys(&data),
    }
}

fn build_cookie_header(window: &tauri::WebviewWindow) -> Result<(usize, String), String> {
    let url = Url::parse(FORUM_HOME_URL).map_err(|error| format!("无效的论坛地址: {error}"))?;
    let cookies = window
        .cookies_for_url(url)
        .map_err(|error| format!("读取 WebView Cookie 失败: {error}"))?;

    let mut count = 0usize;
    let mut pairs = Vec::with_capacity(cookies.len());

    for cookie in cookies {
        let domain = cookie
            .domain()
            .unwrap_or_default()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let domain_ok = domain.is_empty() || domain == "trae.cn" || domain == "forum.trae.cn";
        if !domain_ok {
            continue;
        }
        let name = cookie.name();
        if name.is_empty() {
            continue;
        }
        pairs.push(format!("{name}={}", cookie.value()));
        count += 1;
    }

    Ok((count, pairs.join("; ")))
}

async fn fetch_json(
    client: &reqwest::Client,
    url: &str,
    cookie_header: &str,
) -> Result<(u16, Option<Value>), String> {
    let response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(
            reqwest::header::ACCEPT,
            "application/json, text/javascript, */*; q=0.01",
        )
        .header(reqwest::header::REFERER, FORUM_HOME_URL)
        .header("X-Requested-With", "XMLHttpRequest")
        .header(reqwest::header::COOKIE, cookie_header)
        .send()
        .await
        .map_err(|error| format!("请求论坛接口失败: {error}"))?;

    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| format!("读取论坛响应失败: {error}"))?;

    if !(200..300).contains(&status) {
        return Ok((status, None));
    }

    let json = serde_json::from_str::<Value>(&body)
        .map_err(|error| format!("解析论坛 JSON 失败: {error}"))?;
    Ok((status, Some(json)))
}

fn ensure_login_window(app: &AppHandle, show: bool) -> Result<tauri::WebviewWindow, String> {
    if let Some(window) = app.get_webview_window("login") {
        if show {
            window.show().map_err(|error| error.to_string())?;
            window.set_focus().map_err(|error| error.to_string())?;
        }
        return Ok(window);
    }

    let base_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|error| format!("获取本地数据目录失败: {error}"))?;
    let login_dir = base_dir
        .parent()
        .map(|parent| parent.join(format!("{}-login", app.config().identifier)))
        .unwrap_or_else(|| base_dir.join("login-webview"));

    let url = Url::parse(FORUM_LOGIN_URL).map_err(|error| error.to_string())?;
    let window = WebviewWindowBuilder::new(app, "login", WebviewUrl::External(url))
        .title("TRAE 社区登录")
        .inner_size(1180.0, 840.0)
        .data_directory(login_dir)
        .visible(show)
        .build()
        .map_err(|error| format!("打开登录窗口失败: {error}"))?;

    if show {
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
    }

    Ok(window)
}

#[tauri::command]
async fn open_login_window(app: AppHandle) -> Result<(), String> {
    ensure_login_window(&app, true)?;
    Ok(())
}

#[tauri::command]
async fn check_session(app: AppHandle) -> Result<SessionCheck, String> {
    let window = ensure_login_window(&app, false)?;
    let cookie_source = "login".to_string();

    let (cookie_count, cookie_header) =
        tauri::async_runtime::spawn_blocking(move || build_cookie_header(&window))
            .await
            .map_err(|error| format!("读取 Cookie 任务失败: {error}"))??;

    let mut check = SessionCheck {
        cookie_source,
        cookie_count,
        ..Default::default()
    };

    if cookie_count == 0 {
        check.stage = "cookies".to_string();
        check.message = "未读取到 forum.trae.cn 的 Cookie；请先在登录窗口完成登录。".to_string();
        return Ok(check);
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败: {error}"))?;

    let (session_status, session_json) = fetch_json(&client, SESSION_URL, &cookie_header).await?;
    check.session_status = Some(session_status);

    let Some(session_json) = session_json else {
        check.stage = "session".to_string();
        check.message =
            format!("/session/current.json 返回 HTTP {session_status}；登录态无效或需要重新登录。");
        return Ok(check);
    };

    check.session_keys = object_keys(&session_json);
    let Some(current_user) = session_json
        .get("current_user")
        .filter(|value| value.is_object())
    else {
        check.stage = "session".to_string();
        check.message = "/session/current.json 未返回 current_user，可能尚未登录。".to_string();
        return Ok(check);
    };

    check.username = value_str(current_user, "username");
    check.name = value_str(current_user, "name");
    check.trust_level = value_u64(current_user, "trust_level");
    check.unread_notifications = value_u64(current_user, "unread_notifications");
    check.unread_private_messages = value_u64(current_user, "unread_private_messages");

    if check.trust_level.is_none()
        && let Some(username) = check.username.clone()
    {
        let user_url = Url::parse(FORUM_HOME_URL).ok().and_then(|mut url| {
            {
                let mut segments = url.path_segments_mut().ok()?;
                segments.push("u").push(&format!("{username}.json"));
            }
            Some(url)
        });
        if let Some(user_url) = user_url
            && let Ok((200, Some(user_json))) =
                fetch_json(&client, user_url.as_str(), &cookie_header).await
        {
            check.trust_level = user_json
                .pointer("/user/trust_level")
                .and_then(Value::as_u64);
        }
    }

    let notifications_result = fetch_json(&client, NOTIFICATIONS_URL, &cookie_header).await;
    let (notifications_status, notifications_json) = match notifications_result {
        Ok(result) => result,
        Err(error) => {
            check.stage = "notifications".to_string();
            check.message = format!("登录成功，但读取通知失败: {error}");
            return Ok(check);
        }
    };
    check.notifications_status = Some(notifications_status);

    let Some(notifications_json) = notifications_json else {
        check.stage = "notifications".to_string();
        check.message = format!(
            "登录成功（{}），但 /notifications.json 返回 HTTP {notifications_status}。",
            check.username.as_deref().unwrap_or("未知用户")
        );
        return Ok(check);
    };

    check.notification_keys = object_keys(&notifications_json);
    check.notifications_total_rows = value_u64(&notifications_json, "total_rows_notifications");

    if let Some(items) = notifications_json
        .get("notifications")
        .and_then(Value::as_array)
    {
        check.notification_count = items.len();
        check.alerts = items.iter().take(5).map(build_alert_preview).collect();
    }

    check.ok = true;
    check.stage = "done".to_string();
    check.message = format!(
        "登录态有效：{}，未读通知 {}，未读私信 {}。",
        check.username.as_deref().unwrap_or("未知用户"),
        check
            .unread_notifications
            .map(|value| value.to_string())
            .unwrap_or_else(|| "?".to_string()),
        check
            .unread_private_messages
            .map(|value| value.to_string())
            .unwrap_or_else(|| "?".to_string())
    );
    Ok(check)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![open_login_window, check_session])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

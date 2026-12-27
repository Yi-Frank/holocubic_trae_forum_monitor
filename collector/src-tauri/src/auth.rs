use crate::normalize::{Alert, Personal, PersonalStatus, now_iso};
use crate::sources::forum_private::{ForumPrivateClient, PrivateError, SessionInfo, UserSummary};
use crate::state::{Collector, SourceKey};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const FORUM_HOME_URL: &str = "https://forum.trae.cn/";
pub const FORUM_LOGIN_URL: &str = "https://forum.trae.cn/login";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCheck {
    pub ok: bool,
    pub stage: String,
    pub cookie_count: usize,
    pub personal_status: String,
    pub username: Option<String>,
    pub trust_level: Option<u64>,
    pub unread_notifications: Option<u64>,
    pub unread_private_messages: Option<u64>,
    pub alert_count: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateRefreshKind {
    Disabled,
    Ok,
    Expired,
    Error,
}

pub struct PrivateRefreshOutcome {
    pub kind: PrivateRefreshKind,
    pub session_check: SessionCheck,
}

pub fn ensure_login_window(app: &AppHandle, show: bool) -> Result<WebviewWindow, String> {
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
        .title("TRAE社区登录")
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

pub async fn ensure_login_window_async(
    app: &AppHandle,
    show: bool,
) -> Result<WebviewWindow, String> {
    let app_for_task = app.clone();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let result = ensure_login_window(&app_for_task, show);
        let _ = sender.send(result);
    })
    .map_err(|error| format!("调度登录窗口任务失败: {error}"))?;
    receiver
        .await
        .map_err(|error| format!("登录窗口任务已取消: {error}"))?
}

pub fn build_cookie_header(window: &WebviewWindow) -> Result<(usize, String), String> {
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

pub async fn read_forum_cookies(app: &AppHandle) -> Result<(usize, String), String> {
    let window = ensure_login_window_async(app, false).await?;
    tauri::async_runtime::spawn_blocking(move || build_cookie_header(&window))
        .await
        .map_err(|error| format!("读取 Cookie 任务失败: {error}"))?
}

fn session_check(
    collector: &Collector,
    ok: bool,
    stage: &str,
    cookie_count: usize,
    message: String,
) -> SessionCheck {
    let state = collector.read_state();
    SessionCheck {
        ok,
        stage: stage.to_string(),
        cookie_count,
        personal_status: state.personal.status.as_str().to_string(),
        username: state.personal.username.clone(),
        trust_level: state.personal.trust_level,
        unread_notifications: state.personal.unread_notifications,
        unread_private_messages: state.personal.unread_private_messages,
        alert_count: state.personal.alerts.len(),
        message,
    }
}

fn outcome(
    collector: &Collector,
    kind: PrivateRefreshKind,
    stage: &str,
    cookie_count: usize,
    message: String,
) -> PrivateRefreshOutcome {
    let ok = kind == PrivateRefreshKind::Ok;
    PrivateRefreshOutcome {
        kind,
        session_check: session_check(collector, ok, stage, cookie_count, message),
    }
}

fn clear_for_invalid_session(collector: &Collector, now: &str, reason: &str) -> PrivateRefreshKind {
    let mut state = collector.write_state();
    if state.had_session {
        state.personal = Personal::expired();
        state.had_session = true;
        state
            .trackers
            .forum_private
            .mark_error(now, &format!("session expired ({reason})"));
        PrivateRefreshKind::Expired
    } else {
        state.personal = Personal::disabled();
        state.had_session = false;
        state.trackers.forum_private.mark_disabled();
        PrivateRefreshKind::Disabled
    }
}

fn apply_transient_error(collector: &Collector, now: &str, message: &str) -> PrivateRefreshKind {
    let mut state = collector.write_state();
    if state.had_session {
        state.personal.status = PersonalStatus::Error;
    } else {
        state.personal = Personal::disabled();
    }
    state.trackers.forum_private.mark_error(now, message);
    PrivateRefreshKind::Error
}

struct PersonalRefreshInput<'a> {
    session: &'a SessionInfo,
    summary: Option<&'a UserSummary>,
    trust_fallback: Option<u64>,
    alerts: Vec<Alert>,
    points: Option<u64>,
    today_points: Option<u64>,
    status: PersonalStatus,
    checked_at: Option<String>,
}

fn build_personal_from_session(input: PersonalRefreshInput<'_>, previous: &Personal) -> Personal {
    let PersonalRefreshInput {
        session,
        summary,
        trust_fallback,
        alerts,
        points,
        today_points,
        status,
        checked_at,
    } = input;
    let preserve_summary =
        summary.is_none() && matches!(previous.status, PersonalStatus::Ok | PersonalStatus::Error);
    let pick_summary = |value: Option<u64>, previous_value: Option<u64>| {
        value.or_else(|| preserve_summary.then_some(previous_value).flatten())
    };
    let preserve_previous = matches!(previous.status, PersonalStatus::Ok | PersonalStatus::Error);
    let pick_points = |value: Option<u64>, previous_value: Option<u64>| {
        value.or_else(|| preserve_previous.then_some(previous_value).flatten())
    };
    Personal {
        status,
        username: session
            .username
            .clone()
            .or_else(|| previous.username.clone()),
        trust_level: session
            .trust_level
            .or(trust_fallback)
            .or(previous.trust_level),
        unread_notifications: session
            .unread_notifications
            .or(previous.unread_notifications),
        unread_private_messages: session
            .unread_private_messages
            .or(previous.unread_private_messages),
        points: pick_points(points, previous.points),
        today_points: pick_points(today_points, previous.today_points),
        likes_received: pick_summary(
            summary.and_then(|item| item.likes_received),
            previous.likes_received,
        ),
        likes_given: pick_summary(
            summary.and_then(|item| item.likes_given),
            previous.likes_given,
        ),
        post_count: pick_summary(
            summary.and_then(|item| item.post_count),
            previous.post_count,
        ),
        topic_count: pick_summary(
            summary.and_then(|item| item.topic_count),
            previous.topic_count,
        ),
        days_visited: pick_summary(
            summary.and_then(|item| item.days_visited),
            previous.days_visited,
        ),
        checked_at,
        alerts,
    }
}

async fn invalid_session_outcome(
    collector: &Arc<Collector>,
    stage: &str,
    cookie_count: usize,
    reason: &str,
    anonymous_message: &str,
) -> PrivateRefreshOutcome {
    let now = now_iso();
    let kind = clear_for_invalid_session(collector, &now, reason);
    collector
        .persist_source_state(SourceKey::ForumPrivate)
        .await;
    let message = if kind == PrivateRefreshKind::Expired {
        "登录态已失效；请在电脑端重新登录社区。".to_string()
    } else {
        anonymous_message.to_string()
    };
    outcome(collector, kind, stage, cookie_count, message)
}

pub async fn refresh_private_once(
    app: &AppHandle,
    collector: &Arc<Collector>,
) -> PrivateRefreshOutcome {
    struct RefreshGuard<'a>(&'a std::sync::atomic::AtomicBool);
    impl Drop for RefreshGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
    if collector
        .private_refreshing
        .compare_exchange(
            false,
            true,
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        )
        .is_err()
    {
        let kind = {
            let state = collector.read_state();
            match state.personal.status {
                PersonalStatus::Ok => PrivateRefreshKind::Ok,
                PersonalStatus::Expired => PrivateRefreshKind::Expired,
                PersonalStatus::Error => PrivateRefreshKind::Error,
                PersonalStatus::Disabled => PrivateRefreshKind::Disabled,
            }
        };
        return outcome(
            collector,
            kind,
            "busy",
            0,
            "个人数据正在刷新，请稍候再试。".to_string(),
        );
    }
    let _refresh_guard = RefreshGuard(&collector.private_refreshing);

    let (cookie_count, cookie_header) = match read_forum_cookies(app).await {
        Ok(value) => value,
        Err(message) => {
            tracing::warn!("读取论坛 Cookie 失败: {message}");
            let now = now_iso();
            let kind = apply_transient_error(collector, &now, &message);
            collector
                .persist_source_state(SourceKey::ForumPrivate)
                .await;
            let check_message = format!("读取登录态失败：{message}");
            return outcome(collector, kind, "cookies", 0, check_message);
        }
    };

    if cookie_count == 0 {
        let now = now_iso();
        let kind = {
            let mut state = collector.write_state();
            if state.had_session {
                state.personal = Personal::expired();
                state
                    .trackers
                    .forum_private
                    .mark_error(&now, "no forum cookies");
                PrivateRefreshKind::Expired
            } else {
                state.personal = Personal::disabled();
                state.trackers.forum_private.mark_disabled();
                PrivateRefreshKind::Disabled
            }
        };
        collector
            .persist_source_state(SourceKey::ForumPrivate)
            .await;
        let message = if kind == PrivateRefreshKind::Expired {
            "未读取到论坛 Cookie，登录态已失效；请重新登录社区。".to_string()
        } else {
            "未读取到 forum.trae.cn 的 Cookie；请在登录窗口完成登录。".to_string()
        };
        return outcome(collector, kind, "cookies", cookie_count, message);
    }

    let client = ForumPrivateClient::new(collector.client.clone(), Some(collector.metrics.clone()));
    let session = match client.fetch_session(&cookie_header).await {
        Ok(session) => session,
        Err(PrivateError::Unauthorized { status }) => {
            return invalid_session_outcome(
                collector,
                "session",
                cookie_count,
                &format!("HTTP {status}"),
                "/session/current.json 未返回 current_user，当前未登录。",
            )
            .await;
        }
        Err(PrivateError::NotLoggedIn) => {
            return invalid_session_outcome(
                collector,
                "session",
                cookie_count,
                "not logged in",
                "/session/current.json 未返回 current_user，当前未登录。",
            )
            .await;
        }
        Err(PrivateError::Transient(message)) => {
            let now = now_iso();
            tracing::warn!("检查登录态失败: {message}");
            let kind = apply_transient_error(collector, &now, &message);
            collector
                .persist_source_state(SourceKey::ForumPrivate)
                .await;
            let check_message = format!("读取登录态失败：{message}");
            return outcome(collector, kind, "session", cookie_count, check_message);
        }
    };

    let alerts = match client.fetch_notifications(&cookie_header).await {
        Ok(alerts) => alerts,
        Err(PrivateError::Unauthorized { status }) => {
            return invalid_session_outcome(
                collector,
                "notifications",
                cookie_count,
                &format!("HTTP {status}"),
                "未登录或会话无效；请在登录窗口完成登录。",
            )
            .await;
        }
        Err(PrivateError::NotLoggedIn) => {
            return invalid_session_outcome(
                collector,
                "notifications",
                cookie_count,
                "not logged in",
                "未登录或会话无效；请在登录窗口完成登录。",
            )
            .await;
        }
        Err(PrivateError::Transient(message)) => {
            let now = now_iso();
            tracing::warn!("读取通知失败: {message}");
            let kind = {
                let mut state = collector.write_state();
                state.had_session = true;
                let previous = state.personal.clone();
                let has_previous = previous.username.is_some();
                state.personal = build_personal_from_session(
                    PersonalRefreshInput {
                        session: &session,
                        summary: None,
                        trust_fallback: None,
                        alerts: if has_previous {
                            previous.alerts.clone()
                        } else {
                            Vec::new()
                        },
                        points: None,
                        today_points: None,
                        status: PersonalStatus::Error,
                        checked_at: previous.checked_at.clone(),
                    },
                    &previous,
                );
                state.trackers.forum_private.mark_error(&now, &message);
                PrivateRefreshKind::Error
            };
            collector
                .persist_source_state(SourceKey::ForumPrivate)
                .await;
            return outcome(
                collector,
                kind,
                "notifications",
                cookie_count,
                format!("登录成功，但读取通知失败：{message}"),
            );
        }
    };

    let trust_fallback = if session.trust_level.is_none() {
        match session.username.as_deref() {
            Some(username) => {
                client
                    .fetch_user_trust_level(username, &cookie_header)
                    .await
            }
            None => None,
        }
    } else {
        None
    };
    let summary = match session.username.as_deref() {
        Some(username) => client.fetch_user_summary(username, &cookie_header).await,
        None => None,
    };
    let username = session.username.as_deref();
    let (points, today_points) = tokio::join!(
        client.fetch_leaderboard_score(&cookie_header, None, username),
        client.fetch_leaderboard_score(&cookie_header, Some("daily"), username),
    );

    let now = now_iso();
    {
        let mut state = collector.write_state();
        let previous = state.personal.clone();
        state.personal = build_personal_from_session(
            PersonalRefreshInput {
                session: &session,
                summary: summary.as_ref(),
                trust_fallback,
                alerts,
                points,
                today_points,
                status: PersonalStatus::Ok,
                checked_at: Some(now.clone()),
            },
            &previous,
        );
        state.had_session = true;
        state.trackers.forum_private.mark_ok(&now);
    }
    collector
        .persist_source_state(SourceKey::ForumPrivate)
        .await;

    let check = session_check(collector, true, "done", cookie_count, String::new());
    let message = format!(
        "登录态有效：{}，未读通知 {}，未读私信 {}，提醒 {} 条。",
        check.username.as_deref().unwrap_or("未知用户"),
        check
            .unread_notifications
            .map(|value| value.to_string())
            .unwrap_or_else(|| "?".to_string()),
        check
            .unread_private_messages
            .map(|value| value.to_string())
            .unwrap_or_else(|| "?".to_string()),
        check.alert_count
    );
    tracing::info!(
        unread_notifications = check.unread_notifications.unwrap_or(0),
        unread_private_messages = check.unread_private_messages.unwrap_or(0),
        alerts = check.alert_count,
        "登录态有效"
    );
    let mut check = check;
    check.message = message;
    PrivateRefreshOutcome {
        kind: PrivateRefreshKind::Ok,
        session_check: check,
    }
}

use super::{FORUM_BASE_URL, FetchError, get_json};
use crate::normalize::{
    ALERTS_MAX, Alert, TITLE_MAX_CHARS, clean_title, normalize_timestamp, topic_url, truncate_chars,
};
use crate::state::RequestMetrics;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionInfo {
    pub username: Option<String>,
    pub name: Option<String>,
    pub trust_level: Option<u64>,
    pub unread_notifications: Option<u64>,
    pub unread_private_messages: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserSummary {
    pub likes_received: Option<u64>,
    pub likes_given: Option<u64>,
    pub post_count: Option<u64>,
    pub topic_count: Option<u64>,
    pub days_visited: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivateError {
    Unauthorized { status: u16 },
    NotLoggedIn,
    Transient(String),
}

pub struct ForumPrivateClient {
    base_url: String,
    client: reqwest::Client,
    metrics: Option<Arc<RequestMetrics>>,
}

impl ForumPrivateClient {
    pub fn new(client: reqwest::Client, metrics: Option<Arc<RequestMetrics>>) -> Self {
        Self {
            base_url: FORUM_BASE_URL.to_string(),
            client,
            metrics,
        }
    }

    #[cfg(test)]
    pub fn with_base_url(base_url: impl Into<String>, client: reqwest::Client) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client,
            metrics: None,
        }
    }

    pub async fn fetch_session(&self, cookie: &str) -> Result<SessionInfo, PrivateError> {
        let url = format!("{}/session/current.json", self.base_url);
        let value = get_json(&self.client, &url, Some(cookie), self.metrics.as_deref())
            .await
            .map_err(map_private_error)?;
        parse_session(&value).ok_or(PrivateError::NotLoggedIn)
    }

    pub async fn fetch_notifications(&self, cookie: &str) -> Result<Vec<Alert>, PrivateError> {
        let url = format!("{}/notifications.json?limit=10", self.base_url);
        let value = get_json(&self.client, &url, Some(cookie), self.metrics.as_deref())
            .await
            .map_err(map_private_error)?;
        if value
            .get("notifications")
            .and_then(Value::as_array)
            .is_none()
        {
            return Err(PrivateError::Transient("invalid JSON".to_string()));
        }
        Ok(parse_notifications(&value))
    }

    pub async fn fetch_user_summary(&self, username: &str, cookie: &str) -> Option<UserSummary> {
        let url = self.user_url(&[username, "summary.json"])?;
        let value = get_json(&self.client, &url, Some(cookie), self.metrics.as_deref())
            .await
            .ok()?;
        parse_user_summary(&value)
    }

    pub async fn fetch_user_trust_level(&self, username: &str, cookie: &str) -> Option<u64> {
        let url = self.user_url(&[&format!("{username}.json")])?;
        let value = get_json(&self.client, &url, Some(cookie), self.metrics.as_deref())
            .await
            .ok()?;
        parse_user_trust_level(&value)
    }

    /// 读取排行榜中当前用户的点数；`period = Some("daily")` 为今日点数。
    /// 点数属于个人数据，失败时返回 None，不判定会话失效。
    pub async fn fetch_leaderboard_score(
        &self,
        cookie: &str,
        period: Option<&str>,
        username: Option<&str>,
    ) -> Option<u64> {
        let url = match period {
            Some(period) => format!("{}/leaderboard/1.json?period={period}", self.base_url),
            None => format!("{}/leaderboard/1.json", self.base_url),
        };
        let value = get_json(&self.client, &url, Some(cookie), self.metrics.as_deref())
            .await
            .ok()?;
        parse_leaderboard_score(&value, username)
    }

    fn user_url(&self, tail: &[&str]) -> Option<String> {
        let mut url = reqwest::Url::parse(&self.base_url).ok()?;
        {
            let mut segments = url.path_segments_mut().ok()?;
            segments.push("u");
            for segment in tail {
                segments.push(segment);
            }
        }
        Some(url.to_string())
    }
}

fn map_private_error(error: FetchError) -> PrivateError {
    match error {
        FetchError::Http { status, .. } if matches!(status, 401 | 403 | 404) => {
            PrivateError::Unauthorized { status }
        }
        other => PrivateError::Transient(other.describe()),
    }
}

pub fn parse_session(value: &Value) -> Option<SessionInfo> {
    let user = value.get("current_user")?.as_object()?;
    tracing::debug!(
        keys = ?user.keys().cloned().collect::<Vec<_>>(),
        "current_user 字段"
    );
    let number = |key: &str| user.get(key).and_then(Value::as_u64);
    let text = |key: &str| {
        user.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    Some(SessionInfo {
        username: text("username"),
        name: text("name"),
        trust_level: number("trust_level"),
        unread_notifications: number("unread_notifications")
            .or_else(|| number("all_unread_notifications_count")),
        unread_private_messages: number("unread_private_messages")
            .or_else(|| number("new_personal_messages_notifications_count")),
    })
}

pub fn parse_user_summary(value: &Value) -> Option<UserSummary> {
    let summary = value.get("user_summary")?.as_object()?;
    let number = |key: &str| summary.get(key).and_then(Value::as_u64);
    Some(UserSummary {
        likes_received: number("likes_received"),
        likes_given: number("likes_given"),
        post_count: number("post_count"),
        topic_count: number("topic_count"),
        days_visited: number("days_visited"),
    })
}

pub fn parse_user_trust_level(value: &Value) -> Option<u64> {
    value.pointer("/user/trust_level").and_then(Value::as_u64)
}

/// 从排行榜响应中提取当前用户点数。
/// 登录态下优先读取 `personal.user.total_score`；缺失时按用户名在 `users[]` 中匹配。
pub fn parse_leaderboard_score(value: &Value, username: Option<&str>) -> Option<u64> {
    if let Some(score) = value
        .pointer("/personal/user/total_score")
        .and_then(Value::as_u64)
    {
        return Some(score);
    }
    if let Some(score) = value
        .pointer("/personal/total_score")
        .and_then(Value::as_u64)
    {
        return Some(score);
    }
    let username = username?.trim();
    if username.is_empty() {
        return None;
    }
    value
        .get("users")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|item| {
            let name = item.get("username").and_then(Value::as_str)?;
            if name.eq_ignore_ascii_case(username) {
                item.get("total_score").and_then(Value::as_u64)
            } else {
                None
            }
        })
}

pub fn parse_notifications(value: &Value) -> Vec<Alert> {
    let Some(items) = value.get("notifications").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut alerts: Vec<Alert> = items.iter().filter_map(parse_notification).collect();
    alerts.sort_by(|a, b| {
        a.read
            .cmp(&b.read)
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| b.id.cmp(&a.id))
    });
    alerts.truncate(ALERTS_MAX);
    alerts
}

fn parse_notification(value: &Value) -> Option<Alert> {
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    let kind = map_notification_type(value.get("notification_type"));
    if kind == "unknown" {
        tracing::debug!(
            raw_type = ?value.get("notification_type"),
            "未映射的通知类型"
        );
    }
    let topic_id = value
        .get("topic_id")
        .and_then(Value::as_u64)
        .or_else(|| data.get("topic_id").and_then(Value::as_u64));
    let read = value.get("read").and_then(Value::as_bool).unwrap_or(false);
    let is_private = matches!(
        kind.as_str(),
        "private_message" | "invited_to_private_message"
    );

    let title = if is_private {
        "收到新私信".to_string()
    } else {
        let raw_title = first_non_empty_string(&data, &["topic_title", "fancy_title", "title"])
            .or_else(|| first_non_empty_string(value, &["title"]))
            .map(|text| clean_title(&text))
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| type_description(&kind).to_string());
        truncate_chars(&raw_title, TITLE_MAX_CHARS)
    };

    Some(Alert {
        id: value.get("id").and_then(Value::as_u64),
        kind: kind.clone(),
        title,
        topic_id,
        created_at: value
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(normalize_timestamp),
        read,
        url: if is_private {
            None
        } else {
            topic_id.map(topic_url)
        },
    })
}

fn first_non_empty_string(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    })
}

pub fn map_notification_type(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return "unknown".to_string();
    };
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(code) = value.as_u64() {
        let mapped = match code {
            1 => "mentioned",
            2 => "replied",
            3 => "quoted",
            4 => "edited",
            5 => "liked",
            6 => "private_message",
            7 => "invited_to_private_message",
            8 => "invitee_accepted",
            9 => "posted",
            10 => "moved_post",
            11 => "linked",
            12 => "granted_badge",
            13 => "invited_to_topic",
            14 => "custom",
            15 => "group_mentioned",
            16 => "group_message_summary",
            17 => "watching_first_post",
            18 => "topic_reminder",
            19 => "liked_consolidated",
            20 => "post_approved",
            21 => "code_review_commit_approved",
            22 => "membership_request_accepted",
            23 => "membership_request_consolidated",
            24 => "bookmark_reminder",
            25 => "reaction",
            26 => "votes_released",
            27 => "event_reminder",
            28 => "event_invitation",
            29 => "chat_mention",
            30 => "chat_message",
            31 => "chat_invitee_accepted",
            32 => "chat_quoted",
            33 => "chat_watched",
            34 => "approved_post",
            _ => "unknown",
        };
        return mapped.to_string();
    }
    "unknown".to_string()
}

fn type_description(kind: &str) -> &'static str {
    match kind {
        "mentioned" => "有人提到了你",
        "replied" => "有人回复了你的话题",
        "quoted" => "有人引用了你的内容",
        "liked" => "有人赞了你的内容",
        "private_message" | "invited_to_private_message" => "收到新私信",
        "linked" => "有人链接了你的话题",
        "granted_badge" => "获得新徽章",
        "posted" => "话题有新回复",
        "edited" => "你关注的内容被编辑",
        "invited_to_topic" => "你被邀请参与话题",
        "group_mentioned" => "有人提到了你所在的群组",
        "group_message_summary" => "群组消息摘要",
        "watching_first_post" => "你关注的话题有新回复",
        "topic_reminder" => "话题提醒",
        "liked_consolidated" => "收到多个赞",
        "post_approved" | "approved_post" => "你的帖子已通过审核",
        "code_review_commit_approved" => "代码审查已通过",
        "membership_request_accepted" | "membership_request_consolidated" => "成员申请提醒",
        "bookmark_reminder" => "书签提醒",
        "reaction" => "有人回应了你的内容",
        "votes_released" => "投票结果已公布",
        "event_reminder" => "活动提醒",
        "event_invitation" => "活动邀请",
        "chat_mention" => "聊天中有人提到了你",
        "chat_message" => "收到新聊天消息",
        "chat_invitee_accepted" => "聊天邀请已接受",
        "chat_quoted" => "聊天中有人引用了你",
        "chat_watched" => "关注的聊天有新消息",
        _ => "收到新提醒",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/session_current.json"
    ));
    const NOTIFICATIONS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/notifications.json"
    ));
    const SUMMARY: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/user_summary.json"
    ));
    const LEADERBOARD_ALL: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/leaderboard_all.json"
    ));
    const LEADERBOARD_DAILY: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/leaderboard_daily.json"
    ));

    #[test]
    fn parses_session_current_user() {
        let value: Value = serde_json::from_str(SESSION).unwrap();
        let session = parse_session(&value).unwrap();
        assert_eq!(session.username.as_deref(), Some("demo_user"));
        assert_eq!(session.trust_level, Some(3));
        assert_eq!(session.unread_notifications, Some(2));
        assert_eq!(session.unread_private_messages, Some(1));
    }

    #[test]
    fn anonymous_session_has_no_current_user() {
        let value = serde_json::json!({"current_user": null});
        assert!(parse_session(&value).is_none());
    }

    #[test]
    fn parses_user_summary() {
        let value: Value = serde_json::from_str(SUMMARY).unwrap();
        let summary = parse_user_summary(&value).unwrap();
        assert_eq!(summary.likes_received, Some(7269));
        assert_eq!(summary.likes_given, Some(267));
        assert_eq!(summary.post_count, Some(1612));
        assert_eq!(summary.topic_count, Some(188));
        assert_eq!(summary.days_visited, Some(286));
    }

    #[test]
    fn parses_leaderboard_personal_score() {
        let all: Value = serde_json::from_str(LEADERBOARD_ALL).unwrap();
        assert_eq!(
            parse_leaderboard_score(&all, Some("demo_user")),
            Some(12345)
        );
        let daily: Value = serde_json::from_str(LEADERBOARD_DAILY).unwrap();
        assert_eq!(
            parse_leaderboard_score(&daily, Some("demo_user")),
            Some(120)
        );
    }

    #[test]
    fn falls_back_to_users_for_leaderboard_score() {
        let value = serde_json::json!({
            "personal": {},
            "users": [
                { "username": "Demo_User", "total_score": 99, "position": 3 },
                { "username": "other", "total_score": 1, "position": 4 }
            ]
        });
        assert_eq!(parse_leaderboard_score(&value, Some("demo_user")), Some(99));
        assert_eq!(parse_leaderboard_score(&value, Some("missing")), None);
        assert_eq!(parse_leaderboard_score(&value, None), None);
    }

    #[test]
    fn normalizes_and_sorts_notifications() {
        let value: Value = serde_json::from_str(NOTIFICATIONS).unwrap();
        let alerts = parse_notifications(&value);
        assert_eq!(alerts.len(), ALERTS_MAX);
        // 未读优先
        assert!(!alerts[0].read);
        // 私信不暴露标题与链接
        let private = alerts
            .iter()
            .find(|alert| alert.kind == "private_message")
            .expect("private message alert");
        assert_eq!(private.title, "收到新私信");
        assert!(private.url.is_none());
        // 标题截断不超过 60 字符
        assert!(
            alerts
                .iter()
                .all(|alert| alert.title.chars().count() <= TITLE_MAX_CHARS)
        );
        // 类型映射
        assert!(alerts.iter().any(|alert| alert.kind == "replied"));
        assert!(alerts.iter().any(|alert| alert.kind == "liked"));
    }

    #[test]
    fn maps_numeric_notification_types() {
        assert_eq!(map_notification_type(Some(&Value::from(2))), "replied");
        assert_eq!(
            map_notification_type(Some(&Value::from(6))),
            "private_message"
        );
        assert_eq!(
            map_notification_type(Some(&Value::from(19))),
            "liked_consolidated"
        );
        assert_eq!(
            map_notification_type(Some(&Value::from(20))),
            "post_approved"
        );
        assert_eq!(
            map_notification_type(Some(&Value::from("mentioned"))),
            "mentioned"
        );
        assert_eq!(map_notification_type(None), "unknown");
    }

    #[test]
    fn falls_back_to_alternate_unread_fields() {
        let value = serde_json::json!({
            "current_user": {
                "username": "demo_user",
                "all_unread_notifications_count": 4,
                "new_personal_messages_notifications_count": 2
            }
        });
        let session = parse_session(&value).unwrap();
        assert_eq!(session.unread_notifications, Some(4));
        assert_eq!(session.unread_private_messages, Some(2));
    }

    #[test]
    fn maps_auth_errors() {
        assert_eq!(
            map_private_error(FetchError::Http {
                status: 403,
                retry_after: None
            }),
            PrivateError::Unauthorized { status: 403 }
        );
        assert_eq!(
            map_private_error(FetchError::Http {
                status: 500,
                retry_after: None
            }),
            PrivateError::Transient("HTTP 500".to_string())
        );
        assert_eq!(
            map_private_error(FetchError::Timeout),
            PrivateError::Transient("timeout".to_string())
        );
    }

    #[tokio::test]
    async fn fetches_private_endpoints_from_mock_server() {
        use axum::Router;
        use axum::extract::Query;
        use axum::routing::get;
        use std::collections::HashMap;

        let app = Router::new()
            .route("/session/current.json", get(|| async { SESSION }))
            .route("/notifications.json", get(|| async { NOTIFICATIONS }))
            .route("/u/demo_user/summary.json", get(|| async { SUMMARY }))
            .route(
                "/leaderboard/1.json",
                get(|Query(params): Query<HashMap<String, String>>| async move {
                    if params.get("period").map(String::as_str) == Some("daily") {
                        LEADERBOARD_DAILY
                    } else {
                        LEADERBOARD_ALL
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client =
            ForumPrivateClient::with_base_url(format!("http://{addr}"), reqwest::Client::new());
        let session = client.fetch_session("a=b").await.unwrap();
        assert_eq!(session.username.as_deref(), Some("demo_user"));
        let alerts = client.fetch_notifications("a=b").await.unwrap();
        assert_eq!(alerts.len(), 5);
        let summary = client.fetch_user_summary("demo_user", "a=b").await.unwrap();
        assert_eq!(summary.post_count, Some(1612));
        assert_eq!(
            client
                .fetch_leaderboard_score("a=b", None, Some("demo_user"))
                .await,
            Some(12345)
        );
        assert_eq!(
            client
                .fetch_leaderboard_score("a=b", Some("daily"), Some("demo_user"))
                .await,
            Some(120)
        );
    }
}

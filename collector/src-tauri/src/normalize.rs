use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const SCHEMA_VERSION: u32 = 1;
pub const TITLE_MAX_CHARS: usize = 60;
pub const LATEST_TOPICS_MAX: usize = 8;
pub const HOT_TOPICS_MAX: usize = 8;
pub const ACTIVITY_LIST_MAX: usize = 5;
pub const MONTHLY_MAX: usize = 10;
pub const ALERTS_MAX: usize = 5;
pub const ERRORS_MAX: usize = 3;
pub const TARGET_SNAPSHOT_BYTES: usize = 12 * 1024;
pub const HARD_SNAPSHOT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceStatus {
    Ok,
    Degraded,
    Error,
    Disabled,
}

impl SourceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Degraded => "degraded",
            Self::Error => "error",
            Self::Disabled => "disabled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PersonalStatus {
    Disabled,
    Ok,
    Expired,
    Error,
}

impl PersonalStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Ok => "ok",
            Self::Expired => "expired",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityStatus {
    Live,
    Upcoming,
    Past,
}

impl ActivityStatus {
    pub fn from_override(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "live" => Some(Self::Live),
            "upcoming" => Some(Self::Upcoming),
            "past" => Some(Self::Past),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunityStats {
    pub topics_count: Option<u64>,
    pub posts_count: Option<u64>,
    pub users_count: Option<u64>,
    pub active_users_last_day: Option<u64>,
    pub posts_last_day: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicItem {
    pub id: u64,
    pub title: String,
    pub category: Option<String>,
    pub replies: Option<u64>,
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub created_at: Option<String>,
    pub last_posted_at: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Community {
    pub stats: CommunityStats,
    pub latest_topics: Vec<TopicItem>,
    pub hot_topics: Vec<TopicItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityStats {
    pub total: u64,
    pub live: u64,
    pub upcoming: u64,
    pub past: u64,
    pub months: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthCount {
    pub month: String,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityItem {
    pub topic_id: u64,
    pub title: String,
    pub tag: Option<String>,
    pub status: ActivityStatus,
    pub start: Option<String>,
    pub end: Option<String>,
    pub views: Option<u64>,
    pub posts: Option<u64>,
    pub pinned: bool,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Activities {
    pub stats: ActivityStats,
    pub monthly: Vec<MonthCount>,
    pub live: Vec<ActivityItem>,
    pub upcoming: Vec<ActivityItem>,
    pub recent_past: Vec<ActivityItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    pub id: Option<u64>,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub topic_id: Option<u64>,
    pub created_at: Option<String>,
    pub read: bool,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Personal {
    pub status: PersonalStatus,
    pub username: Option<String>,
    pub trust_level: Option<u64>,
    pub unread_notifications: Option<u64>,
    pub unread_private_messages: Option<u64>,
    #[serde(default)]
    pub points: Option<u64>,
    #[serde(default)]
    pub today_points: Option<u64>,
    pub likes_received: Option<u64>,
    pub likes_given: Option<u64>,
    pub post_count: Option<u64>,
    pub topic_count: Option<u64>,
    pub days_visited: Option<u64>,
    pub checked_at: Option<String>,
    pub alerts: Vec<Alert>,
}

impl Default for Personal {
    fn default() -> Self {
        Self::disabled()
    }
}

impl Personal {
    pub fn disabled() -> Self {
        Self {
            status: PersonalStatus::Disabled,
            username: None,
            trust_level: None,
            unread_notifications: None,
            unread_private_messages: None,
            points: None,
            today_points: None,
            likes_received: None,
            likes_given: None,
            post_count: None,
            topic_count: None,
            days_visited: None,
            checked_at: None,
            alerts: Vec::new(),
        }
    }

    pub fn expired() -> Self {
        Self {
            status: PersonalStatus::Expired,
            ..Self::disabled()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceStatuses {
    pub forum_public: SourceStatus,
    pub forum_private: SourceStatus,
}

impl Default for SourceStatuses {
    fn default() -> Self {
        Self {
            forum_public: SourceStatus::Disabled,
            forum_private: SourceStatus::Disabled,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub stale: bool,
    pub last_success_at: Option<String>,
    pub sources: SourceStatuses,
    pub errors: Vec<String>,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            stale: true,
            last_success_at: None,
            sources: SourceStatuses::default(),
            errors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema_version: u32,
    pub generated_at: String,
    pub community: Community,
    pub activities: Activities,
    pub personal: Personal,
    pub health: Health,
}

fn schema_version_default() -> u32 {
    SCHEMA_VERSION
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            schema_version: schema_version_default(),
            generated_at: String::new(),
            community: Community::default(),
            activities: Activities::default(),
            personal: Personal::default(),
            health: Health::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BudgetReport {
    pub bytes: usize,
    pub truncated: bool,
    pub over_hard_limit: bool,
}

impl Snapshot {
    /// 生成只包含公开部分的快照副本，用于写入 SQLite：个人数据必须被清空。
    pub fn public_only(&self) -> Self {
        let mut copy = self.clone();
        copy.personal = Personal::disabled();
        copy.health.sources.forum_private = SourceStatus::Disabled;
        copy.health
            .errors
            .retain(|error| !error.starts_with("forum_private"));
        copy
    }

    /// 在负载预算内序列化快照。超过目标值时逐步截断标题与列表，并记录警告。
    pub fn to_json_budgeted(&self) -> (Vec<u8>, BudgetReport) {
        let mut copy = self.clone();
        let mut report = BudgetReport::default();
        let mut bytes = serde_json::to_vec(&copy).unwrap_or_default();

        if bytes.len() > TARGET_SNAPSHOT_BYTES {
            report.truncated = true;
            'shrink: for title_limit in [48usize, 36, 28, 20, 14] {
                copy.truncate_titles(title_limit);
                bytes = serde_json::to_vec(&copy).unwrap_or_default();
                if bytes.len() <= TARGET_SNAPSHOT_BYTES {
                    break 'shrink;
                }
            }
            if bytes.len() > TARGET_SNAPSHOT_BYTES {
                for (topic_limit, activity_limit, month_limit, alert_limit) in [
                    (6usize, 4usize, 8usize, 4usize),
                    (4, 3, 6, 3),
                    (3, 2, 4, 2),
                    (2, 1, 3, 1),
                    (1, 1, 2, 0),
                ] {
                    copy.truncate_lists(topic_limit, activity_limit, month_limit, alert_limit);
                    bytes = serde_json::to_vec(&copy).unwrap_or_default();
                    if bytes.len() <= TARGET_SNAPSHOT_BYTES {
                        break;
                    }
                }
            }
            if bytes.len() > TARGET_SNAPSHOT_BYTES {
                copy.truncate_lists(0, 0, 0, 0);
                copy.community.stats = CommunityStats::default();
                bytes = serde_json::to_vec(&copy).unwrap_or_default();
            }
        }

        report.bytes = bytes.len();
        report.over_hard_limit = bytes.len() > HARD_SNAPSHOT_BYTES;
        (bytes, report)
    }

    fn truncate_titles(&mut self, max_chars: usize) {
        for topic in self
            .community
            .latest_topics
            .iter_mut()
            .chain(self.community.hot_topics.iter_mut())
        {
            topic.title = truncate_chars(&topic.title, max_chars);
        }
        for item in self
            .activities
            .live
            .iter_mut()
            .chain(self.activities.upcoming.iter_mut())
            .chain(self.activities.recent_past.iter_mut())
        {
            item.title = truncate_chars(&item.title, max_chars);
        }
        for alert in self.personal.alerts.iter_mut() {
            alert.title = truncate_chars(&alert.title, max_chars);
        }
    }

    fn truncate_lists(
        &mut self,
        topic_limit: usize,
        activity_limit: usize,
        month_limit: usize,
        alert_limit: usize,
    ) {
        self.community.latest_topics.truncate(topic_limit);
        self.community.hot_topics.truncate(topic_limit);
        self.activities.live.truncate(activity_limit);
        self.activities.upcoming.truncate(activity_limit);
        self.activities.recent_past.truncate(activity_limit);
        if self.activities.monthly.len() > month_limit {
            let skip = self.activities.monthly.len() - month_limit;
            self.activities.monthly.drain(0..skip);
        }
        self.personal.alerts.truncate(alert_limit);
    }
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if max_chars == 0 {
        return String::new();
    }
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut shortened: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

pub fn clean_title(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&hellip;", "…")
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn normalize_timestamp(value: &str) -> Option<String> {
    let parsed = DateTime::parse_from_rfc3339(value.trim()).ok()?;
    Some(
        parsed
            .with_timezone(&Utc)
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string(),
    )
}

pub fn now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn format_iso(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn build_topic_item(
    raw: &crate::sources::forum_public::RawTopic,
    categories: &HashMap<u64, String>,
) -> TopicItem {
    let title = clean_title(if raw.title.trim().is_empty() {
        "（无标题）"
    } else {
        &raw.title
    });
    TopicItem {
        id: raw.id,
        title: truncate_chars(&title, TITLE_MAX_CHARS),
        category: raw
            .category_id
            .and_then(|id| categories.get(&id).cloned())
            .map(|name| truncate_chars(&name, 20)),
        replies: raw.reply_count,
        views: raw.views,
        likes: raw.like_count,
        created_at: raw.created_at.clone(),
        last_posted_at: raw.last_posted_at.clone(),
        url: topic_url(raw.id),
    }
}

pub fn topic_url(topic_id: u64) -> String {
    format!("https://forum.trae.cn/t/topic/{topic_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> Snapshot {
        let topic = TopicItem {
            id: 1,
            title: "超长标题".repeat(30),
            category: Some("福利活动".to_string()),
            replies: Some(1),
            views: Some(2),
            likes: Some(3),
            created_at: Some("2026-12-27T00:00:00Z".to_string()),
            last_posted_at: Some("2026-12-27T00:00:00Z".to_string()),
            url: topic_url(1),
        };
        let activity = ActivityItem {
            topic_id: 1,
            title: "活动标题".repeat(30),
            tag: Some("福利活动".to_string()),
            status: ActivityStatus::Live,
            start: Some("2026-12-01".to_string()),
            end: None,
            views: Some(10),
            posts: Some(20),
            pinned: true,
            url: topic_url(1),
        };
        Snapshot {
            schema_version: SCHEMA_VERSION,
            generated_at: "2026-12-27T00:00:00Z".to_string(),
            community: Community {
                stats: CommunityStats {
                    topics_count: Some(100),
                    posts_count: Some(200),
                    users_count: Some(300),
                    active_users_last_day: Some(10),
                    posts_last_day: Some(5),
                },
                latest_topics: vec![topic.clone(); LATEST_TOPICS_MAX],
                hot_topics: vec![topic; HOT_TOPICS_MAX],
            },
            activities: Activities {
                stats: ActivityStats {
                    total: 5,
                    live: 2,
                    upcoming: 1,
                    past: 2,
                    months: 2,
                },
                monthly: vec![MonthCount {
                    month: "2026-12".to_string(),
                    count: 5,
                }],
                live: vec![activity.clone(); ACTIVITY_LIST_MAX],
                upcoming: vec![activity.clone(); ACTIVITY_LIST_MAX],
                recent_past: vec![activity; ACTIVITY_LIST_MAX],
            },
            personal: Personal {
                status: PersonalStatus::Ok,
                username: Some("demo_user".to_string()),
                unread_notifications: Some(2),
                points: Some(12345),
                today_points: Some(120),
                checked_at: Some("2026-12-27T00:00:00Z".to_string()),
                alerts: vec![Alert {
                    id: Some(1),
                    kind: "replied".to_string(),
                    title: "有人回复了你的话题".to_string(),
                    topic_id: Some(1),
                    created_at: Some("2026-12-27T00:00:00Z".to_string()),
                    read: false,
                    url: Some(topic_url(1)),
                }],
                ..Personal::default()
            },
            health: Health {
                stale: false,
                last_success_at: Some("2026-12-27T00:00:00Z".to_string()),
                sources: SourceStatuses {
                    forum_public: SourceStatus::Ok,
                    forum_private: SourceStatus::Ok,
                },
                errors: vec!["forum_private: session expired".to_string()],
            },
        }
    }

    #[test]
    fn truncates_chars_with_ellipsis() {
        assert_eq!(truncate_chars("abc", 3), "abc");
        assert_eq!(truncate_chars("abcdef", 4), "abc…");
        assert_eq!(truncate_chars("中文标题测试", 4), "中文标…");
    }

    #[test]
    fn normalizes_timestamps() {
        assert_eq!(
            normalize_timestamp("2026-12-27T13:02:32.296Z"),
            Some("2026-12-27T13:02:32Z".to_string())
        );
        assert_eq!(normalize_timestamp("not-a-time"), None);
    }

    #[test]
    fn public_only_scrubs_personal_data() {
        let snapshot = sample_snapshot();
        let public = snapshot.public_only();
        assert_eq!(public.personal.status, PersonalStatus::Disabled);
        assert!(public.personal.username.is_none());
        assert!(public.personal.points.is_none());
        assert!(public.personal.today_points.is_none());
        assert!(public.personal.alerts.is_empty());
        assert_eq!(public.health.sources.forum_private, SourceStatus::Disabled);
        assert!(public.health.errors.is_empty());
    }

    #[test]
    fn budget_enforcement_keeps_snapshot_within_target() {
        let snapshot = sample_snapshot();
        let (bytes, report) = snapshot.to_json_budgeted();
        assert!(
            bytes.len() <= TARGET_SNAPSHOT_BYTES,
            "bytes={}",
            bytes.len()
        );
        assert!(report.bytes <= TARGET_SNAPSHOT_BYTES);
        assert!(!report.over_hard_limit);
        let parsed: Snapshot = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn cleans_fancy_title_entities() {
        assert_eq!(clean_title("A &amp; B &hellip;"), "A & B …");
        assert_eq!(clean_title("<b>粗体</b> 标题"), "粗体 标题");
    }
}

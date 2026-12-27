use crate::activities;
use crate::config::Config;
use crate::normalize::{
    Activities, Community, CommunityStats, ERRORS_MAX, HOT_TOPICS_MAX, Health, LATEST_TOPICS_MAX,
    Personal, SCHEMA_VERSION, Snapshot, SourceStatus, SourceStatuses, TopicItem, build_topic_item,
    format_iso,
};
use crate::sources::forum_public::RawTopic;
use crate::store::{SourceStateRow, Store};
use chrono::{DateTime, Duration, Local, NaiveDate, Utc};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Duration as StdDuration;

pub const HTTP_TIMEOUT_SECS: u64 = 15;

/// 论坛 HTTP 请求统计（总数、失败数、最近失败时间），仅用于管理界面展示。
#[derive(Debug, Default)]
pub struct RequestMetrics {
    total: AtomicU64,
    failed: AtomicU64,
    last_error_at: RwLock<Option<String>>,
}

impl RequestMetrics {
    pub fn record(&self, ok: bool) {
        self.total.fetch_add(1, Ordering::Relaxed);
        if !ok {
            self.failed.fetch_add(1, Ordering::Relaxed);
            let now = crate::normalize::now_iso();
            let mut guard = self
                .last_error_at
                .write()
                .unwrap_or_else(|error| error.into_inner());
            *guard = Some(now);
        }
    }

    pub fn snapshot(&self) -> RequestMetricsView {
        RequestMetricsView {
            total: self.total.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            last_error_at: self
                .last_error_at
                .read()
                .unwrap_or_else(|error| error.into_inner())
                .clone(),
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestMetricsView {
    pub total: u64,
    pub failed: u64,
    pub last_error_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKey {
    About,
    Latest,
    Top,
    Categories,
    Activities,
    ForumPrivate,
}

impl SourceKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::About => "about",
            Self::Latest => "latest",
            Self::Top => "top",
            Self::Categories => "categories",
            Self::Activities => "activities",
            Self::ForumPrivate => "forum_private",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "about" => Some(Self::About),
            "latest" => Some(Self::Latest),
            "top" => Some(Self::Top),
            "categories" => Some(Self::Categories),
            "activities" => Some(Self::Activities),
            "forum_private" => Some(Self::ForumPrivate),
            _ => None,
        }
    }

    pub fn public_keys() -> [SourceKey; 5] {
        [
            Self::About,
            Self::Latest,
            Self::Top,
            Self::Categories,
            Self::Activities,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct SourceTracker {
    pub status: SourceStatus,
    pub last_success_at: Option<String>,
    pub last_attempt_at: Option<String>,
    pub last_error: Option<String>,
}

impl Default for SourceTracker {
    fn default() -> Self {
        Self {
            status: SourceStatus::Disabled,
            last_success_at: None,
            last_attempt_at: None,
            last_error: None,
        }
    }
}

impl SourceTracker {
    pub fn mark_ok(&mut self, now: &str) {
        self.status = SourceStatus::Ok;
        self.last_success_at = Some(now.to_string());
        self.last_attempt_at = Some(now.to_string());
        self.last_error = None;
    }

    pub fn mark_degraded(&mut self, now: &str, error: &str) {
        self.status = SourceStatus::Degraded;
        self.last_attempt_at = Some(now.to_string());
        self.last_error = Some(sanitize_error(error));
    }

    pub fn mark_error(&mut self, now: &str, error: &str) {
        self.status = SourceStatus::Error;
        self.last_attempt_at = Some(now.to_string());
        self.last_error = Some(sanitize_error(error));
    }

    pub fn mark_disabled(&mut self) {
        self.status = SourceStatus::Disabled;
        self.last_error = None;
    }

    fn to_row(&self, source: &str) -> SourceStateRow {
        SourceStateRow {
            source: source.to_string(),
            last_success_at: self.last_success_at.clone(),
            last_attempt_at: self.last_attempt_at.clone(),
            last_status: self.status.as_str().to_string(),
            last_error: self.last_error.clone(),
        }
    }
}

pub fn sanitize_error(error: &str) -> String {
    let compact = error.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= 160 {
        compact
    } else {
        let mut shortened: String = compact.chars().take(159).collect();
        shortened.push('…');
        shortened
    }
}

fn parse_status(value: &str) -> SourceStatus {
    match value {
        "ok" => SourceStatus::Ok,
        "degraded" => SourceStatus::Degraded,
        "error" => SourceStatus::Error,
        _ => SourceStatus::Disabled,
    }
}

#[derive(Debug, Clone, Default)]
pub struct SourceTrackers {
    pub about: SourceTracker,
    pub latest: SourceTracker,
    pub top: SourceTracker,
    pub categories: SourceTracker,
    pub activities: SourceTracker,
    pub forum_private: SourceTracker,
}

impl SourceTrackers {
    pub fn get(&self, key: SourceKey) -> &SourceTracker {
        match key {
            SourceKey::About => &self.about,
            SourceKey::Latest => &self.latest,
            SourceKey::Top => &self.top,
            SourceKey::Categories => &self.categories,
            SourceKey::Activities => &self.activities,
            SourceKey::ForumPrivate => &self.forum_private,
        }
    }

    pub fn get_mut(&mut self, key: SourceKey) -> &mut SourceTracker {
        match key {
            SourceKey::About => &mut self.about,
            SourceKey::Latest => &mut self.latest,
            SourceKey::Top => &mut self.top,
            SourceKey::Categories => &mut self.categories,
            SourceKey::Activities => &mut self.activities,
            SourceKey::ForumPrivate => &mut self.forum_private,
        }
    }

    pub fn aggregate_public(&self) -> SourceStatus {
        let statuses = [
            self.about.status,
            self.latest.status,
            self.top.status,
            self.categories.status,
            self.activities.status,
        ];
        let ok = statuses
            .iter()
            .filter(|status| **status == SourceStatus::Ok)
            .count();
        let degraded = statuses
            .iter()
            .filter(|status| **status == SourceStatus::Degraded)
            .count();
        let error = statuses
            .iter()
            .filter(|status| **status == SourceStatus::Error)
            .count();
        if ok == statuses.len() {
            SourceStatus::Ok
        } else if ok > 0 || degraded > 0 {
            SourceStatus::Degraded
        } else if error > 0 {
            SourceStatus::Error
        } else {
            SourceStatus::Disabled
        }
    }

    pub fn errors(&self, include_private: bool) -> Vec<String> {
        let mut errors = Vec::new();
        for key in SourceKey::public_keys() {
            let tracker = self.get(key);
            if tracker.status != SourceStatus::Ok
                && let Some(error) = &tracker.last_error
            {
                errors.push(format!("{}: {error}", key.as_str()));
            }
        }
        if include_private
            && self.forum_private.status != SourceStatus::Ok
            && let Some(error) = &self.forum_private.last_error
        {
            errors.push(format!("forum_private: {error}"));
        }
        errors.truncate(ERRORS_MAX);
        errors
    }

    fn apply_row(&mut self, row: &SourceStateRow) {
        let Some(key) = SourceKey::from_str(&row.source) else {
            return;
        };
        let tracker = self.get_mut(key);
        tracker.status = parse_status(&row.last_status);
        tracker.last_success_at = row.last_success_at.clone();
        tracker.last_attempt_at = row.last_attempt_at.clone();
        tracker.last_error = row.last_error.clone().map(|error| sanitize_error(&error));
    }
}

#[derive(Debug, Clone, Default)]
pub struct RuntimeState {
    pub has_public: bool,
    pub generated_at: Option<String>,
    pub stats: CommunityStats,
    pub latest_topics: Vec<TopicItem>,
    pub hot_topics: Vec<TopicItem>,
    pub latest_raw: Vec<RawTopic>,
    pub top_raw: Vec<RawTopic>,
    pub categories: HashMap<u64, String>,
    pub activities: Activities,
    pub activity_candidates: Option<Vec<RawTopic>>,
    pub personal: Personal,
    pub had_session: bool,
    pub trackers: SourceTrackers,
    pub device_last_pull_at: Option<String>,
    pub device_pull_count: u64,
}

pub struct Collector {
    pub config: Config,
    pub data_dir: PathBuf,
    pub store: Store,
    pub client: reqwest::Client,
    pub state: RwLock<RuntimeState>,
    pub config_error: Option<String>,
    pub api_error: RwLock<Option<String>>,
    pub metrics: Arc<RequestMetrics>,
    /// 个人数据刷新单飞保护：后台循环与手动检查不会并发请求论坛。
    pub private_refreshing: AtomicBool,
}

impl Collector {
    pub fn new(
        config: Config,
        data_dir: PathBuf,
        config_error: Option<String>,
    ) -> Result<Arc<Self>, String> {
        let client = reqwest::Client::builder()
            .timeout(StdDuration::from_secs(HTTP_TIMEOUT_SECS))
            .build()
            .map_err(|error| format!("创建 HTTP 客户端失败: {error}"))?;
        let store = Store::new(data_dir.join("collector.db"));
        store
            .init()
            .map_err(|error| format!("初始化 SQLite 失败: {error}"))?;

        let collector = Arc::new(Self {
            config,
            data_dir,
            store,
            client,
            state: RwLock::new(RuntimeState::default()),
            config_error,
            api_error: RwLock::new(None),
            metrics: Arc::new(RequestMetrics::default()),
            private_refreshing: AtomicBool::new(false),
        });
        collector.restore();
        Ok(collector)
    }

    /// 记录一次有效的设备快照拉取（用于引导安装流程确认设备已连上）。
    pub fn record_device_pull(&self) {
        let now = crate::normalize::now_iso();
        let mut state = self.write_state();
        state.device_last_pull_at = Some(now);
        state.device_pull_count = state.device_pull_count.saturating_add(1);
    }

    pub fn read_state(&self) -> RwLockReadGuard<'_, RuntimeState> {
        self.state.read().unwrap_or_else(|error| error.into_inner())
    }

    pub fn write_state(&self) -> RwLockWriteGuard<'_, RuntimeState> {
        self.state
            .write()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub fn set_api_error(&self, message: Option<String>) {
        let mut guard = self
            .api_error
            .write()
            .unwrap_or_else(|error| error.into_inner());
        *guard = message;
    }

    pub fn api_error(&self) -> Option<String> {
        self.api_error
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn restore(&self) {
        let snapshot = match self.store.load_latest_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                tracing::warn!("读取历史公开快照失败: {error}");
                None
            }
        };
        let source_states = match self.store.load_source_states() {
            Ok(states) => states,
            Err(error) => {
                tracing::warn!("读取来源健康状态失败: {error}");
                Vec::new()
            }
        };

        let mut state = self.write_state();
        for row in &source_states {
            state.trackers.apply_row(row);
        }
        // 启动后尚未验证登录态，个人来源一律视为未启用，避免沿用上次进程的状态。
        state.trackers.forum_private.mark_disabled();
        if let Some(snapshot) = snapshot {
            state.has_public = true;
            state.generated_at = Some(snapshot.generated_at.clone());
            state.stats = snapshot.community.stats;
            state.latest_topics = snapshot.community.latest_topics;
            state.hot_topics = snapshot.community.hot_topics;
            state.activities = snapshot.activities;
            state.personal = Personal::disabled();
            state.had_session = false;
            if source_states.is_empty() {
                state.trackers.latest.status = snapshot.health.sources.forum_public;
                state.trackers.latest.last_success_at = snapshot.health.last_success_at;
            }
            tracing::info!(
                generated_at = %snapshot.generated_at,
                "已从 SQLite 恢复公开快照（个人数据为 disabled）"
            );
        } else {
            tracing::info!("SQLite 中没有历史公开快照，等待首次采集");
        }
    }

    pub fn rebuild_public(&self, now: DateTime<Utc>, mark_success: bool) -> Option<Snapshot> {
        self.rebuild_public_at(now, Local::now().date_naive(), mark_success)
    }

    pub fn rebuild_public_at(
        &self,
        now: DateTime<Utc>,
        today: NaiveDate,
        mark_success: bool,
    ) -> Option<Snapshot> {
        let mut state = self.write_state();
        if mark_success {
            state.has_public = true;
            state.generated_at = Some(format_iso(now));
        }
        if !state.has_public {
            return None;
        }

        let latest_topics = if state.latest_raw.is_empty() {
            state.latest_topics.clone()
        } else {
            state
                .latest_raw
                .iter()
                .map(|raw| build_topic_item(raw, &state.categories))
                .collect::<Vec<_>>()
        };
        let hot_topics = if state.top_raw.is_empty() {
            state.hot_topics.clone()
        } else {
            state
                .top_raw
                .iter()
                .map(|raw| build_topic_item(raw, &state.categories))
                .collect::<Vec<_>>()
        };
        let mut latest_topics = latest_topics;
        let mut hot_topics = hot_topics;
        latest_topics.truncate(LATEST_TOPICS_MAX);
        hot_topics.truncate(HOT_TOPICS_MAX);
        state.latest_topics = latest_topics.clone();
        state.hot_topics = hot_topics.clone();

        if let Some(candidates) = &state.activity_candidates {
            state.activities =
                activities::compute_activities(candidates, &state.categories, &self.config, today);
        }

        let health = build_health(&self.config, &state, false, now);
        let public_snapshot = Snapshot {
            schema_version: SCHEMA_VERSION,
            generated_at: state.generated_at.clone().unwrap_or_default(),
            community: Community {
                stats: state.stats.clone(),
                latest_topics,
                hot_topics,
            },
            activities: state.activities.clone(),
            personal: Personal::disabled(),
            health,
        };
        Some(public_snapshot)
    }

    pub fn build_api_snapshot(&self) -> Option<Snapshot> {
        let state = self.read_state();
        if !state.has_public {
            return None;
        }
        let health = build_health(&self.config, &state, true, Utc::now());
        Some(Snapshot {
            schema_version: SCHEMA_VERSION,
            generated_at: state.generated_at.clone().unwrap_or_default(),
            community: Community {
                stats: state.stats.clone(),
                latest_topics: state.latest_topics.clone(),
                hot_topics: state.hot_topics.clone(),
            },
            activities: state.activities.clone(),
            personal: state.personal.clone(),
            health,
        })
    }

    pub fn health_response(&self) -> HealthResponse {
        let state = self.read_state();
        let public_status = state.trackers.aggregate_public();
        let ok =
            state.has_public && public_status == SourceStatus::Ok && self.api_error().is_none();
        HealthResponse {
            status: if ok { "ok" } else { "degraded" }.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            last_success_at: state.generated_at.clone(),
        }
    }

    pub async fn persist_public(&self, snapshot: Snapshot) {
        let store = self.store.clone();
        let result =
            tauri::async_runtime::spawn_blocking(move || store.save_snapshot(&snapshot)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!("保存公开快照到 SQLite 失败: {error}"),
            Err(error) => tracing::warn!("保存公开快照任务失败: {error}"),
        }
    }

    pub async fn persist_source_state(&self, key: SourceKey) {
        let row = {
            let state = self.read_state();
            state.trackers.get(key).to_row(key.as_str())
        };
        let store = self.store.clone();
        let result =
            tauri::async_runtime::spawn_blocking(move || store.save_source_state(&row)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!("保存来源状态失败: {error}"),
            Err(error) => tracing::warn!("保存来源状态任务失败: {error}"),
        }
    }

    pub async fn cleanup_store(&self) {
        let store = self.store.clone();
        let result = tauri::async_runtime::spawn_blocking(move || store.cleanup()).await;
        match result {
            Ok(Ok(deleted)) => {
                if deleted > 0 {
                    tracing::info!(deleted, "清理过期 SQLite 快照");
                }
            }
            Ok(Err(error)) => tracing::warn!("清理 SQLite 失败: {error}"),
            Err(error) => tracing::warn!("清理 SQLite 任务失败: {error}"),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub last_success_at: Option<String>,
}

fn build_health(
    config: &Config,
    state: &RuntimeState,
    include_private: bool,
    now: DateTime<Utc>,
) -> Health {
    let public_status = state.trackers.aggregate_public();
    let private_status = if include_private {
        state.trackers.forum_private.status
    } else {
        SourceStatus::Disabled
    };
    let stale = if !state.has_public || public_status != SourceStatus::Ok {
        true
    } else if let Some(generated_at) = &state.generated_at {
        match DateTime::parse_from_rfc3339(generated_at) {
            Ok(parsed) => {
                let max_age = Duration::seconds((config.forum_public_sec as i64 * 3).max(180));
                now - parsed.with_timezone(&Utc) > max_age
            }
            Err(_) => true,
        }
    } else {
        true
    };
    Health {
        stale,
        last_success_at: state.generated_at.clone(),
        sources: SourceStatuses {
            forum_public: public_status,
            forum_private: private_status,
        },
        errors: state.trackers.errors(include_private),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::PersonalStatus;
    use tempfile::tempdir;

    fn collector() -> (Arc<Collector>, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let collector = Collector::new(Config::default(), dir.path().to_path_buf(), None).unwrap();
        (collector, dir)
    }

    #[test]
    fn restores_public_snapshot_with_disabled_personal() {
        let dir = tempdir().unwrap();
        let data_dir = dir.path().to_path_buf();
        let config = Config::default();
        {
            let collector = Collector::new(config.clone(), data_dir.clone(), None).unwrap();
            {
                let mut state = collector.write_state();
                state.stats.topics_count = Some(123);
                state.latest_raw = vec![RawTopic {
                    id: 1,
                    title: "测试话题".to_string(),
                    ..Default::default()
                }];
                state.trackers.latest.mark_ok("2026-12-27T12:00:00Z");
                state.personal = Personal {
                    status: PersonalStatus::Ok,
                    username: Some("demo".to_string()),
                    ..Personal::default()
                };
            }
            let now = DateTime::parse_from_rfc3339("2026-12-27T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc);
            let snapshot = collector
                .rebuild_public_at(now, NaiveDate::from_ymd_opt(2026, 12, 27).unwrap(), true)
                .unwrap();
            collector
                .store
                .save_snapshot(&snapshot.public_only())
                .unwrap();
        }
        let restored = Collector::new(config, data_dir, None).unwrap();
        let snapshot = restored.build_api_snapshot().unwrap();
        assert_eq!(snapshot.community.stats.topics_count, Some(123));
        assert_eq!(snapshot.personal.status, PersonalStatus::Disabled);
        assert!(snapshot.personal.username.is_none());
        assert_eq!(snapshot.community.latest_topics[0].title, "测试话题");
        assert_eq!(
            snapshot.health.sources.forum_private,
            SourceStatus::Disabled
        );
    }

    #[test]
    fn failed_source_keeps_previous_data_and_marks_stale() {
        let (collector, _dir) = collector();
        let now = DateTime::parse_from_rfc3339("2026-12-27T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let today = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        {
            let mut state = collector.write_state();
            state.stats.topics_count = Some(100);
            state.latest_raw = vec![RawTopic {
                id: 1,
                title: "旧的最新话题".to_string(),
                ..Default::default()
            }];
            state.trackers.latest.mark_ok("2026-12-27T12:00:00Z");
            state.trackers.about.mark_ok("2026-12-27T12:00:00Z");
            state.trackers.top.mark_ok("2026-12-27T12:00:00Z");
            state.trackers.categories.mark_ok("2026-12-27T12:00:00Z");
            state.trackers.activities.mark_ok("2026-12-27T12:00:00Z");
        }
        let first = collector.rebuild_public_at(now, today, true).unwrap();
        assert_eq!(first.community.latest_topics[0].title, "旧的最新话题");
        assert!(!first.health.stale);

        {
            let mut state = collector.write_state();
            state
                .trackers
                .latest
                .mark_error("2026-12-27T12:01:00Z", "HTTP 500");
        }
        let second = collector.rebuild_public_at(now, today, false).unwrap();
        assert_eq!(second.community.latest_topics[0].title, "旧的最新话题");
        assert_eq!(second.generated_at, "2026-12-27T12:00:00Z");
        assert!(second.health.stale);
        assert_eq!(second.health.sources.forum_public, SourceStatus::Degraded);
        assert_eq!(
            second.health.errors.first().map(String::as_str),
            Some("latest: HTTP 500")
        );
    }

    #[test]
    fn no_public_snapshot_returns_none() {
        let (collector, _dir) = collector();
        assert!(collector.build_api_snapshot().is_none());
        assert_eq!(collector.health_response().status, "degraded");
    }

    #[test]
    fn request_metrics_counts_success_and_failure() {
        let metrics = RequestMetrics::default();
        metrics.record(true);
        metrics.record(false);
        let view = metrics.snapshot();
        assert_eq!(view.total, 2);
        assert_eq!(view.failed, 1);
        assert!(view.last_error_at.is_some());
    }
}

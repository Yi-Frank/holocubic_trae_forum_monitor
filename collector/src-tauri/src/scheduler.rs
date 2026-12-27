use crate::activities;
use crate::auth::{self, PrivateRefreshKind};
use crate::normalize::now_iso;
use crate::sources::FetchError;
use crate::sources::forum_public::{ForumPublicClient, RawTopic};
use crate::state::{Collector, SourceKey};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tokio::time::Instant;

pub const BACKOFF_INITIAL: Duration = Duration::from_secs(30);
pub const BACKOFF_MAX: Duration = Duration::from_secs(900);
pub const ABOUT_SEC: u64 = 300;
pub const TOP_SEC: u64 = 300;
pub const CATEGORIES_SEC: u64 = 3600;
pub const CLEANUP_SEC: u64 = 3600;
pub const ACTIVITY_PAGE_LIMIT: u32 = 2;
pub const SEARCH_MAX_KEYWORDS: usize = 10;
pub const SEARCH_DELAY: Duration = Duration::from_millis(250);
const DISCOURSE_PAGE_SIZE: usize = 30;

pub fn backoff_delay(failures: u32, initial: Duration, max: Duration) -> Duration {
    let exponent = failures.saturating_sub(1).min(10);
    let factor = 1u32 << exponent;
    initial.saturating_mul(factor).min(max)
}

pub fn retry_after_or_backoff(retry_after: Option<u64>, failures: u32) -> Duration {
    match retry_after {
        Some(seconds) => Duration::from_secs(seconds.clamp(1, BACKOFF_MAX.as_secs())),
        None => backoff_delay(failures, BACKOFF_INITIAL, BACKOFF_MAX),
    }
}

pub async fn run_public_loop(collector: Arc<Collector>) {
    let client = ForumPublicClient::new(collector.client.clone(), Some(collector.metrics.clone()));
    let mut failures: HashMap<SourceKey, u32> = HashMap::new();
    let mut next_due: HashMap<SourceKey, Instant> = HashMap::new();
    let start = Instant::now();
    let keys = [
        SourceKey::Categories,
        SourceKey::About,
        SourceKey::Latest,
        SourceKey::Top,
    ];
    for key in keys {
        next_due.insert(key, start);
    }

    loop {
        let mut any_success = false;
        let mut attempted: Vec<SourceKey> = Vec::new();

        for key in keys {
            let due = *next_due.get(&key).unwrap_or(&start);
            if Instant::now() < due {
                continue;
            }
            attempted.push(key);

            let result: Result<(), FetchError> = match key {
                SourceKey::Categories => client.fetch_categories().await.map(|categories| {
                    let now = now_iso();
                    let mut state = collector.write_state();
                    state.categories = categories;
                    state.trackers.categories.mark_ok(&now);
                }),
                SourceKey::About => client.fetch_about().await.map(|stats| {
                    let now = now_iso();
                    let mut state = collector.write_state();
                    state.stats = stats;
                    state.trackers.about.mark_ok(&now);
                }),
                SourceKey::Latest => client.fetch_latest().await.map(|topics| {
                    let now = now_iso();
                    let mut state = collector.write_state();
                    state.latest_raw = topics;
                    state.trackers.latest.mark_ok(&now);
                }),
                SourceKey::Top => client.fetch_top().await.map(|topics| {
                    let now = now_iso();
                    let mut state = collector.write_state();
                    state.top_raw = topics;
                    state.trackers.top.mark_ok(&now);
                }),
                _ => Ok(()),
            };

            match result {
                Ok(()) => {
                    failures.insert(key, 0);
                    let interval = match key {
                        SourceKey::Categories => CATEGORIES_SEC,
                        SourceKey::About => ABOUT_SEC,
                        SourceKey::Latest => collector.config.forum_public_sec,
                        SourceKey::Top => TOP_SEC,
                        _ => 60,
                    };
                    next_due.insert(key, Instant::now() + Duration::from_secs(interval));
                    any_success = true;
                    tracing::debug!(source = key.as_str(), "公开数据源采集成功");
                }
                Err(error) => {
                    let count = failures.entry(key).or_insert(0);
                    *count = count.saturating_add(1);
                    let delay = retry_after_or_backoff(error.retry_after_secs(), *count);
                    next_due.insert(key, Instant::now() + delay);
                    let now = now_iso();
                    {
                        let mut state = collector.write_state();
                        state
                            .trackers
                            .get_mut(key)
                            .mark_error(&now, &error.describe());
                    }
                    tracing::warn!(
                        source = key.as_str(),
                        error = %error.describe(),
                        retry_in_secs = delay.as_secs(),
                        "公开数据源采集失败"
                    );
                }
            }
        }

        if !attempted.is_empty() {
            for key in &attempted {
                collector.persist_source_state(*key).await;
            }
            let now = Utc::now();
            if let Some(snapshot) = collector.rebuild_public(now, any_success)
                && any_success
            {
                collector.persist_public(snapshot.public_only()).await;
            }
        }

        let now = Instant::now();
        let next = next_due
            .values()
            .min()
            .copied()
            .unwrap_or(now + Duration::from_secs(5));
        let sleep = next
            .saturating_duration_since(now)
            .min(Duration::from_secs(5))
            .max(Duration::from_millis(200));
        tokio::time::sleep(sleep).await;
    }
}

struct ActivityScanOutcome {
    candidates: Vec<RawTopic>,
    warning: Option<String>,
    candidate_count: usize,
}

struct ActivityScanError {
    message: String,
    retry_after: Option<u64>,
}

async fn scan_activities(
    collector: &Collector,
    client: &ForumPublicClient,
) -> Result<ActivityScanOutcome, ActivityScanError> {
    let config = &collector.config;
    let mut category_topics: Vec<RawTopic> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut any_category_ok = false;
    let mut retry_after: Option<u64> = None;

    for &category_id in &config.activity_categories {
        for page in 0..ACTIVITY_PAGE_LIMIT {
            match client.fetch_category_topics(category_id, page).await {
                Ok(topics) => {
                    any_category_ok = true;
                    let count = topics.len();
                    category_topics.extend(topics.into_iter().map(|mut raw| {
                        if raw.category_id.is_none() {
                            raw.category_id = Some(category_id);
                        }
                        raw
                    }));
                    if count < DISCOURSE_PAGE_SIZE {
                        break;
                    }
                }
                Err(error) => {
                    errors.push(format!("category {category_id}: {}", error.describe()));
                    retry_after = retry_after.or(error.retry_after_secs());
                    break;
                }
            }
        }
    }

    if !any_category_ok {
        return Err(ActivityScanError {
            message: errors
                .into_iter()
                .next()
                .unwrap_or_else(|| "activity scan failed".to_string()),
            retry_after,
        });
    }

    let pinned_topics: Vec<RawTopic> = {
        let state = collector.read_state();
        state
            .latest_raw
            .iter()
            .chain(state.top_raw.iter())
            .filter(|topic| topic.pinned)
            .cloned()
            .collect()
    };

    let keywords: Vec<String> = config
        .activity_keywords
        .iter()
        .map(|keyword| keyword.trim().to_string())
        .filter(|keyword| !keyword.is_empty())
        .take(SEARCH_MAX_KEYWORDS)
        .collect();
    let mut search_topics: Vec<RawTopic> = Vec::new();
    for (index, keyword) in keywords.iter().enumerate() {
        match client.search_topics(keyword).await {
            Ok(topics) => search_topics.extend(topics),
            Err(error) => {
                errors.push(format!("search: {}", error.describe()));
                retry_after = retry_after.or(error.retry_after_secs());
                if matches!(error, FetchError::Http { status: 429, .. }) {
                    break;
                }
            }
        }
        if index + 1 < keywords.len() {
            tokio::time::sleep(SEARCH_DELAY).await;
        }
    }

    let candidates =
        activities::discover_candidates(&category_topics, &pinned_topics, &search_topics, config);
    let candidate_count = candidates.len();
    for candidate in &candidates {
        tracing::debug!(
            id = candidate.id,
            category = ?candidate.category_id,
            pinned = candidate.pinned,
            title = %candidate.title,
            "活动候选"
        );
    }
    let warning = if errors.is_empty() {
        None
    } else {
        Some(errors.join("; "))
    };
    Ok(ActivityScanOutcome {
        candidates,
        warning,
        candidate_count,
    })
}

pub async fn run_activity_loop(collector: Arc<Collector>) {
    let client = ForumPublicClient::new(collector.client.clone(), Some(collector.metrics.clone()));
    let mut failures: u32 = 0;
    let mut next_due = Instant::now();

    loop {
        if Instant::now() >= next_due {
            let now = now_iso();
            match scan_activities(&collector, &client).await {
                Ok(outcome) => {
                    failures = 0;
                    {
                        let mut state = collector.write_state();
                        state.activity_candidates = Some(outcome.candidates);
                        if let Some(warning) = &outcome.warning {
                            state.trackers.activities.mark_degraded(&now, warning);
                        } else {
                            state.trackers.activities.mark_ok(&now);
                        }
                    }
                    collector.persist_source_state(SourceKey::Activities).await;
                    let now_utc = Utc::now();
                    if let Some(snapshot) = collector.rebuild_public(now_utc, true) {
                        collector.persist_public(snapshot.public_only()).await;
                    }
                    tracing::info!(
                        candidates = outcome.candidate_count,
                        degraded = outcome.warning.is_some(),
                        "活动扫描完成"
                    );
                    next_due =
                        Instant::now() + Duration::from_secs(collector.config.activity_scan_sec);
                }
                Err(error) => {
                    failures = failures.saturating_add(1);
                    let delay = retry_after_or_backoff(error.retry_after, failures);
                    next_due = Instant::now() + delay;
                    {
                        let mut state = collector.write_state();
                        state.trackers.activities.mark_error(&now, &error.message);
                    }
                    collector.persist_source_state(SourceKey::Activities).await;
                    let now_utc = Utc::now();
                    let _ = collector.rebuild_public(now_utc, false);
                    tracing::warn!(
                        error = %error.message,
                        retry_in_secs = delay.as_secs(),
                        "活动扫描失败"
                    );
                }
            }
        }
        let sleep = next_due
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(30))
            .max(Duration::from_millis(200));
        tokio::time::sleep(sleep).await;
    }
}

pub async fn run_private_loop(app: AppHandle, collector: Arc<Collector>) {
    let mut failures: u32 = 0;
    let mut next_due = Instant::now();

    loop {
        if Instant::now() >= next_due {
            let outcome = auth::refresh_private_once(&app, &collector).await;
            match outcome.kind {
                PrivateRefreshKind::Ok
                | PrivateRefreshKind::Disabled
                | PrivateRefreshKind::Expired => {
                    failures = 0;
                    next_due =
                        Instant::now() + Duration::from_secs(collector.config.forum_private_sec);
                }
                PrivateRefreshKind::Error => {
                    failures = failures.saturating_add(1);
                    let delay = backoff_delay(failures, BACKOFF_INITIAL, BACKOFF_MAX);
                    next_due = Instant::now() + delay;
                }
            }
        }
        let sleep = next_due
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(15))
            .max(Duration::from_millis(200));
        tokio::time::sleep(sleep).await;
    }
}

pub async fn run_cleanup_loop(collector: Arc<Collector>) {
    loop {
        collector.cleanup_store().await;
        tokio::time::sleep(Duration::from_secs(CLEANUP_SEC)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_starts_at_30s_and_caps_at_15m() {
        assert_eq!(
            backoff_delay(1, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(30)
        );
        assert_eq!(
            backoff_delay(2, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(60)
        );
        assert_eq!(
            backoff_delay(3, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(120)
        );
        assert_eq!(
            backoff_delay(4, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(240)
        );
        assert_eq!(
            backoff_delay(5, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(480)
        );
        assert_eq!(
            backoff_delay(6, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(900)
        );
        assert_eq!(
            backoff_delay(20, BACKOFF_INITIAL, BACKOFF_MAX),
            Duration::from_secs(900)
        );
    }

    #[test]
    fn retry_after_is_honored_and_clamped() {
        assert_eq!(retry_after_or_backoff(Some(45), 1), Duration::from_secs(45));
        assert_eq!(retry_after_or_backoff(Some(0), 1), Duration::from_secs(1));
        assert_eq!(
            retry_after_or_backoff(Some(9999), 1),
            Duration::from_secs(900)
        );
        assert_eq!(retry_after_or_backoff(None, 2), Duration::from_secs(60));
    }
}

use super::{FORUM_BASE_URL, FetchError, get_json};
use crate::normalize::{CommunityStats, clean_title, normalize_timestamp};
use crate::state::RequestMetrics;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct RawTopic {
    pub id: u64,
    pub title: String,
    pub category_id: Option<u64>,
    pub views: Option<u64>,
    pub posts_count: Option<u64>,
    pub reply_count: Option<u64>,
    pub like_count: Option<u64>,
    pub created_at: Option<String>,
    pub last_posted_at: Option<String>,
    pub pinned: bool,
    pub tags: Vec<String>,
}

impl RawTopic {
    pub fn merge_from(&mut self, other: &RawTopic) {
        if self.title.trim().is_empty() && !other.title.trim().is_empty() {
            self.title = other.title.clone();
        }
        if self.category_id.is_none() {
            self.category_id = other.category_id;
        }
        self.views = max_option(self.views, other.views);
        self.posts_count = max_option(self.posts_count, other.posts_count);
        self.reply_count = max_option(self.reply_count, other.reply_count);
        self.like_count = max_option(self.like_count, other.like_count);
        if self.created_at.is_none() {
            self.created_at = other.created_at.clone();
        }
        if self.last_posted_at.is_none() {
            self.last_posted_at = other.last_posted_at.clone();
        }
        self.pinned = self.pinned || other.pinned;
        for tag in &other.tags {
            if !self.tags.iter().any(|existing| existing == tag) {
                self.tags.push(tag.clone());
            }
        }
    }
}

fn max_option(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

pub struct ForumPublicClient {
    base_url: String,
    client: reqwest::Client,
    metrics: Option<Arc<RequestMetrics>>,
}

impl ForumPublicClient {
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

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub async fn fetch_about(&self) -> Result<CommunityStats, FetchError> {
        let value = get_json(
            &self.client,
            &self.url("/about.json"),
            None,
            self.metrics.as_deref(),
        )
        .await?;
        parse_about(&value)
    }

    pub async fn fetch_latest(&self) -> Result<Vec<RawTopic>, FetchError> {
        let value = get_json(
            &self.client,
            &self.url("/latest.json"),
            None,
            self.metrics.as_deref(),
        )
        .await?;
        parse_topic_list(&value)
    }

    pub async fn fetch_top(&self) -> Result<Vec<RawTopic>, FetchError> {
        let value = get_json(
            &self.client,
            &self.url("/top.json"),
            None,
            self.metrics.as_deref(),
        )
        .await?;
        parse_topic_list(&value)
    }

    pub async fn fetch_categories(&self) -> Result<HashMap<u64, String>, FetchError> {
        let value = get_json(
            &self.client,
            &self.url("/categories.json"),
            None,
            self.metrics.as_deref(),
        )
        .await?;
        parse_categories(&value)
    }

    pub async fn fetch_category_topics(
        &self,
        category_id: u64,
        page: u32,
    ) -> Result<Vec<RawTopic>, FetchError> {
        let path = if page == 0 {
            format!("/c/{category_id}.json")
        } else {
            format!("/c/{category_id}.json?page={page}")
        };
        let value = get_json(
            &self.client,
            &self.url(&path),
            None,
            self.metrics.as_deref(),
        )
        .await?;
        parse_topic_list(&value)
    }

    pub async fn search_topics(&self, keyword: &str) -> Result<Vec<RawTopic>, FetchError> {
        let mut url =
            reqwest::Url::parse(&self.url("/search.json")).map_err(|_| FetchError::Network)?;
        url.query_pairs_mut().append_pair("q", keyword);
        let value = get_json(&self.client, url.as_str(), None, self.metrics.as_deref()).await?;
        parse_search_topics(&value)
    }
}

pub fn parse_about(value: &Value) -> Result<CommunityStats, FetchError> {
    let stats = value
        .pointer("/about/stats")
        .and_then(Value::as_object)
        .ok_or(FetchError::Parse)?;
    let number = |key: &str| stats.get(key).and_then(Value::as_u64);
    Ok(CommunityStats {
        topics_count: number("topics_count"),
        posts_count: number("posts_count"),
        users_count: number("users_count"),
        active_users_last_day: number("active_users_last_day"),
        posts_last_day: number("posts_last_day"),
    })
}

pub fn parse_topic_list(value: &Value) -> Result<Vec<RawTopic>, FetchError> {
    let topics = value
        .pointer("/topic_list/topics")
        .and_then(Value::as_array)
        .ok_or(FetchError::Parse)?;
    Ok(topics.iter().filter_map(parse_topic).collect())
}

pub fn parse_search_topics(value: &Value) -> Result<Vec<RawTopic>, FetchError> {
    let topics = value
        .get("topics")
        .and_then(Value::as_array)
        .ok_or(FetchError::Parse)?;
    Ok(topics.iter().filter_map(parse_topic).collect())
}

pub fn parse_categories(value: &Value) -> Result<HashMap<u64, String>, FetchError> {
    let categories = value
        .pointer("/category_list/categories")
        .and_then(Value::as_array)
        .ok_or(FetchError::Parse)?;
    let mut map = HashMap::new();
    for category in categories {
        collect_category(category, &mut map);
    }
    Ok(map)
}

fn collect_category(value: &Value, map: &mut HashMap<u64, String>) {
    let Some(id) = value.get("id").and_then(Value::as_u64) else {
        return;
    };
    if let Some(name) = value.get("name").and_then(Value::as_str) {
        let name = clean_title(name);
        if !name.is_empty() {
            map.insert(id, name);
        }
    }
    if let Some(children) = value.get("subcategory_list").and_then(Value::as_array) {
        for child in children {
            collect_category(child, map);
        }
    }
}

pub fn parse_topic(value: &Value) -> Option<RawTopic> {
    let id = value.get("id").and_then(Value::as_u64)?;
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .map(clean_title)
        .filter(|text| !text.is_empty())
        .or_else(|| {
            value
                .get("fancy_title")
                .and_then(Value::as_str)
                .map(clean_title)
                .filter(|text| !text.is_empty())
        })?;

    let tags = value
        .get("tags")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .or_else(|| item.get("name").and_then(Value::as_str).map(str::to_string))
                })
                .filter(|tag| !tag.trim().is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let pinned = value
        .get("pinned")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || value
            .get("pinned_globally")
            .and_then(Value::as_bool)
            .unwrap_or(false);

    Some(RawTopic {
        id,
        title,
        category_id: value.get("category_id").and_then(Value::as_u64),
        views: value.get("views").and_then(Value::as_u64),
        posts_count: value.get("posts_count").and_then(Value::as_u64),
        reply_count: value.get("reply_count").and_then(Value::as_u64),
        like_count: value.get("like_count").and_then(Value::as_u64),
        created_at: value
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(normalize_timestamp),
        last_posted_at: value
            .get("last_posted_at")
            .and_then(Value::as_str)
            .and_then(normalize_timestamp),
        pinned,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOUT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/about.json"
    ));
    const LATEST: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/latest.json"
    ));
    const CATEGORIES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/categories.json"
    ));
    const SEARCH: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/search.json"
    ));

    #[test]
    fn parses_about_stats() {
        let value: Value = serde_json::from_str(ABOUT).unwrap();
        let stats = parse_about(&value).unwrap();
        assert_eq!(stats.topics_count, Some(101_987));
        assert_eq!(stats.posts_count, Some(839_011));
        assert_eq!(stats.users_count, Some(168_742));
        assert_eq!(stats.active_users_last_day, Some(1_414));
        assert_eq!(stats.posts_last_day, Some(600));
    }

    #[test]
    fn parses_latest_topics() {
        let value: Value = serde_json::from_str(LATEST).unwrap();
        let topics = parse_topic_list(&value).unwrap();
        assert_eq!(topics.len(), 2);
        assert!(topics[0].pinned);
        assert_eq!(topics[0].id, 616_776);
        assert_eq!(topics[0].category_id, Some(29));
        assert_eq!(topics[0].views, Some(1_519));
        assert_eq!(topics[0].like_count, Some(1_164));
        assert_eq!(
            topics[0].created_at.as_deref(),
            Some("2026-12-23T03:51:31Z")
        );
        assert!(!topics[1].pinned);
    }

    #[test]
    fn parses_categories_with_nested() {
        let value: Value = serde_json::from_str(CATEGORIES).unwrap();
        let map = parse_categories(&value).unwrap();
        assert_eq!(map.get(&29).map(String::as_str), Some("福利活动"));
        assert_eq!(map.get(&44).map(String::as_str), Some("官方训练营"));
        assert_eq!(map.get(&4).map(String::as_str), Some("官方公告"));
    }

    #[test]
    fn parses_search_topics() {
        let value: Value = serde_json::from_str(SEARCH).unwrap();
        let topics = parse_search_topics(&value).unwrap();
        assert_eq!(topics.len(), 2);
        assert_eq!(topics[0].id, 613_312);
        assert!(topics[0].pinned);
        assert_eq!(topics[0].posts_count, Some(25));
    }

    #[test]
    fn invalid_about_is_parse_error() {
        let value = serde_json::json!({"about": {}});
        assert_eq!(parse_about(&value).unwrap_err(), FetchError::Parse);
    }

    #[tokio::test]
    async fn fetches_from_mock_server_and_handles_429() {
        use axum::Router;
        use axum::http::{HeaderValue, StatusCode, header};
        use axum::routing::get;

        let app = Router::new()
            .route("/about.json", get(|| async { ABOUT }))
            .route("/latest.json", get(|| async { LATEST }))
            .route("/search.json", get(|| async { SEARCH }))
            .route(
                "/c/99.json",
                get(|| async {
                    (
                        StatusCode::TOO_MANY_REQUESTS,
                        [(header::RETRY_AFTER, HeaderValue::from_static("45"))],
                        "",
                    )
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client =
            ForumPublicClient::with_base_url(format!("http://{addr}"), reqwest::Client::new());
        assert_eq!(
            client.fetch_about().await.unwrap().topics_count,
            Some(101_987)
        );
        assert_eq!(client.fetch_latest().await.unwrap().len(), 2);
        assert_eq!(client.search_topics("活动").await.unwrap().len(), 2);
        let error = client.fetch_category_topics(99, 0).await.unwrap_err();
        assert_eq!(
            error,
            FetchError::Http {
                status: 429,
                retry_after: Some(45)
            }
        );
    }
}

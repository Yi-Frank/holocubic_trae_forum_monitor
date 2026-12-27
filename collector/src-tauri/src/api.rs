use crate::state::Collector;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::get;
use std::sync::Arc;
use subtle::ConstantTimeEq;

pub const TOKEN_HEADER: &str = "x-device-token";

pub fn router(collector: Arc<Collector>) -> Router {
    Router::new()
        .route(
            "/api/v1/health",
            get(health_handler).fallback(method_not_allowed),
        )
        .route(
            "/api/v1/snapshot",
            get(snapshot_handler).fallback(method_not_allowed),
        )
        .fallback(not_found)
        .with_state(collector)
}

pub async fn serve(listener: tokio::net::TcpListener, collector: Arc<Collector>) {
    let app = router(collector);
    if let Err(error) = axum::serve(listener, app).await {
        tracing::error!("本地 HTTP 服务异常退出: {error}");
    }
}

async fn health_handler(State(collector): State<Arc<Collector>>, headers: HeaderMap) -> Response {
    if let Some(response) = authorize(&collector, &headers) {
        return response;
    }
    match serde_json::to_string(&collector.health_response()) {
        Ok(body) => json_response(StatusCode::OK, body.into_bytes()),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "failed to encode health response",
        ),
    }
}

async fn snapshot_handler(State(collector): State<Arc<Collector>>, headers: HeaderMap) -> Response {
    if let Some(response) = authorize(&collector, &headers) {
        return response;
    }
    let Some(snapshot) = collector.build_api_snapshot() else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "no_snapshot",
            "no snapshot available yet",
        );
    };
    collector.record_device_pull();
    let (bytes, report) = snapshot.to_json_budgeted();
    if report.truncated {
        tracing::warn!(
            bytes = report.bytes,
            over_hard_limit = report.over_hard_limit,
            "快照超过负载目标，已在归一化阶段截断"
        );
    }
    json_response(StatusCode::OK, bytes)
}

async fn method_not_allowed() -> Response {
    error_response(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "only GET is supported",
    )
}

async fn not_found() -> Response {
    error_response(StatusCode::NOT_FOUND, "not_found", "not found")
}

fn authorize(collector: &Collector, headers: &HeaderMap) -> Option<Response> {
    if !collector.config.token_enabled() {
        return None;
    }
    let expected = collector.config.effective_token().as_bytes();
    let provided = headers
        .get(TOKEN_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::as_bytes);
    let valid = provided
        .map(|value| bool::from(value.ct_eq(expected)))
        .unwrap_or(false);
    if valid {
        None
    } else {
        Some(error_response(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing or invalid device token",
        ))
    }
}

fn json_response(status: StatusCode, body: Vec<u8>) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn error_response(status: StatusCode, code: &str, message: &str) -> Response {
    let payload = serde_json::json!({
        "error": {
            "code": code,
            "message": message
        }
    });
    json_response(status, payload.to_string().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::normalize::{
        Alert, CommunityStats, Personal, PersonalStatus, TARGET_SNAPSHOT_BYTES,
    };
    use crate::sources::forum_public::RawTopic;
    use crate::state::SourceKey;
    use axum::http::Request;
    use chrono::{DateTime, NaiveDate, Utc};
    use serde_json::Value;
    use tempfile::tempdir;
    use tower::ServiceExt;

    fn test_collector(token: &str) -> (Arc<Collector>, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let config = Config {
            device_token: token.to_string(),
            ..Config::default()
        };
        let collector = Collector::new(config, dir.path().to_path_buf(), None).unwrap();
        (collector, dir)
    }

    async fn body_bytes(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec()
    }

    async fn request(app: &Router, method: &str, uri: &str, token: Option<&str>) -> Response {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(TOKEN_HEADER, token);
        }
        app.clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_token() {
        let (collector, _dir) = test_collector("device-token");
        let app = router(collector);
        let response = request(&app, "GET", "/api/v1/health", None).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        let body: Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
        assert_eq!(body["error"]["code"], "unauthorized");

        let response = request(&app, "GET", "/api/v1/health", Some("wrong")).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = request(&app, "GET", "/api/v1/health", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body: Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
        assert_eq!(body["status"], "degraded");
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn snapshot_returns_503_until_first_success() {
        let (collector, _dir) = test_collector("device-token");
        let app = router(collector);
        let response = request(&app, "GET", "/api/v1/snapshot", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body: Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
        assert_eq!(body["error"]["code"], "no_snapshot");
    }

    #[tokio::test]
    async fn snapshot_matches_contract_and_budget() {
        let (collector, _dir) = test_collector("device-token");
        let now = DateTime::parse_from_rfc3339("2026-12-27T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let today = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        {
            let mut state = collector.write_state();
            state.stats = CommunityStats {
                topics_count: Some(101_987),
                posts_count: Some(839_011),
                users_count: Some(168_742),
                active_users_last_day: Some(1_414),
                posts_last_day: Some(600),
            };
            state.latest_raw = vec![RawTopic {
                id: 616_776,
                title: "TRAE 2026 年终回顾「在一起又一年」社区嘉年华".to_string(),
                category_id: Some(29),
                views: Some(1_519),
                posts_count: Some(264),
                reply_count: Some(19),
                like_count: Some(1_164),
                created_at: Some("2026-12-23T03:51:31Z".to_string()),
                last_posted_at: Some("2026-12-27T13:02:32Z".to_string()),
                pinned: true,
                tags: Vec::new(),
            }];
            state.categories.insert(29, "福利活动".to_string());
            state.activity_candidates = Some(vec![RawTopic {
                id: 616_776,
                title: "TRAE 2026 年终回顾「在一起又一年」社区嘉年华".to_string(),
                category_id: Some(29),
                views: Some(1_519),
                posts_count: Some(264),
                reply_count: Some(19),
                like_count: Some(1_164),
                created_at: Some("2026-12-23T03:51:31Z".to_string()),
                last_posted_at: None,
                pinned: true,
                tags: Vec::new(),
            }]);
            for key in SourceKey::public_keys() {
                state.trackers.get_mut(key).mark_ok("2026-12-27T12:00:00Z");
            }
            state.trackers.forum_private.mark_ok("2026-12-27T12:00:00Z");
            state.personal = Personal {
                status: PersonalStatus::Ok,
                username: Some("demo_user".to_string()),
                unread_notifications: Some(2),
                checked_at: Some("2026-12-27T12:00:00Z".to_string()),
                alerts: vec![Alert {
                    id: Some(1),
                    kind: "replied".to_string(),
                    title: "有人回复了你的话题".to_string(),
                    topic_id: Some(616_776),
                    created_at: Some("2026-12-27T11:30:00Z".to_string()),
                    read: false,
                    url: Some("https://forum.trae.cn/t/topic/616776".to_string()),
                }],
                ..Personal::default()
            };
        }
        collector.rebuild_public_at(now, today, true).unwrap();

        let app = router(collector);
        let response = request(&app, "GET", "/api/v1/snapshot", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/json; charset=utf-8"
        );
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        let bytes = body_bytes(response).await;
        assert!(
            bytes.len() <= TARGET_SNAPSHOT_BYTES,
            "bytes={}",
            bytes.len()
        );
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["schema_version"], 1);
        assert_eq!(body["community"]["stats"]["topics_count"], 101_987);
        assert_eq!(body["activities"]["stats"]["total"], 1);
        assert_eq!(body["activities"]["stats"]["live"], 1);
        assert_eq!(body["activities"]["live"][0]["topic_id"], 616_776);
        assert_eq!(body["personal"]["status"], "ok");
        assert_eq!(body["personal"]["alerts"][0]["type"], "replied");
        assert_eq!(body["health"]["sources"]["forum_public"], "ok");
        assert_eq!(body["health"]["sources"]["forum_private"], "ok");
    }

    #[tokio::test]
    async fn handles_not_found_and_method_not_allowed() {
        let (collector, _dir) = test_collector("device-token");
        let app = router(collector);
        let response = request(&app, "GET", "/api/v1/unknown", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body: Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
        assert_eq!(body["error"]["code"], "not_found");

        let response = request(&app, "POST", "/api/v1/snapshot", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let body: Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
        assert_eq!(body["error"]["code"], "method_not_allowed");
    }

    #[tokio::test]
    async fn snapshot_records_device_pull() {
        let (collector, _dir) = test_collector("device-token");
        {
            let mut state = collector.write_state();
            state.has_public = true;
            state.generated_at = Some("2026-12-27T12:00:00Z".to_string());
        }
        let app = router(collector.clone());
        let response = request(&app, "GET", "/api/v1/snapshot", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(collector.read_state().device_pull_count, 1);
        assert!(collector.read_state().device_last_pull_at.is_some());

        let response = request(&app, "GET", "/api/v1/health", Some("device-token")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let response = request(&app, "GET", "/api/v1/snapshot", Some("wrong")).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(collector.read_state().device_pull_count, 1);
    }

    #[tokio::test]
    async fn expired_personal_is_cleared_in_snapshot() {
        let (collector, _dir) = test_collector("device-token");
        let now = DateTime::parse_from_rfc3339("2026-12-27T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let today = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        {
            let mut state = collector.write_state();
            state.personal = Personal::expired();
            state
                .trackers
                .forum_private
                .mark_error("2026-12-27T12:00:00Z", "HTTP 403");
        }
        collector.rebuild_public_at(now, today, true).unwrap();
        let snapshot = collector.build_api_snapshot().unwrap();
        assert_eq!(snapshot.personal.status, PersonalStatus::Expired);
        assert!(snapshot.personal.username.is_none());
        assert!(snapshot.personal.alerts.is_empty());
        assert_eq!(
            snapshot.health.sources.forum_private,
            crate::normalize::SourceStatus::Error
        );
    }
}

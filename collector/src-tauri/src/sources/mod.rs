pub mod forum_private;
pub mod forum_public;

use serde_json::Value;

pub const FORUM_BASE_URL: &str = "https://forum.trae.cn";
pub const FORUM_HOME_URL: &str = "https://forum.trae.cn/";
pub const USER_AGENT: &str = concat!(
    "HoloCubicTraeMonitor/",
    env!("CARGO_PKG_VERSION"),
    " (+local collector)"
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    Http {
        status: u16,
        retry_after: Option<u64>,
    },
    Timeout,
    Network,
    Parse,
}

impl FetchError {
    pub fn from_reqwest(error: &reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Network
        }
    }

    pub fn retry_after_secs(&self) -> Option<u64> {
        match self {
            Self::Http { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// 脱敏错误描述：不包含完整 URL、查询串、Cookie 或响应体。
    pub fn describe(&self) -> String {
        match self {
            Self::Http { status, .. } => format!("HTTP {status}"),
            Self::Timeout => "timeout".to_string(),
            Self::Network => "network error".to_string(),
            Self::Parse => "invalid JSON".to_string(),
        }
    }
}

pub async fn get_json(
    client: &reqwest::Client,
    url: &str,
    cookie: Option<&str>,
    metrics: Option<&crate::state::RequestMetrics>,
) -> Result<Value, FetchError> {
    let result = get_json_inner(client, url, cookie).await;
    if let Some(metrics) = metrics {
        metrics.record(result.is_ok());
    }
    result
}

async fn get_json_inner(
    client: &reqwest::Client,
    url: &str,
    cookie: Option<&str>,
) -> Result<Value, FetchError> {
    let mut request = client
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(
            reqwest::header::ACCEPT,
            "application/json, text/javascript, */*; q=0.01",
        )
        .header(reqwest::header::REFERER, FORUM_HOME_URL)
        .header("X-Requested-With", "XMLHttpRequest");
    if let Some(cookie) = cookie {
        request = request.header(reqwest::header::COOKIE, cookie);
    }

    let response = request
        .send()
        .await
        .map_err(|error| FetchError::from_reqwest(&error))?;
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let body = response
        .text()
        .await
        .map_err(|error| FetchError::from_reqwest(&error))?;

    if !(200..300).contains(&status) {
        return Err(FetchError::Http {
            status,
            retry_after,
        });
    }

    serde_json::from_str::<Value>(&body).map_err(|_| FetchError::Parse)
}

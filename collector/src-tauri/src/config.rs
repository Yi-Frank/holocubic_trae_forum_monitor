use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

pub const CONFIG_FILE_NAME: &str = "config.toml";
pub const DEFAULT_BIND: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 17890;
pub const MIN_TOKEN_CHARS: usize = 32;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("读取配置文件失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("解析配置文件失败: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("序列化默认配置失败: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("配置校验失败: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ActivityOverride {
    pub topic_id: u64,
    pub include: Option<bool>,
    pub status: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
}

impl ActivityOverride {
    pub fn normalized_status(&self) -> Option<String> {
        self.status
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_ascii_lowercase)
    }

    pub fn parsed_start(&self) -> Option<NaiveDate> {
        parse_optional_date(self.start.as_deref())
    }

    pub fn parsed_end(&self) -> Option<NaiveDate> {
        parse_optional_date(self.end.as_deref())
    }
}

fn parse_optional_date(value: Option<&str>) -> Option<NaiveDate> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .and_then(|text| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bind: String,
    pub port: u16,
    pub lan_enabled: bool,
    pub device_token: String,
    pub forum_public_sec: u64,
    pub forum_private_sec: u64,
    pub activity_scan_sec: u64,
    pub activity_categories: Vec<u64>,
    pub activity_strong_categories: Vec<u64>,
    pub activity_search_categories: Vec<u64>,
    pub activity_keywords: Vec<String>,
    pub activity_max_topics: usize,
    pub activity_live_window_days: i64,
    pub activity_overrides: Vec<ActivityOverride>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bind: DEFAULT_BIND.to_string(),
            port: DEFAULT_PORT,
            lan_enabled: false,
            device_token: String::new(),
            forum_public_sec: 60,
            forum_private_sec: 60,
            activity_scan_sec: 1800,
            activity_categories: vec![29, 44, 4],
            activity_strong_categories: vec![29],
            activity_search_categories: vec![4, 6, 29, 35, 37, 38, 43, 44, 45],
            activity_keywords: vec![
                "活动",
                "大赛",
                "挑战赛",
                "创作赛",
                "训练营",
                "有奖",
                "福利",
                "征集",
                "嘉年华",
                "赢",
                "送",
                "抽奖",
                "奖品",
                "奖励",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
            activity_max_topics: 100,
            activity_live_window_days: 45,
            activity_overrides: Vec::new(),
        }
    }
}

impl Config {
    pub fn load_or_create(data_dir: &Path) -> Result<Self, ConfigError> {
        let path = data_dir.join(CONFIG_FILE_NAME);
        if !path.exists() {
            std::fs::create_dir_all(data_dir)?;
            let default = Self::default();
            let content = toml::to_string_pretty(&default)?;
            std::fs::write(&path, content)?;
            return Ok(default);
        }

        let content = std::fs::read_to_string(&path)?;
        let config: Self = toml::from_str(&content)?;
        config.validate().map_err(ConfigError::Invalid)?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.port == 0 {
            return Err("port 不能为 0".to_string());
        }
        if self.forum_public_sec < 15 {
            return Err("forum_public_sec 不能小于 15 秒".to_string());
        }
        if self.forum_private_sec < 15 {
            return Err("forum_private_sec 不能小于 15 秒".to_string());
        }
        if self.activity_scan_sec < 60 {
            return Err("activity_scan_sec 不能小于 60 秒".to_string());
        }
        if self.activity_live_window_days < 1 {
            return Err("activity_live_window_days 必须大于 0".to_string());
        }
        if self.bind.trim().is_empty() {
            return Err("bind 不能为空".to_string());
        }

        let token = self.device_token.trim();
        if self.lan_enabled {
            if token.is_empty() {
                return Err("lan_enabled = true 时必须设置 device_token".to_string());
            }
            if token.chars().count() < MIN_TOKEN_CHARS {
                return Err(format!(
                    "lan_enabled = true 时 device_token 至少需要 {MIN_TOKEN_CHARS} 个字符"
                ));
            }
        }

        for item in &self.activity_overrides {
            if let Some(status) = item.normalized_status()
                && !matches!(status.as_str(), "live" | "upcoming" | "past")
            {
                return Err(format!(
                    "activity_overrides[topic_id={}] 的 status 只能是 live/upcoming/past",
                    item.topic_id
                ));
            }
            if let Some(start) = item.start.as_deref()
                && !start.trim().is_empty()
                && parse_optional_date(Some(start)).is_none()
            {
                return Err(format!(
                    "activity_overrides[topic_id={}] 的 start 必须是 YYYY-MM-DD",
                    item.topic_id
                ));
            }
            if let Some(end) = item.end.as_deref()
                && !end.trim().is_empty()
                && parse_optional_date(Some(end)).is_none()
            {
                return Err(format!(
                    "activity_overrides[topic_id={}] 的 end 必须是 YYYY-MM-DD",
                    item.topic_id
                ));
            }
        }

        Ok(())
    }

    pub fn listen_bind(&self) -> String {
        if self.lan_enabled {
            "0.0.0.0".to_string()
        } else {
            self.bind.clone()
        }
    }

    pub fn token_enabled(&self) -> bool {
        !self.device_token.trim().is_empty()
    }

    pub fn effective_token(&self) -> &str {
        self.device_token.trim()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_local_only() {
        let config = Config::default();
        assert_eq!(config.bind, "127.0.0.1");
        assert_eq!(config.port, 17890);
        assert!(!config.lan_enabled);
        assert!(!config.token_enabled());
        assert_eq!(config.listen_bind(), "127.0.0.1");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn lan_mode_requires_strong_token() {
        let mut config = Config {
            lan_enabled: true,
            ..Config::default()
        };
        assert!(config.validate().is_err());

        config.device_token = "short-token".to_string();
        assert!(config.validate().is_err());

        config.device_token = "a".repeat(MIN_TOKEN_CHARS);
        assert!(config.validate().is_ok());
        assert_eq!(config.listen_bind(), "0.0.0.0");
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let config: Config = toml::from_str("lan_enabled = false\nport = 18000\n").unwrap();
        assert_eq!(config.port, 18000);
        assert_eq!(config.forum_public_sec, 60);
        assert_eq!(config.activity_categories, vec![29, 44, 4]);
        assert_eq!(config.activity_strong_categories, vec![29]);
        assert_eq!(
            config.activity_search_categories,
            vec![4, 6, 29, 35, 37, 38, 43, 44, 45]
        );
        assert_eq!(config.activity_live_window_days, 45);
    }

    #[test]
    fn rejects_invalid_override() {
        let mut config = Config::default();
        config.activity_overrides.push(ActivityOverride {
            topic_id: 1,
            status: Some("unknown".to_string()),
            ..Default::default()
        });
        assert!(config.validate().is_err());
    }

    #[test]
    fn example_config_is_valid() {
        let example = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../config.example.toml"
        ));
        let config: Config = toml::from_str(example).unwrap();
        assert!(config.validate().is_ok());
    }
}

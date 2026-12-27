use crate::normalize::{Personal, Snapshot, SourceStatus};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

pub const RETENTION_DAYS: i64 = 7;
pub const MAX_SNAPSHOTS: i64 = 500;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("SQLite 错误: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON 错误: {0}")]
    Json(#[from] serde_json::Error),
    #[error("文件系统错误: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceStateRow {
    pub source: String,
    pub last_success_at: Option<String>,
    pub last_attempt_at: Option<String>,
    pub last_status: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn open(&self) -> Result<Connection, StoreError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(&self.path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(connection)
    }

    pub fn init(&self) -> Result<(), StoreError> {
        let connection = self.open()?;
        connection.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS snapshots (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              created_at TEXT NOT NULL,
              payload_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS source_state (
              source TEXT PRIMARY KEY,
              last_success_at TEXT,
              last_attempt_at TEXT,
              last_status TEXT NOT NULL,
              last_error TEXT
            );
            "#,
        )?;
        Ok(())
    }

    pub fn save_snapshot(&self, snapshot: &Snapshot) -> Result<(), StoreError> {
        let connection = self.open()?;
        let created_at = if snapshot.generated_at.is_empty() {
            Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
        } else {
            snapshot.generated_at.clone()
        };
        let payload = serde_json::to_string(snapshot)?;
        connection.execute(
            "INSERT INTO snapshots (created_at, payload_json) VALUES (?1, ?2)",
            params![created_at, payload],
        )?;
        prune_at(&connection, Utc::now())?;
        Ok(())
    }

    pub fn load_latest_snapshot(&self) -> Result<Option<Snapshot>, StoreError> {
        let connection = self.open()?;
        let mut statement = connection
            .prepare("SELECT id, payload_json FROM snapshots ORDER BY id DESC LIMIT 10")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, payload) = row?;
            match serde_json::from_str::<Snapshot>(&payload) {
                Ok(mut snapshot) => {
                    // 启动恢复时个人数据必须为 disabled，且个人来源为 disabled。
                    snapshot.personal = Personal::disabled();
                    snapshot.health.sources.forum_private = SourceStatus::Disabled;
                    snapshot
                        .health
                        .errors
                        .retain(|error| !error.starts_with("forum_private"));
                    return Ok(Some(snapshot));
                }
                Err(error) => {
                    tracing::warn!(snapshot_id = id, "忽略无法解析的历史快照: {error}");
                }
            }
        }
        Ok(None)
    }

    pub fn save_source_state(&self, state: &SourceStateRow) -> Result<(), StoreError> {
        let connection = self.open()?;
        connection.execute(
            r#"
            INSERT INTO source_state (source, last_success_at, last_attempt_at, last_status, last_error)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(source) DO UPDATE SET
              last_success_at = excluded.last_success_at,
              last_attempt_at = excluded.last_attempt_at,
              last_status = excluded.last_status,
              last_error = excluded.last_error
            "#,
            params![
                state.source,
                state.last_success_at,
                state.last_attempt_at,
                state.last_status,
                state.last_error
            ],
        )?;
        Ok(())
    }

    pub fn load_source_states(&self) -> Result<Vec<SourceStateRow>, StoreError> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT source, last_success_at, last_attempt_at, last_status, last_error FROM source_state ORDER BY source",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SourceStateRow {
                source: row.get(0)?,
                last_success_at: row.get(1)?,
                last_attempt_at: row.get(2)?,
                last_status: row.get(3)?,
                last_error: row.get(4)?,
            })
        })?;
        let mut states = Vec::new();
        for row in rows {
            states.push(row?);
        }
        Ok(states)
    }

    pub fn cleanup(&self) -> Result<usize, StoreError> {
        self.cleanup_at(Utc::now())
    }

    pub fn cleanup_at(&self, now: DateTime<Utc>) -> Result<usize, StoreError> {
        let connection = self.open()?;
        prune_at(&connection, now)
    }
}

fn prune_at(connection: &Connection, now: DateTime<Utc>) -> Result<usize, StoreError> {
    let cutoff = (now - Duration::days(RETENTION_DAYS))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let deleted_old = connection.execute(
        "DELETE FROM snapshots WHERE created_at < ?1",
        params![cutoff],
    )?;
    let deleted_extra = connection.execute(
        "DELETE FROM snapshots WHERE id NOT IN (SELECT id FROM snapshots ORDER BY id DESC LIMIT ?1)",
        params![MAX_SNAPSHOTS],
    )?;
    Ok(deleted_old + deleted_extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::{PersonalStatus, SCHEMA_VERSION, SourceStatuses};
    use tempfile::tempdir;

    fn snapshot(generated_at: &str, username: &str) -> Snapshot {
        Snapshot {
            schema_version: SCHEMA_VERSION,
            generated_at: generated_at.to_string(),
            personal: Personal {
                status: PersonalStatus::Ok,
                username: Some(username.to_string()),
                ..Personal::default()
            },
            health: crate::normalize::Health {
                sources: SourceStatuses {
                    forum_public: SourceStatus::Ok,
                    forum_private: SourceStatus::Ok,
                },
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn saves_and_restores_public_snapshot_only() {
        let dir = tempdir().unwrap();
        let store = Store::new(dir.path().join("collector.db"));
        store.init().unwrap();

        let full = snapshot("2026-12-27T12:00:00Z", "secret_user");
        store.save_snapshot(&full.public_only()).unwrap();
        let loaded = store.load_latest_snapshot().unwrap().unwrap();
        assert_eq!(loaded.generated_at, "2026-12-27T12:00:00Z");
        assert_eq!(loaded.personal.status, PersonalStatus::Disabled);
        assert!(loaded.personal.username.is_none());
        assert_eq!(loaded.health.sources.forum_private, SourceStatus::Disabled);

        let raw = std::fs::read(dir.path().join("collector.db")).unwrap_or_default();
        assert!(
            !raw.windows(b"secret_user".len())
                .any(|window| window == b"secret_user")
        );
    }

    #[test]
    fn cleans_up_old_and_excess_snapshots() {
        let dir = tempdir().unwrap();
        let store = Store::new(dir.path().join("collector.db"));
        store.init().unwrap();
        store
            .save_snapshot(&snapshot("2026-12-01T00:00:00Z", "x").public_only())
            .unwrap();
        store
            .save_snapshot(&snapshot("2026-12-27T00:00:00Z", "x").public_only())
            .unwrap();
        // 保存时已按当前时间清理超过 7 天的旧快照
        let loaded = store.load_latest_snapshot().unwrap().unwrap();
        assert_eq!(loaded.generated_at, "2026-12-27T00:00:00Z");

        // 未来时间清理会删除剩余快照
        let future = DateTime::parse_from_rfc3339("2027-01-10T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let deleted = store.cleanup_at(future).unwrap();
        assert_eq!(deleted, 1);
        assert!(store.load_latest_snapshot().unwrap().is_none());
    }

    #[test]
    fn saves_and_loads_source_state() {
        let dir = tempdir().unwrap();
        let store = Store::new(dir.path().join("collector.db"));
        store.init().unwrap();
        let row = SourceStateRow {
            source: "latest".to_string(),
            last_success_at: Some("2026-12-27T12:00:00Z".to_string()),
            last_attempt_at: Some("2026-12-27T12:00:00Z".to_string()),
            last_status: "ok".to_string(),
            last_error: None,
        };
        store.save_source_state(&row).unwrap();
        let rows = store.load_source_states().unwrap();
        assert_eq!(rows, vec![row]);
    }
}

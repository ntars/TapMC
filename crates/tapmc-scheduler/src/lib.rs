//! `tapmc-scheduler`：服务端定时任务调度器。
//!
//! 负责服务端的定时重启、备份、维护等自动化操作。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use thiserror::Error;

pub use tapmc_paths::Root;

// ============================================================================
// 核心类型定义
// ============================================================================

/// 定时任务类型。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScheduleType {
    Restart, // 定时重启服务端
    Backup,  // 定时备份存档
    SaveAll, // 执行 save-all 命令
    Stop,    // 定时停止服务端
}

impl std::fmt::Display for ScheduleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScheduleType::Restart => write!(f, "重启"),
            ScheduleType::Backup => write!(f, "备份"),
            ScheduleType::SaveAll => write!(f, "保存全部"),
            ScheduleType::Stop => write!(f, "停止"),
        }
    }
}

/// 定时任务配置（持久化到 `servers/<id>/schedules/*.json`）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScheduleConfig {
    /// 任务 ID。
    pub id: String,
    /// 服务端 ID。
    pub server_id: String,
    /// 任务类型。
    #[serde(rename = "type")]
    pub schedule_type: ScheduleType,
    /// 执行频率（cron 表达式，如 "0 2 * * *" 表示每天凌晨 2 点）。
    pub cron: String,
    /// 是否启用。
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// 最后执行时间（ISO 8601）。
    #[serde(default)]
    pub last_run: Option<String>,
    /// 下次执行时间（ISO 8601）。
    #[serde(default)]
    pub next_run: Option<String>,
}

fn default_enabled() -> bool {
    true
}

impl ScheduleConfig {
    /// 创建一个新的定时任务。
    pub fn new(id: String, server_id: String, schedule_type: ScheduleType, cron: String) -> Self {
        ScheduleConfig {
            id,
            server_id,
            schedule_type,
            cron,
            enabled: true,
            last_run: None,
            next_run: None,
        }
    }
}

// ============================================================================
// 错误类型
// ============================================================================

#[derive(Debug, Error)]
pub enum ScheduleError {
    #[error("路径错误：{0}")]
    Path(#[from] tapmc_paths::PathError),

    #[error("IO 错误：{path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON 解析错误：{path}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("任务 {id} 不存在")]
    NotFound { id: String },

    #[error("无效的 cron 表达式：{expr}")]
    InvalidCron { expr: String },
}

// ============================================================================
// 核心 API
// ============================================================================

/// 列出服务端的所有定时任务。
pub fn list_schedules(root: &Root, server_id: &str) -> Result<Vec<ScheduleConfig>, ScheduleError> {
    let schedules_dir: PathBuf = root.server_schedules_dir(server_id);
    if !schedules_dir.exists() {
        return Ok(Vec::new());
    }

    let mut schedules = Vec::new();
    for entry in std::fs::read_dir(&schedules_dir).map_err(|e| ScheduleError::Io {
        path: schedules_dir.clone(),
        source: e,
    })? {
        let entry = entry.map_err(|e| ScheduleError::Io {
            path: schedules_dir.clone(),
            source: e,
        })?;
        let path = entry.path();
        if path.extension().map_or(false, |ext| ext == "json") {
            let config: ScheduleConfig =
                serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| {
                    ScheduleError::Json {
                        path: path.clone(),
                        source: e,
                    }
                })?)
                .map_err(|e| ScheduleError::Json {
                    path: path.clone(),
                    source: e,
                })?;
            schedules.push(config);
        }
    }

    Ok(schedules)
}

/// 创建一个新的定时任务。
pub fn create_schedule(root: &Root, config: ScheduleConfig) -> Result<PathBuf, ScheduleError> {
    let schedules_dir: PathBuf = root.server_schedules_dir(&config.server_id);
    std::fs::create_dir_all(&schedules_dir).map_err(|e| ScheduleError::Io {
        path: schedules_dir.clone(),
        source: e,
    })?;

    let schedule_path = schedules_dir.join(format!("{}.json", config.id));
    let json = serde_json::to_string_pretty(&config).map_err(|e| ScheduleError::Json {
        path: schedule_path.clone(),
        source: e,
    })?;

    // 原子写入：先写 .tmp，再 rename
    let tmp_path = schedule_path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| ScheduleError::Io {
        path: tmp_path.clone(),
        source: e,
    })?;
    std::fs::rename(&tmp_path, &schedule_path).map_err(|e| ScheduleError::Io {
        path: schedule_path.clone(),
        source: e,
    })?;

    Ok(schedule_path)
}

/// 删除一个定时任务。
pub fn delete_schedule(
    root: &Root,
    server_id: &str,
    schedule_id: &str,
) -> Result<(), ScheduleError> {
    let schedules_dir: PathBuf = root.server_schedules_dir(server_id);
    let schedule_path = schedules_dir.join(format!("{}.json", schedule_id));

    if !schedule_path.exists() {
        return Err(ScheduleError::NotFound {
            id: schedule_id.to_owned(),
        });
    }

    std::fs::remove_file(&schedule_path).map_err(|e| ScheduleError::Io {
        path: schedule_path.clone(),
        source: e,
    })?;

    Ok(())
}

/// 启用/禁用一个定时任务。
pub fn set_schedule_enabled(
    root: &Root,
    server_id: &str,
    schedule_id: &str,
    enabled: bool,
) -> Result<(), ScheduleError> {
    let schedules_dir: PathBuf = root.server_schedules_dir(server_id);
    let schedule_path = schedules_dir.join(format!("{}.json", schedule_id));

    if !schedule_path.exists() {
        return Err(ScheduleError::NotFound {
            id: schedule_id.to_owned(),
        });
    }

    let mut config: ScheduleConfig =
        serde_json::from_str(&std::fs::read_to_string(&schedule_path).map_err(|e| {
            ScheduleError::Json {
                path: schedule_path.clone(),
                source: e,
            }
        })?)
        .map_err(|e| ScheduleError::Json {
            path: schedule_path.clone(),
            source: e,
        })?;

    config.enabled = enabled;

    let json = serde_json::to_string_pretty(&config).map_err(|e| ScheduleError::Json {
        path: schedule_path.clone(),
        source: e,
    })?;

    let tmp_path = schedule_path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| ScheduleError::Io {
        path: tmp_path.clone(),
        source: e,
    })?;
    std::fs::rename(&tmp_path, &schedule_path).map_err(|e| ScheduleError::Io {
        path: schedule_path.clone(),
        source: e,
    })?;

    Ok(())
}

// ============================================================================
// Root 扩展：定时任务目录路径
// ============================================================================

/// Root 的定时任务相关方法（在 tapmc-paths 中未定义，由本 crate 提供）。
pub trait RootScheduleExt {
    /// 服务端定时任务目录。
    fn server_schedules_dir(&self, server_id: &str) -> PathBuf;
}

impl RootScheduleExt for Root {
    fn server_schedules_dir(&self, server_id: &str) -> PathBuf {
        self.servers_dir().join(server_id).join("schedules")
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_root() -> (Root, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().to_path_buf());
        (root, dir)
    }

    #[test]
    fn create_schedule_config() {
        let config = ScheduleConfig::new(
            "restart-daily".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Restart,
            "0 2 * * *".to_owned(), // 每天凌晨 2 点
        );

        assert_eq!(config.id, "restart-daily");
        assert_eq!(config.server_id, "my-server");
        assert_eq!(config.schedule_type, ScheduleType::Restart);
        assert_eq!(config.cron, "0 2 * * *");
        assert!(config.enabled);
    }

    #[test]
    fn schedule_roundtrip() {
        let config = ScheduleConfig::new(
            "backup-weekly".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Backup,
            "0 3 * * 0".to_owned(), // 每周日凌晨 3 点
        );

        let json = serde_json::to_string(&config).unwrap();
        let restored: ScheduleConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(config.id, restored.id);
        assert_eq!(config.schedule_type, restored.schedule_type);
        assert_eq!(config.cron, restored.cron);
    }

    #[test]
    fn test_create_schedule_then_list() {
        let (root, _guard) = temp_root();

        // 创建任务
        create_schedule(
            &root,
            ScheduleConfig::new(
                "restart-daily".to_owned(),
                "my-server".to_owned(),
                ScheduleType::Restart,
                "0 2 * * *".to_owned(),
            ),
        )
        .expect("创建");

        // 列出任务
        let schedules = list_schedules(&root, "my-server").expect("列表");
        assert_eq!(schedules.len(), 1, "应该有一个任务：{schedules:?}");
        assert_eq!(schedules[0].id, "restart-daily");
    }

    #[test]
    fn test_delete_schedule() {
        let (root, _guard) = temp_root();

        // 创建任务
        create_schedule(
            &root,
            ScheduleConfig::new(
                "restart-daily".to_owned(),
                "my-server".to_owned(),
                ScheduleType::Restart,
                "0 2 * * *".to_owned(),
            ),
        )
        .expect("创建");

        // 删除任务
        super::delete_schedule(&root, "my-server", "restart-daily").expect("删除");

        // 列出任务（应该为空）
        let schedules = list_schedules(&root, "my-server").expect("列表");
        assert_eq!(schedules.len(), 0, "删除后应该为空：{schedules:?}");
    }

    #[test]
    fn test_set_schedule_enabled() {
        let (root, _guard) = temp_root();

        // 创建任务（默认启用）
        create_schedule(
            &root,
            ScheduleConfig::new(
                "restart-daily".to_owned(),
                "my-server".to_owned(),
                ScheduleType::Restart,
                "0 2 * * *".to_owned(),
            ),
        )
        .expect("创建");

        // 禁用任务
        super::set_schedule_enabled(&root, "my-server", "restart-daily", false).expect("禁用");

        // 验证状态
        let schedules = list_schedules(&root, "my-server").expect("列表");
        assert_eq!(schedules[0].enabled, false, "应该被禁用：{schedules:?}");

        // 重新启用
        super::set_schedule_enabled(&root, "my-server", "restart-daily", true).expect("启用");

        let schedules = list_schedules(&root, "my-server").expect("列表");
        assert_eq!(schedules[0].enabled, true, "应该被启用：{schedules:?}");
    }

    #[test]
    fn root_schedule_methods() {
        let (root, _guard) = temp_root();

        assert_eq!(
            root.server_schedules_dir("my-server"),
            PathBuf::from(format!(
                "{}/servers/my-server/schedules",
                root.path().display()
            ))
        );
    }

    #[test]
    fn list_schedules_empty_when_none_created() {
        let (root, _guard) = temp_root();

        let schedules = list_schedules(&root, "my-server").expect("列表");
        assert!(schedules.is_empty(), "空目录应该返回空列表：{schedules:?}");
    }
}

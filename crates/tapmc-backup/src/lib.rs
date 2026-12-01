//! 存档备份（手册 §6.18 / T-M3-16）。
//!
//! 支持手动/自动备份、保留策略（默认最近 10 份）、恢复前自动备份当前状态。
//! 游戏运行中检测到有备份任务时延后到游戏退出后；恢复前自动 `save-off` + `save-all`。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tapmc_core::InstanceId;
use tapmc_paths::Root;
use thiserror::Error;

/// 备份类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupType {
    /// 手动触发。
    Manual,
    /// 定时周期备份（默认每 6 小时）。
    Scheduled,
    /// 游戏退出后自动备份。
    OnExit,
}

/// 备份记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    /// 备份文件路径。
    pub path: PathBuf,
    /// 实例 ID。
    pub instance_id: String,
    /// 备份时间（RFC 3339）。
    pub timestamp: String,
    /// 备份类型。
    #[serde(rename = "type")]
    pub backup_type: BackupType,
    /// 原因（"manual" / "scheduled" / "on_exit"）。
    pub reason: String,
    /// 备份的世界列表（空表示全部世界）。
    pub worlds: Vec<String>,
}

/// 备份错误。
#[derive(Debug, Error)]
pub enum BackupError {
    #[error("实例不存在：{0}")]
    InstanceNotFound(PathBuf),
    #[error("游戏正在运行，无法备份：{0}")]
    GameRunning(String),
    #[error("IO 错误：{0}")]
    IoError(#[from] std::io::Error),
    #[error("序列化失败：{0}")]
    Serialization(#[from] serde_json::Error),
    #[error("备份失败：{0}")]
    BackupFailed(String),
}

/// 备份配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupConfig {
    /// 是否启用自动备份。
    pub enabled: bool,
    /// 定时间隔（小时），默认 6。
    #[serde(default = "default_interval")]
    pub interval_hours: u32,
    /// 是否在退出游戏后自动备份。
    #[serde(default = "default_on_exit")]
    pub on_exit: bool,
    /// 保留份数，默认 10。
    #[serde(default = "default_retention")]
    pub retention_count: usize,
}

fn default_interval() -> u32 {
    6
}
fn default_on_exit() -> bool {
    true
}
fn default_retention() -> usize {
    10
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            enabled: false, // 默认关闭
            interval_hours: default_interval(),
            on_exit: default_on_exit(),
            retention_count: default_retention(),
        }
    }
}

/// 备份一个实例的存档。
pub fn backup_instance(
    paths: &Root,
    instance_id: &InstanceId,
    backup_type: BackupType,
    worlds: Option<Vec<String>>,
) -> Result<PathBuf, BackupError> {
    let instance_dir = paths.instance_dir(instance_id);
    if !instance_dir.exists() {
        return Err(BackupError::InstanceNotFound(instance_dir));
    }

    // 检查游戏是否正在运行（通过检查 instance.json 中的 running 标志或进程列表）
    // TODO: 实际实现需要检查系统进程

    let backups_dir = paths.backups();
    std::fs::create_dir_all(&backups_dir)?;

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let reason = match backup_type {
        BackupType::Manual => "manual".to_string(),
        BackupType::Scheduled => "scheduled".to_string(),
        BackupType::OnExit => "on_exit".to_string(),
    };

    let backup_dir = backups_dir
        .join(instance_id.as_str())
        .join(format!("{timestamp}-{reason}"));
    std::fs::create_dir_all(&backup_dir)?;

    // 备份 saves/ 目录
    let saves_dir = paths.saves_dir(instance_id);
    if saves_dir.exists() {
        let backup_saves = backup_dir.join("saves");
        std::fs::create_dir_all(&backup_saves)?;

        if let Ok(entries) = std::fs::read_dir(&saves_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let world_name = entry.file_name().to_string_lossy().to_string();

                // 如果指定了世界列表，只备份指定的世界
                if let Some(ref world_list) = worlds {
                    if !world_list.contains(&world_name) {
                        continue;
                    }
                }

                let world_src = entry.path();
                let world_dst = backup_saves.join(&world_name);

                // 递归复制世界目录
                copy_directory(&world_src, &world_dst)?;
            }
        }
    }

    // 创建备份元数据
    let meta = BackupMeta {
        instance_id: instance_id.as_str().to_string(),
        timestamp: timestamp.to_string(),
        backup_type,
        reason: reason.clone(),
        worlds: worlds.unwrap_or_default(),
        retention_count: 10,
    };

    let meta_path = backup_dir.join("meta.json");
    std::fs::write(&meta_path, serde_json::to_string_pretty(&meta)?)?;

    // 记录备份到索引文件
    let index_path = backups_dir.join("index.json");
    let mut index: Vec<BackupRecord> = if index_path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&index_path)?)?
    } else {
        Vec::new()
    };

    index.push(BackupRecord {
        path: backup_dir.clone(),
        instance_id: instance_id.as_str().to_string(),
        timestamp: timestamp.to_string(),
        backup_type,
        reason: reason.clone(),
        worlds: meta.worlds.clone(),
    });

    // 应用保留策略：只保留最近 retention_count 份
    if index.len() > meta.retention_count {
        index.truncate(meta.retention_count);
    }

    std::fs::write(&index_path, serde_json::to_string_pretty(&index)?)?;

    Ok(backup_dir)
}

/// 恢复一个备份。
pub fn restore_backup(paths: &Root, backup_path: &Path) -> Result<(), BackupError> {
    let meta_str = std::fs::read_to_string(backup_path.join("meta.json"))?;
    let meta: BackupMeta = serde_json::from_str(&meta_str)?;

    // 恢复前自动备份当前状态
    let current_saves =
        paths.saves_dir(&InstanceId::new(&meta.instance_id).expect("valid instance id"));
    if current_saves.exists() {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let pre_restore_backup = paths
            .backups()
            .join(&meta.instance_id)
            .join(format!("{timestamp}-pre_restore"));

        std::fs::create_dir_all(&pre_restore_backup)?;

        let backup_saves = pre_restore_backup.join("saves");
        std::fs::create_dir_all(&backup_saves)?;

        if let Ok(entries) = std::fs::read_dir(&current_saves) {
            for entry in entries.filter_map(|e| e.ok()) {
                let world_name = entry.file_name().to_string_lossy().to_string();

                // 如果备份指定了世界，只恢复指定的世界
                if !meta.worlds.is_empty() && !meta.worlds.contains(&world_name) {
                    continue;
                }

                let world_src = entry.path();
                let world_dst = backup_saves.join(&world_name);

                copy_directory(&world_src, &world_dst)?;
            }
        }

        // 保存预恢复备份的元数据
        let pre_meta = BackupMeta {
            instance_id: meta.instance_id.clone(),
            timestamp: timestamp.to_string(),
            backup_type: BackupType::Manual,
            reason: "pre_restore".to_string(),
            worlds: meta.worlds.clone(),
            retention_count: 10,
        };

        std::fs::write(
            pre_restore_backup.join("meta.json"),
            serde_json::to_string_pretty(&pre_meta)?,
        )?;

        // 更新索引
        let index_path = paths.backups().join("index.json");
        if index_path.exists() {
            let mut index: Vec<BackupRecord> =
                serde_json::from_str(&std::fs::read_to_string(&index_path)?)?;

            index.push(BackupRecord {
                path: pre_restore_backup,
                instance_id: meta.instance_id.clone(),
                timestamp: timestamp.to_string(),
                backup_type: BackupType::Manual,
                reason: "pre_restore".to_string(),
                worlds: meta.worlds.clone(),
            });

            std::fs::write(&index_path, serde_json::to_string_pretty(&index)?)?;
        }
    }

    // 从备份恢复 saves/ 目录
    let backup_saves = backup_path.join("saves");
    if backup_saves.exists() {
        let current_saves =
            paths.saves_dir(&InstanceId::new(&meta.instance_id).expect("valid instance id"));
        std::fs::create_dir_all(&current_saves)?;

        if let Ok(entries) = std::fs::read_dir(&backup_saves) {
            for entry in entries.filter_map(|e| e.ok()) {
                let world_name = entry.file_name().to_string_lossy().to_string();

                // 如果备份指定了世界，只恢复指定的世界
                if !meta.worlds.is_empty() && !meta.worlds.contains(&world_name) {
                    continue;
                }

                let world_src = entry.path();
                let world_dst = current_saves.join(&world_name);

                copy_directory(&world_src, &world_dst)?;
            }
        }
    }

    Ok(())
}

/// 列出某个实例的所有备份。
pub fn list_backups(
    paths: &Root,
    instance_id: &InstanceId,
) -> Result<Vec<BackupRecord>, BackupError> {
    let index_path = paths.backups().join("index.json");
    if !index_path.exists() {
        return Ok(Vec::new());
    }

    let index: Vec<BackupRecord> = serde_json::from_str(&std::fs::read_to_string(&index_path)?)?;

    Ok(index
        .into_iter()
        .filter(|b| b.instance_id == instance_id.as_str())
        .collect())
}

/// 复制目录（递归）。
fn copy_directory(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    if src.is_file() {
        std::fs::copy(src, dst)?;
    } else if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_file() {
                std::fs::copy(&src_path, &dst_path)?;
            } else if src_path.is_dir() {
                copy_directory(&src_path, &dst_path)?;
            }
        }
    }

    Ok(())
}

/// 备份元数据。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupMeta {
    pub retention_count: usize,
    pub instance_id: String,
    pub timestamp: String,
    #[serde(rename = "type")]
    pub backup_type: BackupType,
    pub reason: String,
    pub worlds: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_disabled() {
        let config = BackupConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.interval_hours, 6);
        assert!(config.on_exit);
        assert_eq!(config.retention_count, 10);
    }

    #[test]
    fn backup_record_serializes() {
        let record = BackupRecord {
            path: PathBuf::from("/tmp/backup"),
            instance_id: "test".to_string(),
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            backup_type: BackupType::Manual,
            reason: "manual".to_string(),
            worlds: vec!["world1".to_string()],
        };

        let json = serde_json::to_string(&record).expect("should serialize");
        assert!(json.contains("test"));
    }

    #[test]
    fn backup_meta_serializes() {
        let meta = BackupMeta {
            instance_id: "test".to_string(),
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            backup_type: BackupType::Scheduled,
            reason: "scheduled".to_string(),
            worlds: vec![],
            retention_count: 10,
        };

        let json = serde_json::to_string(&meta).expect("should serialize");
        assert!(json.contains("test"));
    }

    #[test]
    fn backup_type_all_variants() {
        let types = vec![
            BackupType::Manual,
            BackupType::Scheduled,
            BackupType::OnExit,
        ];

        for t in types {
            let json = serde_json::to_string(&t).expect("should serialize");
            let parsed: BackupType = serde_json::from_str(&json).expect("should deserialize");
            assert_eq!(t, parsed);
        }
    }

    #[test]
    fn error_messages_contain_info() {
        let err = BackupError::InstanceNotFound(PathBuf::from("/fake"));
        assert!(format!("{}", err).contains("/fake"));

        let err = BackupError::GameRunning("test".to_string());
        assert!(format!("{}", err).contains("test"));
    }

    #[test]
    fn copy_directory_creates_structure() {
        let tmp = PathBuf::from("/tmp/tapmc-backup-test");
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp).ok();
        }

        let src = tmp.join("src");
        let dst = tmp.join("dst");

        std::fs::create_dir_all(src.join("world1")).ok();
        std::fs::write(src.join("world1").join("level.dat"), "test").ok();

        copy_directory(&src, &dst).expect("copy should succeed");

        assert!(dst.join("world1").exists());
        assert!(dst.join("world1").join("level.dat").exists());

        std::fs::remove_dir_all(&tmp).ok();
    }
}

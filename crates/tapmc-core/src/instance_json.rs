//! `instance.json` 读写与升级前自动备份（清单 M-4，手册 §9.5）。
//!
//! `instance.json` 是用户会手改的文件（`tapmc-core::Instance` 落盘格式）。
//! 升级前必须备份，否则迁移逻辑一个 bug 就把用户手改的配置吃了——数据丢失
//! 高发区，必须有回滚演练（清单 M-4 剩余风险）。

use super::Instance;
use std::path::Path;

/// `instance.json` 的 schema 版本（当前为 1）。
///
/// 不兼容变更时递增；`write` 总是写当前版本，`read` 接受 `SCHEMA_VERSION`
/// 及以下的旧版本（向前兼容读）。
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum InstanceJsonError {
    #[error("io: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("json: {source}")]
    Json { source: serde_json::Error },
}

/// 读取 `instance.json`。
///
/// `schemaVersion` 缺失（旧文件）按 1 处理；大于 `SCHEMA_VERSION` 时报错，
/// 由调用方决定是否走降级逻辑（而不是静默丢字段）。
pub fn read(path: &Path) -> Result<Instance, InstanceJsonError> {
    let raw = std::fs::read_to_string(path).map_err(|source| InstanceJsonError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|source| InstanceJsonError::Json { source })?;
    let version = value
        .get("schemaVersion")
        .and_then(|v| v.as_u64())
        .unwrap_or(1);
    if version > u64::from(SCHEMA_VERSION) {
        return Err(InstanceJsonError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                format!(
                    "instance.json schemaVersion {version} 高于当前支持版本 {SCHEMA_VERSION}，拒绝读取（请升级客户端）"
                ),
            ),
        });
    }
    let mut value = value;
    // 读出来不带 schemaVersion 的旧文件：补上当前版本，调用方下次写盘即完成迁移。
    if !value.get("schemaVersion").is_some() {
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION);
    }
    let instance: Instance =
        serde_json::from_value(value).map_err(|source| InstanceJsonError::Json { source })?;
    Ok(instance)
}

/// 把 `instance` 写回 `path`，总是带上当前 `schemaVersion`。
pub fn write(path: &Path, instance: &Instance) -> Result<(), InstanceJsonError> {
    let mut value =
        serde_json::to_value(instance).map_err(|source| InstanceJsonError::Json { source })?;
    value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION);
    let text = serde_json::to_string_pretty(&value)
        .map_err(|source| InstanceJsonError::Json { source })?;
    std::fs::write(path, text).map_err(|source| InstanceJsonError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

/// 升级前备份：把 `path` 复制为 `instance.json.bak-<timestamp>`。
///
/// 事务写（`tapmc-install`）只防写一半，不防「覆盖前格式已经不兼容」。
/// 这份备份是回滚的最后防线：迁移出问题就把 `.bak` 复制回去。
pub fn backup(path: &Path) -> Result<std::path::PathBuf, InstanceJsonError> {
    let raw = std::fs::read_to_string(path).map_err(|source| InstanceJsonError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let stem = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("instance.json");
    let backup_name = format!(
        "{stem}.bak-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    let backup_path = path.with_file_name(backup_name);
    std::fs::write(&backup_path, raw).map_err(|source| InstanceJsonError::Io {
        path: backup_path.clone(),
        source,
    })?;
    Ok(backup_path)
}

/// 列出某目录下的备份文件（按文件名时间戳升序）。
pub fn list_backups(instance_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut backups = Vec::new();
    if let Ok(entries) = std::fs::read_dir(instance_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("instance.json.bak-") {
                backups.push(entry.path());
            }
        }
    }
    backups.sort();
    backups
}

/// 从最近的备份回滚：把最新的 `.bak` 复制回 `instance.json`。
pub fn restore_latest(instance_dir: &Path) -> Result<(), InstanceJsonError> {
    let target = instance_dir.join("instance.json");
    let backups = list_backups(instance_dir);
    let latest = backups.last().ok_or_else(|| InstanceJsonError::Io {
        path: instance_dir.to_path_buf(),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "没有可用备份"),
    })?;
    let raw = std::fs::read_to_string(latest).map_err(|source| InstanceJsonError::Io {
        path: latest.clone(),
        source,
    })?;
    std::fs::write(&target, raw).map_err(|source| InstanceJsonError::Io {
        path: target,
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InstanceId;
    use time::OffsetDateTime;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "tapmc-instance-json-{}-{}",
            name,
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample(now: OffsetDateTime) -> Instance {
        let mut instance = Instance::new_vanilla(
            InstanceId::new("test-instance").expect("id 合法"),
            "1.20.1",
            now,
        );
        instance.name = "测试实例".to_string();
        instance.jvm_args = vec!["-XX:+UseG1GC".to_string()];
        instance
    }

    #[test]
    fn write_always_emits_schema_version() {
        let dir = temp_dir("schema-version");
        let path = dir.join("instance.json");
        let instance = sample(OffsetDateTime::now_utc());
        write(&path, &instance).expect("写入");
        let raw = std::fs::read_to_string(&path).expect("读回");
        let value: serde_json::Value = serde_json::from_str(&raw).expect("JSON");
        assert!(value["schemaVersion"].as_u64() == Some(SCHEMA_VERSION.into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_accepts_legacy_file_without_schema_version() {
        let dir = temp_dir("legacy");
        let path = dir.join("instance.json");
        // 旧版文件：没有 schemaVersion 字段。
        let instance = sample(OffsetDateTime::now_utc());
        let mut value = serde_json::to_value(&instance).expect("序列化");
        value.as_object_mut().unwrap().remove("schemaVersion");
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        let read = read(&path).expect("旧文件应能读");
        assert_eq!(read.name, "测试实例");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_rejects_future_schema_version() {
        let dir = temp_dir("future-schema");
        let path = dir.join("instance.json");
        let instance = sample(OffsetDateTime::now_utc());
        let mut value = serde_json::to_value(&instance).expect("序列化");
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION + 1);
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        assert!(read(&path).is_err(), "未来版本应拒绝而不是静默丢字段");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_and_restore_round_trip() {
        let dir = temp_dir("backup-restore");
        let path = dir.join("instance.json");
        let original = sample(OffsetDateTime::now_utc());
        write(&path, &original).expect("初始写入");

        // 备份。
        let backup_path = backup(&path).expect("备份");
        assert!(backup_path.exists());
        assert!(backup_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("instance.json.bak-"));

        // 模拟迁移把文件改坏了。
        let mut value = serde_json::to_value(&original).expect("序列化");
        value["name"] = serde_json::json!("被迁移弄丢的名字");
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        // 回滚。
        restore_latest(&dir).expect("回滚");
        let restored = read(&path).expect("回滚后应能读");
        assert_eq!(restored.name, "测试实例");

        // 备份仍在（回滚不消费备份，下次迁移还能用）。
        assert!(backup_path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_backups_sorted_ascending() {
        let dir = temp_dir("backup-list");
        let path = dir.join("instance.json");
        let original = sample(OffsetDateTime::now_utc());
        write(&path, &original).expect("初始写入");
        backup(&path).unwrap();
        // 睡一秒保证时间戳递增。
        std::thread::sleep(std::time::Duration::from_millis(1100));
        backup(&path).unwrap();
        let backups = list_backups(&dir);
        assert_eq!(backups.len(), 2);
        let names: Vec<String> = backups
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(
            names.first().unwrap() < names.last().unwrap(),
            "应按时间戳升序"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

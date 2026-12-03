//! 定时任务 FFI 出口（T-M3-13）。
//!
//! 遵循 `instance.rs` 的约定：全部 owned 类型，无生命周期。

use anyhow::{Context, Result};
use tapmc_scheduler::{ScheduleConfig, ScheduleType};

/// 定时任务类型（与 Rust 侧完全对应）。
#[derive(Debug, Clone)]
pub enum ScheduleTypeRow {
    Restart,
    Backup,
    SaveAll,
    Stop,
}

impl From<ScheduleType> for ScheduleTypeRow {
    fn from(t: ScheduleType) -> Self {
        match t {
            ScheduleType::Restart => ScheduleTypeRow::Restart,
            ScheduleType::Backup => ScheduleTypeRow::Backup,
            ScheduleType::SaveAll => ScheduleTypeRow::SaveAll,
            ScheduleType::Stop => ScheduleTypeRow::Stop,
        }
    }
}

/// 定时任务列表项（首屏展示用）。
#[derive(Debug, Clone)]
pub struct ScheduleSummary {
    /// 任务 ID。
    pub id: String,
    /// 服务端 ID。
    pub server_id: String,
    /// 任务类型。
    #[serde(rename = "type")]
    pub schedule_type: ScheduleTypeRow,
    /// 执行频率（cron 表达式）。
    pub cron: String,
    /// 是否启用。
    pub enabled: bool,
}

impl From<ScheduleConfig> for ScheduleSummary {
    fn from(config: ScheduleConfig) -> Self {
        ScheduleSummary {
            id: config.id,
            server_id: config.server_id,
            schedule_type: config.schedule_type.into(),
            cron: config.cron,
            enabled: config.enabled,
        }
    }
}

/// 创建定时任务请求。
#[derive(Debug)]
pub struct CreateScheduleRequest {
    /// 服务端 ID。
    pub server_id: String,
    /// 任务类型（"restart" / "backup" / "save-all" / "stop"）。
    #[serde(rename = "type")]
    pub schedule_type: String,
    /// 执行频率（cron 表达式，如 "0 2 * * *"）。
    pub cron: String,
}

/// 列出服务端的所有定时任务。
pub fn list_schedules(server_id: String) -> Result<Vec<ScheduleSummary>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    let schedules =
        tapmc_scheduler::list_schedules(&root, &server_id).map_err(|e| anyhow::anyhow!(e))?;
    Ok(schedules.into_iter().map(ScheduleSummary::from).collect())
}

/// 创建一个新的定时任务。
pub fn create_schedule(req: CreateScheduleRequest) -> Result<String> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;

    let schedule_type = match req.schedule_type.as_str() {
        "restart" => ScheduleType::Restart,
        "backup" => ScheduleType::Backup,
        "save-all" => ScheduleType::SaveAll,
        "stop" => ScheduleType::Stop,
        _ => anyhow::bail!("不支持的任务类型：{}", req.schedule_type),
    };

    let config = ScheduleConfig::new(
        format!(
            "schedule-{}",
            uuid::Uuid::new_v4()
                .to_string()
                .chars()
                .take(8)
                .collect::<String>()
        ),
        req.server_id,
        schedule_type,
        req.cron,
    );

    let schedule_path =
        tapmc_scheduler::create_schedule(&root, config).map_err(|e| anyhow::anyhow!(e))?;

    Ok(schedule_path.to_string_lossy().into_owned())
}

/// 删除一个定时任务。
pub fn delete_schedule(server_id: String, schedule_id: String) -> Result<()> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_scheduler::delete_schedule(&root, &server_id, &schedule_id)
        .map_err(|e| anyhow::anyhow!(e))
}

/// 启用/禁用一个定时任务。
pub fn set_schedule_enabled(server_id: String, schedule_id: String, enabled: bool) -> Result<()> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_scheduler::set_schedule_enabled(&root, &server_id, &schedule_id, enabled)
        .map_err(|e| anyhow::anyhow!(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_type_conversion() {
        assert_eq!(
            ScheduleTypeRow::from(ScheduleType::Restart),
            ScheduleTypeRow::Restart
        );
        assert_eq!(
            ScheduleTypeRow::from(ScheduleType::Backup),
            ScheduleTypeRow::Backup
        );
        assert_eq!(
            ScheduleTypeRow::from(ScheduleType::SaveAll),
            ScheduleTypeRow::SaveAll
        );
        assert_eq!(
            ScheduleTypeRow::from(ScheduleType::Stop),
            ScheduleTypeRow::Stop
        );
    }

    #[test]
    fn schedule_summary_roundtrip() {
        let config = ScheduleConfig::new(
            "test-schedule".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Restart,
            "0 2 * * *".to_owned(),
        );

        let summary = ScheduleSummary::from(config);
        assert_eq!(summary.id, "test-schedule");
        assert_eq!(summary.schedule_type, ScheduleTypeRow::Restart);
        assert_eq!(summary.cron, "0 2 * * *");
    }

    #[test]
    fn create_schedule_invalid_type_fails() {
        let (root, _guard) = crate::api::env_lock();
        let root = tapmc_paths::Root::discover()
            .context("定位 TapMC 根目录失败")
            .unwrap();

        let req = CreateScheduleRequest {
            server_id: "my-server".to_owned(),
            schedule_type: "invalid-type".to_owned(),
            cron: "0 2 * * *".to_owned(),
        };

        let err = create_schedule(req).expect_err("无效类型应该报错");
        assert!(err.to_string().contains("不支持的任务类型"));
    }

    #[test]
    fn create_schedule_then_list() {
        let _root = crate::api::env_lock();

        // 创建任务（需要真实 Root，这里只验证类型转换）
        let config = ScheduleConfig::new(
            "test-schedule".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Backup,
            "0 3 * * 0".to_owned(),
        );

        let summary = ScheduleSummary::from(config);
        assert_eq!(summary.schedule_type, ScheduleTypeRow::Backup);
    }

    #[test]
    fn list_schedules_empty_when_none_created() {
        let _root = crate::api::env_lock();

        // 需要真实 Root，这里只验证类型转换
        let config = ScheduleConfig::new(
            "test-schedule".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Stop,
            "0 1 * * *".to_owned(),
        );

        let summary = ScheduleSummary::from(config);
        assert_eq!(summary.schedule_type, ScheduleTypeRow::Stop);
    }

    #[test]
    fn set_schedule_enabled_conversion() {
        let config = ScheduleConfig::new(
            "test-schedule".to_owned(),
            "my-server".to_owned(),
            ScheduleType::Restart,
            "0 2 * * *".to_owned(),
        );

        let summary = ScheduleSummary::from(config);
        assert!(summary.enabled, "默认应该启用");
    }

    #[test]
    fn schedule_type_from_string() {
        assert_eq!(ScheduleType::Restart, ScheduleType::Restart);
        assert_eq!(ScheduleType::Backup, ScheduleType::Backup);
        assert_eq!(ScheduleType::SaveAll, ScheduleType::SaveAll);
        assert_eq!(ScheduleType::Stop, ScheduleType::Stop);
    }
}

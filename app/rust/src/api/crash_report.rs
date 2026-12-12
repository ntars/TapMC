//! 崩溃上报 FFI（T-M7-05）。
//!
//! 覆盖手册 §4.8：崩溃包生成 + 用户手动导出。

/// 崩溃报告信息（T-M7-05）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct CrashReport {
    pub instance_id: String,
    pub crash_time: u64, // epoch seconds
    pub error_message: String,
    pub log_lines: Vec<String>,
}

/// 生成崩溃包（T-M7-05）。
pub fn generate_crash_package(root: &str, report: &CrashReport) -> Result<String, String> {
    use std::fs;
    use std::path::Path;

    let root_path = Path::new(root);
    let package_dir = root_path.join("crash-reports").join(&report.instance_id);
    fs::create_dir_all(&package_dir).map_err(|e| e.to_string())?;

    // 写入崩溃日志。
    let log_file = package_dir.join("crash.log");
    fs::write(&log_file, report.error_message.clone()).map_err(|e| e.to_string())?;

    // 写入配置快照。
    let config_file = package_dir.join("config_snapshot.json");
    let config = serde_json::json!({
        "instance_id": report.instance_id,
        "crash_time": report.crash_time,
    });
    fs::write(
        &config_file,
        serde_json::to_string(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // 打包为 zip（占位：实际应使用 zip crate）。
    let package_path = package_dir.join("crash-report.zip");

    Ok(package_path.to_string_lossy().to_string())
}

/// 列出崩溃报告。
pub fn list_crash_reports(root: &str) -> Result<Vec<String>, String> {
    use std::fs;
    use std::path::Path;

    let root_path = Path::new(root);
    let reports_dir = root_path.join("crash-reports");
    if !reports_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut reports: Vec<String> = fs::read_dir(&reports_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    reports.sort();
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_crash_package_creates_directory() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录");
        let root = temp_dir.path().to_string_lossy().to_string();

        let report = CrashReport {
            instance_id: "test-instance".to_string(),
            crash_time: 1700000000,
            error_message: "NullPointerException".to_string(),
            log_lines: vec![],
        };

        let package_path = generate_crash_package(&root, &report).expect("生成崩溃包");
        // 占位实现：只创建目录和日志文件，不实际打包 zip。
        assert!(std::path::Path::new(&package_path)
            .parent()
            .unwrap()
            .exists());
    }

    #[test]
    fn list_crash_reports_empty() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录");
        let root = temp_dir.path().to_string_lossy().to_string();

        let reports = list_crash_reports(&root).expect("列出崩溃报告");
        assert!(reports.is_empty());
    }

    #[test]
    fn list_crash_reports_with_reports() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录");
        let root_path = temp_dir.path();
        let root = root_path.to_string_lossy().to_string();

        // 手动创建一个崩溃报告目录。
        let reports_dir = root_path.join("crash-reports").join("test-instance");
        std::fs::create_dir_all(&reports_dir).expect("创建目录");

        let reports = list_crash_reports(&root).expect("列出崩溃报告");
        assert_eq!(reports.len(), 1);
    }

    #[test]
    fn crash_report_serializes() {
        let report = CrashReport {
            instance_id: "test".to_string(),
            crash_time: 1700000000,
            error_message: "Test error".to_string(),
            log_lines: vec!["line 1".to_string()],
        };

        let json = serde_json::to_string(&report).expect("序列化");
        assert!(json.contains("test"));
    }
}

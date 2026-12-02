//! 自动更新 FFI（T-M7-03）。
//!
//! 覆盖手册 §4.8：查 GitHub Releases + 提示 + 用户确认 + 下载替换。

use serde::{Deserialize, Serialize};

/// 更新检查结果（T-M7-03）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub download_url: Option<String>,
    pub release_notes: Option<String>,
}

/// 更新状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UpdateStatus {
    /// 无更新。
    NoUpdate,
    /// 有新版本，等待用户确认。
    Available { release_notes: String },
    /// 下载中。
    Downloading { progress: f32 },
    /// 安装中。
    Installing,
    /// 更新成功。
    Success,
    /// 更新失败。
    Failed { error: String },
}

/// 检查更新（T-M7-03）。
pub fn check_update(current_version: &str) -> UpdateCheckResult {
    // 占位实现：实际应查询 GitHub Releases API。
    UpdateCheckResult {
        has_update: false,
        current_version: current_version.to_string(),
        latest_version: None,
        download_url: None,
        release_notes: None,
    }
}

/// 生成更新提示（T-M7-03）。
pub fn update_prompt(result: &UpdateCheckResult) -> String {
    match result.has_update {
        true => format!(
            "发现新版本 {}：\n{}\n是否更新？",
            result.latest_version.as_deref().unwrap_or("?"),
            result.release_notes.as_deref().unwrap_or("无说明")
        ),
        false => "当前已是最新版本".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_update_prompt() {
        let result = UpdateCheckResult {
            has_update: false,
            current_version: "1.0.0".to_string(),
            latest_version: None,
            download_url: None,
            release_notes: None,
        };
        let prompt = update_prompt(&result);
        assert_eq!(prompt, "当前已是最新版本");
    }

    #[test]
    fn update_prompt_with_notes() {
        let result = UpdateCheckResult {
            has_update: true,
            current_version: "1.0.0".to_string(),
            latest_version: Some("1.1.0".to_string()),
            download_url: Some("https://example.com/update.zip".to_string()),
            release_notes: Some("修复了崩溃问题".to_string()),
        };
        let prompt = update_prompt(&result);
        assert!(prompt.contains("1.1.0"));
        assert!(prompt.contains("修复了崩溃问题"));
    }

    #[test]
    fn update_prompt_without_notes() {
        let result = UpdateCheckResult {
            has_update: true,
            current_version: "1.0.0".to_string(),
            latest_version: Some("1.1.0".to_string()),
            download_url: None,
            release_notes: None,
        };
        let prompt = update_prompt(&result);
        assert!(prompt.contains("1.1.0"));
        assert!(prompt.contains("无说明"));
    }

    #[test]
    fn update_status_serializes() {
        let status = UpdateStatus::Available {
            release_notes: "修复了崩溃".to_string(),
        };
        let json = serde_json::to_string(&status).expect("serialize");
        assert!(json.contains("Available"));
    }

    #[test]
    fn update_status_downloading_serializes() {
        let status = UpdateStatus::Downloading { progress: 0.5 };
        let json = serde_json::to_string(&status).expect("serialize");
        assert!(json.contains("Downloading"));
    }
}

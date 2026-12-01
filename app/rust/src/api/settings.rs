//! 设置的 FFI 出口。
//!
//! 只有四个动作：读、写、恢复默认、问「存在哪」。真正的语义（回退、夹紧、原子写）
//! 全在 `tapmc-settings` 里，这一层只做 Dart 结构体与 Rust 结构体的搬运——
//! 和 `install`/`launch` 一样，逻辑留在 crate 里才能被 Rust 侧的单测覆盖。

use anyhow::{Context, Result};
use tapmc_settings::Settings;

/// 设置的一行一值。
///
/// 字段顺序与设置页的分组一致（根目录 / Java / 内存 / 下载 / 外观 / 账户 / AI）。
/// 全部是基本类型：`Option<String>` 在 Dart 侧就是 `String?`，不需要再套一层枚举。
pub struct SettingsData {
    /// 设置文件版本，Dart 侧只显示。
    pub schema: u32,
    /// 根目录覆盖；`None` = 用平台默认目录。
    pub root_override: Option<String>,
    /// 手动指定的 Java 路径；`None` = 自动挑。
    pub java_path: Option<String>,
    /// 强制 Java 大版本；`0` = 自动。
    pub java_major: u32,
    /// 新建实例默认内存（MB）。
    pub default_memory_mb: u32,
    /// 新建实例是否自动推算内存。
    pub auto_memory: bool,
    /// 下载并发（1–32）。
    pub max_concurrent: u32,
    /// 下载源：`official` / `bmclapi`。
    pub download_mirror: String,
    /// 装完保留 `cache/`。
    pub keep_cache: bool,
    /// 主题：`dark` / `light` / `system`。
    pub theme_mode: String,
    /// 画中画（桌面三端）。
    pub pip_enabled: bool,
    /// 多标签页（桌面三端）。
    pub tabs_enabled: bool,
    /// 启动时检查模组更新。
    pub auto_update_mods: bool,
    /// 当前账户 id；`None` = 未登录。
    pub account_id: Option<String>,
    /// AI 总闸。
    pub ai_enabled: bool,
    /// 已授权的 AI 能力（Dart `AiFeature.name`）。
    pub ai_features: Vec<String>,
}

impl From<Settings> for SettingsData {
    fn from(s: Settings) -> Self {
        Self {
            schema: s.schema,
            root_override: s.root_override,
            java_path: s.java_path,
            java_major: s.java_major,
            default_memory_mb: s.default_memory_mb,
            auto_memory: s.auto_memory,
            max_concurrent: s.max_concurrent,
            download_mirror: s.download_mirror,
            keep_cache: s.keep_cache,
            theme_mode: s.theme_mode,
            pip_enabled: s.pip_enabled,
            tabs_enabled: s.tabs_enabled,
            auto_update_mods: s.auto_update_mods,
            account_id: s.account_id,
            ai_enabled: s.ai_enabled,
            ai_features: s.ai_features,
        }
    }
}

impl From<SettingsData> for Settings {
    fn from(d: SettingsData) -> Self {
        Self {
            schema: d.schema,
            root_override: d.root_override,
            java_path: d.java_path,
            java_major: d.java_major,
            default_memory_mb: d.default_memory_mb,
            auto_memory: d.auto_memory,
            max_concurrent: d.max_concurrent,
            download_mirror: d.download_mirror,
            keep_cache: d.keep_cache,
            theme_mode: d.theme_mode,
            pip_enabled: d.pip_enabled,
            tabs_enabled: d.tabs_enabled,
            auto_update_mods: d.auto_update_mods,
            account_id: d.account_id,
            ai_enabled: d.ai_enabled,
            ai_features: d.ai_features,
        }
    }
}

/// 读设置。文件不存在或坏掉时给默认值（不抛错）。
pub fn settings_load() -> Result<SettingsData> {
    let base = super::game::base_root()?;
    Ok(tapmc_settings::load(&base).into())
}

/// 写设置，返回落盘路径。
///
/// 写之前会先夹紧（并发、内存、主题白名单）——Dart 侧传什么都不会把启动器写坏。
pub fn settings_save(data: SettingsData) -> Result<String> {
    let base = super::game::base_root()?;
    let path = tapmc_settings::save(&base, &data.into()).context("保存设置失败")?;
    Ok(path.display().to_string())
}

/// 恢复默认并落盘。
pub fn settings_reset() -> Result<SettingsData> {
    let base = super::game::base_root()?;
    tapmc_settings::reset(&base).context("恢复默认设置失败")?;
    Ok(tapmc_settings::load(&base).into())
}

/// 设置文件的绝对路径（UI 上「存在哪」那一行）。
pub fn settings_path() -> Result<String> {
    let base = super::game::base_root()?;
    Ok(tapmc_settings::path_of(&base).display().to_string())
}

/// 实际生效的根目录（考虑 `root_override` 之后）。
pub fn settings_effective_root() -> Result<String> {
    let root = super::game::open_root()?;
    Ok(root.path().display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_round_trip_keeps_every_field() {
        let original = Settings {
            theme_mode: "light".to_string(),
            max_concurrent: 4,
            ai_enabled: true,
            ai_features: vec!["takeover".to_string()],
            account_id: Some("offline-x".to_string()),
            java_major: 21,
            ..Settings::default()
        }
        .sanitised();
        let back: Settings = SettingsData::from(original.clone()).into();
        assert_eq!(back.sanitised(), original);
    }

    #[test]
    fn data_from_dart_is_sanitised_on_save() {
        let dirty = SettingsData {
            schema: 0,
            root_override: Some("  ".to_string()),
            java_path: None,
            java_major: 0,
            default_memory_mb: 99_999,
            auto_memory: false,
            max_concurrent: 0,
            download_mirror: "mirror".to_string(),
            keep_cache: false,
            theme_mode: "blue".to_string(),
            pip_enabled: false,
            tabs_enabled: true,
            auto_update_mods: false,
            account_id: Some("  ".to_string()),
            ai_enabled: false,
            ai_features: vec!["takeover".to_string()],
        };
        let settings: Settings = dirty.into();
        let clean = settings.sanitised();
        assert_eq!(clean.max_concurrent, tapmc_settings::CONCURRENT_MIN);
        assert_eq!(clean.default_memory_mb, tapmc_settings::MEMORY_MAX);
        assert_eq!(clean.theme_mode, "dark");
        assert_eq!(clean.download_mirror, "official");
        assert_eq!(clean.root_override, None);
        assert_eq!(clean.account_id, None);
    }
}

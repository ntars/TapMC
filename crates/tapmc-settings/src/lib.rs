//! tapmc-settings — 全局设置的唯一真源（`settings.json`）。
//!
//! 为什么单独一个 crate 而不是塞进 `tapmc-core`：core 的契约是「只有数据与纯函数，
//! 不碰磁盘」（见 `tapmc_core` 的 crate 文档）。设置的读写要动文件，硬塞进去会让
//! 那条契约失效，之后每个平台差异都会顺着它漏进领域模型。
//!
//! 为什么也不塞进 `tapmc-paths`：那一层只回答「路径是什么」。让它顺便读写 JSON，
//! 就成了第二个 config 模块，`R-TAP-04` 的「路径只有一个出口」会退化成「路径和配置各有一个出口」。
//!
//! 三个不变量：
//!
//! 1. **读永不失败**。文件不存在、JSON 坏掉、字段类型不对，全都回退到默认值并
//!    `tracing::warn!`。启动器因为一个配置文件读不了就打不开，是最糟的体验；
//!    而且用户没有别的入口去修它。
//! 2. **坏文件不覆盖**。解析失败时只在内存里用默认值，用户不动设置就不写盘——
//!    他手改坏的那份还能自己修，不会被我们悄悄清空。
//! 3. **写是原子的**。先写 `settings.json.tmp` 再 `rename`，中途掉电不会留下半个 JSON。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tapmc_paths::Root;

/// 当前设置文件的版本号。
///
/// 加字段不需要动它（`#[serde(default)]` 已经兜住）；只有语义变了才 +1，
/// 那时在 `sanitised()` 里按旧版本补偿。
pub const SCHEMA: u32 = 1;

/// 下载并发下限。
pub const CONCURRENT_MIN: u32 = 1;
/// 下载并发上限。手册 §15 实测 8 最快，32 反而更慢——上限保留 32，只做夹紧不阻拦。
pub const CONCURRENT_MAX: u32 = 32;
/// 内存下限（MB）。
pub const MEMORY_MIN: u32 = 512;
/// 内存上限（MB）。再大对 JVM 的 GC 停顿没有好处。
pub const MEMORY_MAX: u32 = 65536;

/// 主题模式白名单。
pub const THEME_MODES: [&str; 3] = ["dark", "light", "system"];

/// 下载源白名单：`official`（Mojang 官方）与 `bmclapi`（国内镜像）。
pub const DOWNLOAD_MIRRORS: [&str; 2] = ["official", "bmclapi"];

/// AI 六项能力（手册 §6.10.1）。**字符串必须与 Dart 的 `AiFeature.name` 完全一致**，
/// 否则用户在设置页勾的项在重启后会静默消失（被 `sanitised()` 当成未知项滤掉）。
pub const AI_FEATURES: [&str; 6] = [
    "crashAnalysis",
    "writeDatapack",
    "writeScript",
    "writeFullMod",
    "takeover",
    "companion",
];

/// 全局设置。
///
/// 每个字段都对应设置页上的一项（手册 §16 T-M3-05 的六组：根目录 / Java / 内存 /
/// 下载 / 外观 / 账户）。字段名用 snake_case 落盘，与 `instance.json` 的风格一致。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 设置文件版本。只由 `sanitised()` 写，读到旧的会被抬到 `SCHEMA`。
    pub schema: u32,

    /// 根目录覆盖。`None` = 用平台默认目录（macOS `~/Library/Application Support/TapMC` 等）。
    ///
    /// 存的是绝对路径字符串：用户可能把根目录指到外置盘，那里没有「相对谁」的概念。
    pub root_override: Option<String>,

    /// 手动指定的 Java 可执行文件。`None` = 按游戏版本自动挑。
    pub java_path: Option<String>,

    /// 强制使用的 Java 大版本。`0` = 自动（1.20.5+ 要 21、1.17–1.20.4 要 17、更早要 8）。
    pub java_major: u32,

    /// 新建实例时的默认内存（MB）。
    pub default_memory_mb: u32,

    /// 新建实例时内存是否交给自动推算。
    pub auto_memory: bool,

    /// 下载并发线程数。
    pub max_concurrent: u32,

    /// 下载源：`official` / `bmclapi`。
    pub download_mirror: String,

    /// 装完之后保留 `cache/` 里的原始文件（重装时不用再下一次）。
    pub keep_cache: bool,

    /// 主题：`dark` / `light` / `system`。
    pub theme_mode: String,

    /// 画中画/悬浮窗口（仅桌面三端，手册 §2.9）。
    pub pip_enabled: bool,

    /// 多标签页（桌面三端默认开）。
    pub tabs_enabled: bool,

    /// 启动时检查模组更新。
    pub auto_update_mods: bool,

    /// 当前选中的账户 id（`accounts/<id>.json` 的文件名）。`None` = 未登录。
    pub account_id: Option<String>,

    /// AI 总闸。
    pub ai_enabled: bool,

    /// 已授权的 AI 能力（`AI_FEATURES` 的子集）。
    pub ai_features: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            root_override: None,
            java_path: None,
            java_major: 0,
            default_memory_mb: 4096,
            auto_memory: true,
            max_concurrent: 8,
            download_mirror: "official".to_string(),
            keep_cache: true,
            theme_mode: "dark".to_string(),
            pip_enabled: false,
            tabs_enabled: true,
            auto_update_mods: false,
            account_id: None,
            ai_enabled: false,
            ai_features: Vec::new(),
        }
    }
}

impl Settings {
    /// 把越界值夹回合法区间、滤掉未知枚举项。
    ///
    /// 为什么读的时候也要夹：用户手改 `"max_concurrent": 999` 是常见操作，
    /// 直接拿去做信号量大小会一次性开出 999 个连接。夹紧比报错好——
    /// 设置页读不出来就没法改回来。
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.schema = SCHEMA;
        self.max_concurrent = self.max_concurrent.clamp(CONCURRENT_MIN, CONCURRENT_MAX);
        self.default_memory_mb = self.default_memory_mb.clamp(MEMORY_MIN, MEMORY_MAX);
        if !THEME_MODES.contains(&self.theme_mode.as_str()) {
            self.theme_mode = "dark".to_string();
        }
        if !DOWNLOAD_MIRRORS.contains(&self.download_mirror.as_str()) {
            self.download_mirror = "official".to_string();
        }
        // 空字符串当没填：输入框清空后落盘是 ""，不能用它去 spawn java。
        self.root_override = clean_path(self.root_override);
        self.java_path = clean_path(self.java_path);
        self.account_id = self.account_id.filter(|id| !id.trim().is_empty());
        self.ai_features
            .retain(|f| AI_FEATURES.contains(&f.as_str()));
        self.ai_features.sort();
        self.ai_features.dedup();
        // 总闸关着却留着授权项，下次一开就等于全部默许——这里兜一道。
        if !self.ai_enabled {
            self.ai_features.clear();
        }
        self
    }

    /// 生效的根目录：`root_override` 优先，否则用传进来的基础根。
    #[must_use]
    pub fn effective_root(&self, base: &Root) -> Root {
        match self
            .root_override
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            Some(path) => Root::new(path),
            None => base.clone(),
        }
    }

    /// 把 AI 能力转成字符串列表（Dart 侧枚举名）。
    #[must_use]
    pub fn ai_features(&self) -> &[String] {
        &self.ai_features
    }
}

/// 空串 → `None`；两侧空白去掉；不是绝对路径的丢弃。
///
/// 相对路径在 `root_override` 里没有意义（进程的工作目录每端都不一样），
/// 在 `java_path` 里也不行（启动子进程时 cwd 是实例目录）。
fn clean_path(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .filter(|v| Path::new(v).is_absolute())
}

/// 读写设置时的失败原因。**只有写会失败**——读一律回退默认值。
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// 建目录 / 写文件 / 改名的失败。
    #[error("写设置文件失败 {path}：{source}")]
    Io {
        /// 目标路径。
        path: PathBuf,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 序列化成 JSON 失败（理论上不会发生，留着是为了不 unwrap）。
    #[error("序列化设置失败：{0}")]
    Encode(#[from] serde_json::Error),
}

/// 设置文件的路径（基础根下）。
#[must_use]
pub fn path_of(root: &Root) -> PathBuf {
    root.settings_file()
}

/// 读设置。**永不失败**：任何问题都退回默认值。
///
/// 返回的 `Settings` 一定已经过 `sanitised()`。
#[must_use]
pub fn load(root: &Root) -> Settings {
    let path = path_of(root);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            // 首次启动：静默用默认值，不写盘（写盘时机交给用户第一次改设置）。
            tracing::debug!(path = %path.display(), "还没有设置文件，用默认值");
            return Settings::default();
        }
        Err(err) => {
            tracing::warn!(path = %path.display(), error = %err, "读设置文件失败，用默认值");
            return Settings::default();
        }
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(settings) => settings.sanitised(),
        Err(err) => {
            // 不覆盖坏文件：用户可能只是漏了一个逗号，还能自己修。
            tracing::warn!(
                path = %path.display(),
                error = %err,
                "设置文件解析失败，本次用默认值（文件保持原样）"
            );
            Settings::default()
        }
    }
}

/// 写设置。先写 `.tmp` 再原子替换。
///
/// 返回最终落盘的路径，方便调用方在 UI 上显示「存在哪」。
pub fn save(root: &Root, settings: &Settings) -> Result<PathBuf, SettingsError> {
    let path = path_of(root);
    let settings = settings.clone().sanitised();
    let body = serde_json::to_string_pretty(&settings)?;
    let tmp = path.with_extension("json.tmp");
    let io_err = |p: &Path| {
        let p = p.to_path_buf();
        move |source: std::io::Error| SettingsError::Io { path: p, source }
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_err(parent))?;
    }
    std::fs::write(&tmp, body.as_bytes()).map_err(io_err(&tmp))?;
    std::fs::rename(&tmp, &path).map_err(io_err(&path))?;
    tracing::debug!(path = %path.display(), "设置已保存");
    Ok(path)
}

/// 恢复默认设置并落盘。
pub fn reset(root: &Root) -> Result<PathBuf, SettingsError> {
    save(root, &Settings::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> Root {
        let dir = std::env::temp_dir().join(format!(
            "tapmc-settings-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Root::new(dir)
    }

    #[test]
    fn round_trip_keeps_values() {
        let root = temp_root("roundtrip");
        let settings = Settings {
            theme_mode: "light".to_string(),
            max_concurrent: 12,
            default_memory_mb: 6144,
            ai_enabled: true,
            ai_features: vec!["crashAnalysis".to_string(), "takeover".to_string()],
            account_id: Some("offline-abc".to_string()),
            ..Settings::default()
        };

        let path = save(&root, &settings).expect("写设置");
        assert!(path.is_file());
        assert_eq!(path, root.settings_file());

        let loaded = load(&root);
        assert_eq!(loaded, settings.sanitised());
        assert_eq!(loaded.theme_mode, "light");
        assert_eq!(loaded.ai_features, vec!["crashAnalysis", "takeover"]);
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn missing_file_falls_back_to_default() {
        let root = temp_root("missing");
        let loaded = load(&root);
        assert_eq!(loaded, Settings::default());
        // 读不该顺手写盘。
        assert!(!root.settings_file().exists());
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn broken_json_is_not_overwritten() {
        let root = temp_root("broken");
        std::fs::create_dir_all(root.path()).unwrap();
        std::fs::write(root.settings_file(), b"{ \"theme_mode\": ").unwrap();

        let loaded = load(&root);
        assert_eq!(loaded, Settings::default());
        // 原文件必须还在，且内容没被我们改写。
        let raw = std::fs::read_to_string(root.settings_file()).unwrap();
        assert_eq!(raw, "{ \"theme_mode\": ");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let settings = Settings {
            max_concurrent: 999,
            default_memory_mb: 1,
            theme_mode: "solarized".to_string(),
            download_mirror: "ftp".to_string(),
            ai_enabled: false,
            ai_features: vec!["takeover".to_string(), "nope".to_string()],
            root_override: Some("relative/path".to_string()),
            ..Settings::default()
        }
        .sanitised();
        assert_eq!(settings.max_concurrent, CONCURRENT_MAX);
        assert_eq!(settings.default_memory_mb, MEMORY_MIN);
        assert_eq!(settings.theme_mode, "dark");
        assert_eq!(settings.download_mirror, "official");
        // 总闸关着时授权项一律清空。
        assert!(settings.ai_features.is_empty());
        // 相对路径不当作根目录。
        assert_eq!(settings.root_override, None);
    }

    #[test]
    fn unknown_fields_are_ignored_and_schema_is_lifted() {
        let root = temp_root("schema");
        std::fs::create_dir_all(root.path()).unwrap();
        std::fs::write(
            root.settings_file(),
            br#"{ "schema": 0, "theme_mode": "light", "future_field": true }"#,
        )
        .unwrap();
        let loaded = load(&root);
        assert_eq!(loaded.schema, SCHEMA);
        assert_eq!(loaded.theme_mode, "light");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn save_leaves_no_tmp_file() {
        let root = temp_root("atomic");
        save(&root, &Settings::default()).unwrap();
        let tmp = root.settings_file().with_extension("json.tmp");
        assert!(!tmp.exists());
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn effective_root_follows_override_when_absolute() {
        let base = temp_root("base");
        let default = Settings::default();
        assert_eq!(default.effective_root(&base).path(), base.path());

        let other = std::env::temp_dir().join("tapmc-settings-elsewhere");
        let settings = Settings {
            root_override: Some(other.display().to_string()),
            ..Settings::default()
        }
        .sanitised();
        assert_eq!(settings.effective_root(&base).path(), other.as_path());
    }
}

//! tapmc-core — TapMC 的域模型。
//!
//! 这一层只有数据与纯函数：**没有文件 IO，没有网络，没有线程**。
//! 所有 crate 都依赖它，它不依赖任何一个 crate（依赖方向的最底层）。
//!
//! 为什么不把 `Instance` 的读写放在这里：读写要拼路径、要动磁盘，
//! 那属于 `tapmc-paths` 与调用方；core 一旦碰 IO，就会被各平台差异污染，
//! 七端一份逻辑的前提就没了。

#![forbid(unsafe_code)]

//! `instance.json` 读写与升级前自动备份（清单 M-4，手册 §9.5）。
//!
//! 例外说明：core 原则「不碰 IO」，但 `instance.json` 的备份/回滚是数据
//! 完整性防线，必须与 `Instance` 同层维护（否则各调用方各写一份备份逻辑，
//! 迁移时必然漏）。本模块只做 `instance.json` 这一个文件的读写与备份，
//! 不做实例目录骨架、不做版本清单等其它 IO。
pub mod bedrock_ui;
pub mod instance_json;

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// 实例标识的最大长度。目录名 = 实例 id，超长会在部分文件系统上失败。
pub const INSTANCE_ID_MAX_LEN: usize = 64;

/// 实例标识。
///
/// 它同时是 `instances/<id>/` 的目录名，因此字符集被刻意收紧：
/// 只允许小写字母、数字、`.`、`_`、`-`，且必须以字母或数字开头。
/// 这条约束挡掉 `..`、`/`、`\`、空格与大小写不敏感的迁移问题——
/// 一个实例 id 不可能逃出 `instances/` 目录（R-TAP-11）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InstanceId(String);

/// `InstanceId::new` 的失败原因。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("非法实例 id `{input}`：{reason}")]
pub struct InvalidInstanceId {
    /// 被拒绝的原始输入。
    pub input: String,
    /// 为什么被拒绝（人类可读）。
    pub reason: &'static str,
}

impl InstanceId {
    /// 校验并构造。
    pub fn new(raw: impl Into<String>) -> Result<Self, InvalidInstanceId> {
        let input: String = raw.into();
        let reason = if input.is_empty() {
            Some("不能为空")
        } else if input.len() > INSTANCE_ID_MAX_LEN {
            Some("超过 64 字节")
        } else if !input
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
        {
            Some("只允许小写字母、数字、`.`、`_`、`-`")
        } else if !input
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            Some("必须以小写字母或数字开头")
        } else {
            None
        };
        match reason {
            Some(r) => Err(InvalidInstanceId { input, reason: r }),
            None => Ok(Self(input)),
        }
    }

    /// 以 `&str` 取用。
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for InstanceId {
    type Err = InvalidInstanceId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

/// 加载器种类。决定安装流程、`mods/` 语义与是否需要 installer jar。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoaderKind {
    /// 原版。
    #[default]
    Vanilla,
    /// Forge（1.13+ 走 `--installClient`，老版本另一条路）。
    Forge,
    /// NeoForge（1.20.1 起从 Forge 分叉）。
    ///
    /// 与 [`Self::OptiFine`] 同理：默认会写成 `neo_forge`，和 CLI 的 `neoforge` 不一致。
    /// 旧文件仍按 `neo_forge` 读得回来。
    #[serde(rename = "neoforge", alias = "neo_forge")]
    NeoForge,
    /// Fabric。
    Fabric,
    /// Quilt（Fabric 分支）。
    Quilt,
    /// LiteLoader（1.12.2 及更早）。
    ///
    /// 同上：默认 `lite_loader`，CLI 与目录名都用 `liteloader`。
    #[serde(rename = "liteloader", alias = "lite_loader")]
    LiteLoader,
    /// Legacy Fabric（1.8–1.13 的 Fabric）。
    ///
    /// 同上：默认 `legacy_fabric`，而 CLI 的 `--loader` 值用连字符。
    #[serde(rename = "legacy-fabric", alias = "legacy_fabric")]
    LegacyFabric,
    /// OptiFine（闭源，只能引导安装）。
    ///
    /// 显式改名：`rename_all = "snake_case"` 会把它拆成 `opti_fine`，
    /// 而 CLI、`as_str` 和用户手改的 `instance.json` 里都是 `optifine`。
    #[serde(rename = "optifine")]
    OptiFine,
}

impl LoaderKind {
    /// 是否可以由 TapMC 静默执行官方 installer。
    ///
    /// OptiFine 返回 `false`：它闭源、安装器带 GUI 且要勾选条款，
    /// 只能“检测 + 引导 + 装完扫描结果”（T-M2-05），不能当成可静默安装的加载器。
    #[must_use]
    pub fn needs_installer(self) -> bool {
        matches!(self, Self::Forge | Self::NeoForge | Self::LiteLoader)
    }

    /// 是否需要人工接手的引导安装（目前只有 OptiFine）。
    #[must_use]
    pub fn needs_guided_install(self) -> bool {
        matches!(self, Self::OptiFine)
    }

    /// 是否需要独立加载器版本号（Fabric/Quilt 必须，原版不需要）。
    #[must_use]
    pub fn needs_loader_version(self) -> bool {
        !matches!(self, Self::Vanilla)
    }

    /// 稳定字符串，用于目录名与日志。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::LiteLoader => "liteloader",
            Self::LegacyFabric => "legacy-fabric",
            Self::OptiFine => "optifine",
        }
    }
}

impl fmt::Display for LoaderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 实例隔离模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IsolationMode {
    /// 每个实例独立 `.minecraft/`（默认）。
    #[default]
    Isolated,
    /// 共用 `<root>/shared/` 下的 mods/saves/config。
    Shared,
}

/// 内存分配。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemorySpec {
    /// 按机器内存自动取。
    Auto,
    /// 固定 MB。
    Fixed(u32),
}

/// 自动内存的下界：低于 2GB，1.20 会因为 GC 频繁卡到不可玩。
pub const MEMORY_AUTO_MIN_MB: u32 = 2_048;
/// 自动内存的上界：§15 实测堆越大 GC 停顿越长，超过 8GB 反而更慢。
pub const MEMORY_AUTO_MAX_MB: u32 = 8_192;
/// 手动内存的合法区间下界（1GB 只够跑 1.16 及更早）。
pub const MEMORY_FIXED_MIN_MB: u32 = 1_024;
/// 手动内存的合法区间上界。
pub const MEMORY_FIXED_MAX_MB: u32 = 32_768;

impl MemorySpec {
    /// 算出实际要传给 `-Xmx` 的 MB。
    ///
    /// `Auto` 取机器可用内存的一半，再夹到 2–8GB：
    /// 一半是经验值（留一半给系统与 GC 的堆外内存），
    /// 上限 8GB 来自 §15 的实测——堆再大，Full GC 的停顿比省下的加载时间更亏。
    #[must_use]
    pub fn resolve_mb(self, available_mb: u32) -> u32 {
        match self {
            Self::Fixed(mb) => mb.clamp(MEMORY_FIXED_MIN_MB, MEMORY_FIXED_MAX_MB),
            Self::Auto => (available_mb / 2).clamp(MEMORY_AUTO_MIN_MB, MEMORY_AUTO_MAX_MB),
        }
    }
}

/// 一个实例的完整元数据，落在 `instances/<id>/instance.json`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    /// 实例 id，同时也是目录名。
    pub id: InstanceId,
    /// 展示名，可与 id 不同（允许中文与空格）。
    pub name: String,
    /// 游戏版本，例如 `1.20.1`。
    pub game_version: String,
    /// 加载器。
    #[serde(default)]
    pub loader: LoaderKind,
    /// 加载器版本；原版为 `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
    /// 实际要启动的版本 id（`versions/<id>/` 目录名）。
    ///
    /// 只有 installer 自己说了算的加载器才需要它：Forge 系产物是
    /// `1.20.1-forge-47.2.0`，NeoForge 20.4 却是 `neoforge-20.4.237`，
    /// 公式猜不准——装的时候把 installer 真实写出的目录名记下来最省事。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    /// 隔离模式。
    #[serde(default)]
    pub isolation: IsolationMode,
    /// 用户指定的 java 可执行文件；`None` 表示自动探测（T-M1-04）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_override: Option<PathBuf>,
    /// 内存。
    #[serde(default = "default_memory")]
    pub memory_mb: MemorySpec,
    /// 追加的 JVM 参数（在库参数之后、主类之前）。
    #[serde(default)]
    pub jvm_args: Vec<String>,
    /// 追加的游戏参数（在主类之后）。
    #[serde(default)]
    pub game_args: Vec<String>,
    /// 创建时间（RFC 3339 存盘，人工可读）。
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

fn default_memory() -> MemorySpec {
    MemorySpec::Auto
}

impl Instance {
    /// 新建一个最小原版实例记录（不落盘，落盘是调用方的事）。
    #[must_use]
    pub fn new_vanilla(
        id: InstanceId,
        game_version: impl Into<String>,
        now: OffsetDateTime,
    ) -> Self {
        let game_version = game_version.into();
        let name = format!("{game_version} 原版");
        Self {
            id,
            name,
            game_version,
            loader: LoaderKind::Vanilla,
            loader_version: None,
            version_id: None,
            isolation: IsolationMode::Isolated,
            java_override: None,
            memory_mb: MemorySpec::Auto,
            jvm_args: Vec::new(),
            game_args: Vec::new(),
            created_at: now,
        }
    }

    /// 序列化为带缩进的 JSON（`instance.json` 要能被用户手改）。
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// 从 JSON 反序列化。
    pub fn from_json(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_kind_serde_names_match_disk_and_cli() {
        // instance.json 是用户会手改的文件，CLI 也按这些字符串分派：不许出现 opti_fine。
        for (kind, name) in [
            (LoaderKind::Vanilla, "vanilla"),
            (LoaderKind::Forge, "forge"),
            (LoaderKind::NeoForge, "neoforge"),
            (LoaderKind::Fabric, "fabric"),
            (LoaderKind::Quilt, "quilt"),
            (LoaderKind::LiteLoader, "liteloader"),
            (LoaderKind::LegacyFabric, "legacy-fabric"),
            (LoaderKind::OptiFine, "optifine"),
        ] {
            let json = serde_json::to_string(&kind).expect("序列化");
            assert_eq!(json, format!("\"{name}\""));
            let back: LoaderKind = serde_json::from_str(&json).expect("反序列化");
            assert_eq!(back, kind);
        }
    }

    #[test]
    fn instance_id_accepts_normal_ids() {
        for raw in ["test", "1.20.1", "1.20.1-forge-47.2.0-abc123", "a_b.c-d"] {
            assert!(InstanceId::new(raw).is_ok(), "{raw} 应被接受");
        }
    }

    #[test]
    fn instance_id_rejects_escapes_and_noise() {
        for raw in ["", "..", "a/b", "a\\b", "A", "-abc", ".abc", "a b", "中文"] {
            assert!(InstanceId::new(raw).is_err(), "{raw} 应被拒绝");
        }
        let long = "a".repeat(INSTANCE_ID_MAX_LEN + 1);
        assert!(InstanceId::new(long).is_err());
    }

    #[test]
    fn auto_memory_is_clamped_to_measured_sweet_spot() {
        assert_eq!(MemorySpec::Auto.resolve_mb(512), MEMORY_AUTO_MIN_MB);
        assert_eq!(MemorySpec::Auto.resolve_mb(16_384), 8_192);
        assert_eq!(MemorySpec::Auto.resolve_mb(8_192), 4_096);
    }

    #[test]
    fn fixed_memory_is_clamped() {
        assert_eq!(MemorySpec::Fixed(64).resolve_mb(0), MEMORY_FIXED_MIN_MB);
        assert_eq!(
            MemorySpec::Fixed(1_000_000).resolve_mb(0),
            MEMORY_FIXED_MAX_MB
        );
    }

    #[test]
    fn instance_roundtrips_through_json() {
        let id = InstanceId::new("test").expect("id");
        let created = OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("time");
        let inst = Instance::new_vanilla(id, "1.20.1", created);
        let json = inst.to_json_pretty().expect("序列化");
        assert!(
            json.contains("\"created_at\": \"2023-11-14T22:13:20Z\""),
            "{json}"
        );
        let back = Instance::from_json(&json).expect("反序列化");
        assert_eq!(inst, back);
    }

    #[test]
    fn loader_kinds_report_install_needs() {
        assert!(LoaderKind::Forge.needs_installer());
        assert!(!LoaderKind::Fabric.needs_installer());
        assert!(!LoaderKind::OptiFine.needs_installer());
        assert!(LoaderKind::OptiFine.needs_guided_install());
        assert!(!LoaderKind::Vanilla.needs_loader_version());
        assert!(LoaderKind::Quilt.needs_loader_version());
    }
}

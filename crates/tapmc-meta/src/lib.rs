//! tapmc-meta — Mojang 元数据客户端与三级缓存（T-M1-02）。
//!
//! 三级缓存不是性能优化，是可用性要求：`version_manifest_v2.json` 几百 KB、
//! 每个 `versions/<id>.json` 几十 KB、`assets/indexes/<id>.json` 一到几 MB。
//! 网络一抖就重拉，启动会从 2 秒变成 30 秒；断网时更是直接启动不了。
//!
//! 缓存策略：
//!
//! | 对象 | 位置 | 有效期 | 理由 |
//! | --- | --- | --- | --- |
//! | manifest | `<root>/cache/meta/version_manifest_v2.json` | 30 分钟 | 新版本发布不频繁，但要能感知 |
//! | version json | `<root>/cache/meta/versions/<id>.json` | 永久 | 已发布的版本 JSON 不会变 |
//! | asset index | `<root>/assets/indexes/<id>.json` | 永久 | 游戏自己也要读这个文件，不能只放缓存 |
//!
//! 网络失败时**回落到缓存**；只有缓存也没有才报错。
//! 因此“断网后第二次调用命中缓存”是设计出来的，不是碰巧。

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod cache;
pub mod client;

pub use cache::MetaCache;
pub use client::{MetaClient, MetaSource};

/// 官方版本清单地址（v2 带 sha1 与 complianceLevel）。
pub const OFFICIAL_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// manifest 的缓存有效期：30 分钟。
pub const MANIFEST_TTL_SECS: u64 = 30 * 60;

/// 元数据层错误。
#[derive(Debug, thiserror::Error)]
pub enum MetaError {
    /// HTTP 传输失败。
    #[error("请求 `{url}` 失败：{source}")]
    Http {
        /// 请求地址。
        url: String,
        /// 底层错误。
        #[source]
        source: reqwest::Error,
    },
    /// 服务器返回非 2xx。
    #[error("请求 `{url}` 返回 HTTP {status}")]
    Status {
        /// 请求地址。
        url: String,
        /// 状态码。
        status: u16,
    },
    /// JSON 解析失败。
    #[error("解析 {what} 失败：{source}")]
    Json {
        /// 解析的是什么（人类可读）。
        what: &'static str,
        /// 底层错误。
        #[source]
        source: serde_json::Error,
    },
    /// 所有源都失败且没有缓存。
    #[error("{what} 无可用来源，且本地没有缓存")]
    NoSource {
        /// 缺的是什么。
        what: &'static str,
    },
    /// 缓存读写失败。
    #[error("缓存 `{path}` 读写失败：{source}")]
    Cache {
        /// 出错的路径。
        path: std::path::PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
}

/// 版本清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionManifest {
    /// 最新正式版与快照。
    pub latest: LatestVersions,
    /// 全部版本（新→旧）。
    pub versions: Vec<VersionSummary>,
}

/// `latest` 字段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestVersions {
    /// 最新正式版 id。
    pub release: String,
    /// 最新快照 id。
    pub snapshot: String,
}

/// 清单里的一条版本摘要。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionSummary {
    /// 版本 id，例如 `1.20.1`。
    pub id: String,
    /// `release` / `snapshot` / `old_beta` / `old_alpha`。
    #[serde(rename = "type")]
    pub version_type: String,
    /// 版本 JSON 的下载地址。
    pub url: String,
    /// 版本 JSON 的 SHA-1。
    pub sha1: String,
    /// 发布时间（ISO 8601）。
    #[serde(default)]
    pub time: Option<String>,
    /// 实际发布时间（ISO 8601）。
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
    /// 合规等级（1 表示 `--demo` 之类受限参数不可用）。
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: Option<u32>,
}

/// 完整版本 JSON。只声明启动与安装要用到的字段，其余忽略。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionJson {
    /// 版本 id。
    pub id: String,
    /// `release` / `snapshot` …
    #[serde(rename = "type", default)]
    pub version_type: String,
    /// 主类。
    #[serde(rename = "mainClass", default)]
    pub main_class: String,
    /// 继承的父版本（Forge/Fabric 的版本 JSON 靠它链到原版）。
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    /// 资源索引引用。
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<AssetIndexRef>,
    /// 旧字段，等价于 `assetIndex.id`。
    #[serde(default)]
    pub assets: Option<String>,
    /// 客户端/服务端 jar 等下载项。
    #[serde(default)]
    pub downloads: VersionDownloads,
    /// 需要的 Java 版本（R-TAP-08：必须读这里，不许硬编码）。
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<JavaVersion>,
    /// 依赖库。
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// 1.13+ 的参数结构。
    #[serde(default)]
    pub arguments: Option<Arguments>,
    /// 1.12 及更早的参数写法（空格分隔的占位符串）。
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    /// 合规等级。
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: Option<u32>,
    /// 启动器最低版本要求。
    #[serde(rename = "minimumLauncherVersion", default)]
    pub minimum_launcher_version: Option<u32>,
}

/// 资源索引引用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetIndexRef {
    /// 索引 id（例如 `5`）。
    pub id: String,
    /// 索引文件 SHA-1。
    pub sha1: String,
    /// 索引文件大小。
    #[serde(default)]
    pub size: u64,
    /// 索引文件地址。
    pub url: String,
    /// 解包后的总大小（仅展示用）。
    #[serde(rename = "totalSize", default)]
    pub total_size: u64,
}

/// 版本下载项。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionDownloads {
    /// 客户端 jar。
    #[serde(default)]
    pub client: Option<Artifact>,
    /// 服务端 jar。
    #[serde(default)]
    pub server: Option<Artifact>,
    /// Windows 版服务端。
    #[serde(default)]
    pub server_mappings: Option<Artifact>,
}

/// 一个可下载文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    /// 相对 `libraries/` 的路径；老版本 JSON 没有这个字段，需从 maven 坐标推导。
    #[serde(default)]
    pub path: Option<String>,
    /// SHA-1。
    #[serde(default)]
    pub sha1: String,
    /// 字节数。
    #[serde(default)]
    pub size: u64,
    /// 下载地址。
    #[serde(default)]
    pub url: String,
}

/// Java 版本要求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JavaVersion {
    /// Mojang 运行时组件名（`java-runtime-gamma` 等）。
    #[serde(default)]
    pub component: String,
    /// 主版本号（8 / 17 / 21）。
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

/// 依赖库。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    /// maven 坐标 `group:artifact:version[:classifier]`。
    pub name: String,
    /// 下载项。
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    /// 原生库映射：`{"natives-osx": "natives-macos"}` 之类。
    #[serde(default)]
    pub natives: BTreeMap<String, String>,
    /// 适用规则；为空表示无条件适用。
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// 解压规则。
    #[serde(default)]
    pub extract: Option<ExtractRule>,
    /// maven 仓库根（Fabric / Quilt 的 profile JSON 用这个字段代替 `downloads`）。
    #[serde(default)]
    pub url: Option<String>,
    /// 摘要。maven 风格的库把 sha1 直接写在库条目上。
    #[serde(default)]
    pub sha1: Option<String>,
    /// 字节数。
    #[serde(default)]
    pub size: Option<u64>,
}

/// 官方库仓库根。库条目没写 `url` 时用它。
pub const DEFAULT_LIBRARY_BASE: &str = "https://libraries.minecraft.net/";

/// 库的下载项。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryDownloads {
    /// 主构件。
    #[serde(default)]
    pub artifact: Option<Artifact>,
    /// 分类构件（natives 与 sources）。
    #[serde(default)]
    pub classifiers: BTreeMap<String, Artifact>,
}

/// 解压规则。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractRule {
    /// 不参与解压的路径前缀。
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// 规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// allow / disallow。
    pub action: RuleAction,
    /// 操作系统条件。
    #[serde(default)]
    pub os: Option<OsRule>,
    /// 特性条件（`is_demo_user` 等）。
    #[serde(default)]
    pub features: Option<BTreeMap<String, bool>>,
}

/// 规则动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    /// 允许。
    Allow,
    /// 禁止。
    Disallow,
}

/// 规则里的操作系统条件。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsRule {
    /// `windows` / `osx` / `linux`。
    #[serde(default)]
    pub name: Option<String>,
    /// 版本正则（极少用）。
    #[serde(default)]
    pub version: Option<String>,
    /// `x86` / `x86_64` / `arm64`。
    #[serde(default)]
    pub arch: Option<String>,
}

/// 规则求值上下文。
///
/// Mojang 用 `osx` / `windows` / `linux` 和 `x86` / `x86_64` / `arm64`；
/// Rust 的 `consts::OS` 给 `macos`，`consts::ARCH` 给 `aarch64`——两边命名不一致，
/// 转换只在这里做一次，别让调用方各自记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleContext {
    /// 归一后的系统名：`windows` / `osx` / `linux`。
    pub os_name: String,
    /// 系统版本（macOS 用 `sw_vers` 才有，通常为 `None`）。
    pub os_version: Option<String>,
    /// 归一后的架构：`x86` / `x86_64` / `arm64`。
    pub os_arch: Option<String>,
    /// 特性开关，未出现的键按 `false` 处理。
    pub features: BTreeMap<String, bool>,
}

impl RuleContext {
    /// 按当前进程所在的系统构造。
    #[must_use]
    pub fn current() -> Self {
        Self {
            os_name: mc_os_name().to_owned(),
            os_version: None,
            os_arch: Some(mc_arch().to_owned()),
            features: BTreeMap::new(),
        }
    }

    /// 设置一个特性开关（如 `has_custom_resolution`）。
    #[must_use]
    pub fn with_feature(mut self, name: impl Into<String>, value: bool) -> Self {
        self.features.insert(name.into(), value);
        self
    }
}

/// 当前系统的 Mojang 命名。
#[must_use]
pub fn mc_os_name() -> &'static str {
    match std::env::consts::OS {
        "macos" => "osx",
        "windows" => "windows",
        other => other,
    }
}

/// 当前架构的 Mojang 命名。
#[must_use]
pub fn mc_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" | "x86" | "arm" | "riscv64" => std::env::consts::ARCH,
        other => other,
    }
}

/// 求一组规则是否放行。
///
/// 语义按 Mojang 的规矩：**空规则表等于放行**；有条目时从「拒绝」开始，
/// 按出现顺序逐条覆盖，最后一条匹配的规则说了算。
#[must_use]
pub fn rules_allow(rules: &[Rule], ctx: &RuleContext) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if !rule_matches(rule, ctx) {
            continue;
        }
        allowed = rule.action == RuleAction::Allow;
    }
    allowed
}

fn rule_matches(rule: &Rule, ctx: &RuleContext) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if !name.eq_ignore_ascii_case(&ctx.os_name) {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if !arch.eq_ignore_ascii_case(ctx.os_arch.as_deref().unwrap_or_default()) {
                return false;
            }
        }
        // `os.version` 是正则（如 `^10\.`），实测只有极少数老版本用到。
        // 这里不做正则匹配：判不了就当匹配，宁可多下一个库，也不要少下导致启动崩。
        if let Some(version) = &os.version {
            if let Some(actual) = &ctx.os_version {
                if !version_matches(version, actual) {
                    return false;
                }
            }
        }
    }
    if let Some(features) = &rule.features {
        for (key, expected) in features {
            let actual = ctx.features.get(key).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
    }
    true
}

/// 极简的版本判据：只认 `^N.` 前缀和完全相等，别的一律放行。
fn version_matches(pattern: &str, actual: &str) -> bool {
    if let Some(prefix) = pattern.strip_prefix('^') {
        let prefix = prefix.trim_end_matches('.');
        return actual == prefix || actual.starts_with(&format!("{prefix}."));
    }
    pattern == actual
}

/// 1.13+ 的参数表。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arguments {
    /// 游戏参数。
    #[serde(default)]
    pub game: Vec<Argument>,
    /// JVM 参数。
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

/// 一个参数项：要么是纯字符串，要么带规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    /// 无条件字符串。
    Plain(String),
    /// 带规则的参数。
    Conditional {
        /// 规则列表。
        rules: Vec<Rule>,
        /// 参数值（可能多个）。
        value: ArgumentValue,
    },
}

/// 参数值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentValue {
    /// 单个参数。
    One(String),
    /// 多个参数。
    Many(Vec<String>),
}

impl ArgumentValue {
    /// 展开成切片。
    #[must_use]
    pub fn as_slice(&self) -> &[String] {
        match self {
            Self::One(s) => std::slice::from_ref(s),
            Self::Many(v) => v,
        }
    }
}

/// 资源索引文件。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetIndex {
    /// 逻辑路径 → 对象。
    #[serde(default)]
    pub objects: BTreeMap<String, AssetObject>,
    /// 是否需要摊平成虚拟目录（legacy 资源包）。
    #[serde(rename = "virtual", default)]
    pub is_virtual: Option<bool>,
    /// 是否映射到 `resources/`。
    #[serde(rename = "map_to_resources", default)]
    pub map_to_resources: Option<bool>,
}

/// 资源对象。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetObject {
    /// SHA-1（同时也是 `objects/<前两位>/<hash>` 的文件名）。
    pub hash: String,
    /// 字节数。
    #[serde(default)]
    pub size: u64,
}

/// maven 坐标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coordinate {
    /// group。
    pub group: String,
    /// artifact。
    pub artifact: String,
    /// version。
    pub version: String,
    /// classifier（`natives-macos` 等）。
    pub classifier: Option<String>,
}

impl Coordinate {
    /// 解析 `group:artifact:version[:classifier]`。
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let parts: Vec<&str> = name.split(':').collect();
        if parts.len() < 3 || parts.len() > 4 {
            return None;
        }
        let classifier = parts.get(3).map(|s| (*s).to_owned());
        Some(Self {
            group: parts[0].to_owned(),
            artifact: parts[1].to_owned(),
            version: parts[2].to_owned(),
            classifier,
        })
    }

    /// `group/artifact/version/artifact-version[-classifier].jar`。
    #[must_use]
    pub fn to_path(&self) -> String {
        let group_path = self.group.replace('.', "/");
        let file = match &self.classifier {
            Some(c) => format!("{}-{}-{c}.jar", self.artifact, self.version),
            None => format!("{}-{}.jar", self.artifact, self.version),
        };
        format!("{group_path}/{}/{}/{}", self.artifact, self.version, file)
    }
}

impl Library {
    /// maven 坐标。
    #[must_use]
    pub fn coordinate(&self) -> Option<Coordinate> {
        Coordinate::parse(&self.name)
    }

    /// 主构件路径（相对 `libraries/`）。
    ///
    /// 优先用 JSON 里的 `downloads.artifact.path`；老版本 JSON 没这个字段，
    /// 退回按 maven 坐标推导。
    #[must_use]
    /// 解析出可下载的构件。
    ///
    /// 两种来源：官方 manifest 的 `downloads.artifact`，以及 Fabric / Quilt
    /// profile JSON 的「maven 坐标 + 仓库根」写法（没有 `downloads` 字段）。
    /// 后者少了这一段，装 Fabric 时 8 个库全部下不来。
    pub fn resolve_artifact(&self) -> Option<Artifact> {
        if let Some(artifact) = self.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            return Some(artifact.clone());
        }
        let path = self.coordinate()?.to_path();
        let base = self
            .url
            .clone()
            .unwrap_or_else(|| DEFAULT_LIBRARY_BASE.to_owned());
        let base = if base.ends_with('/') {
            base
        } else {
            format!("{base}/")
        };
        Some(Artifact {
            path: Some(path.clone()),
            sha1: self.sha1.clone().unwrap_or_default(),
            size: self.size.unwrap_or(0),
            url: format!("{base}{path}"),
        })
    }

    pub fn artifact_path(&self) -> Option<String> {
        if let Some(artifact) = self.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            if let Some(path) = &artifact.path {
                return Some(path.clone());
            }
        }
        self.coordinate().map(|c| c.to_path())
    }

    /// 是否是原生库（需要解压到 `natives/`）。
    #[must_use]
    pub fn is_native(&self) -> bool {
        !self.natives.is_empty()
    }
}

/// 把加载器的版本 JSON 合到原版之上。
///
/// Minecraft 的版本继承是「子覆盖父」：`inheritsFrom` 指父版本，子版本只写差异
/// （Fabric 只写 mainClass + 8 个库，Forge 写自己的库与参数）。启动器和安装器
/// 都必须先摊平成一份完整 JSON，否则 classpath 只有加载器的库、没有游戏本体。
///
/// 库与参数是**追加**而不是覆盖：父在前、子在后，两边都保留。
#[must_use]
pub fn merge_versions(parent: &VersionJson, child: &VersionJson) -> VersionJson {
    let mut libraries = parent.libraries.clone();
    libraries.extend(child.libraries.iter().cloned());

    let arguments = match (parent.arguments.as_ref(), child.arguments.as_ref()) {
        (None, None) => None,
        (Some(p), None) => Some(p.clone()),
        (None, Some(c)) => Some(c.clone()),
        (Some(p), Some(c)) => Some(Arguments {
            game: p.game.iter().chain(c.game.iter()).cloned().collect(),
            jvm: p.jvm.iter().chain(c.jvm.iter()).cloned().collect(),
        }),
    };

    VersionJson {
        id: child.id.clone(),
        version_type: if child.version_type.is_empty() {
            parent.version_type.clone()
        } else {
            child.version_type.clone()
        },
        main_class: if child.main_class.is_empty() {
            parent.main_class.clone()
        } else {
            child.main_class.clone()
        },
        inherits_from: Some(parent.id.clone()),
        asset_index: child
            .asset_index
            .clone()
            .or_else(|| parent.asset_index.clone()),
        assets: child.assets.clone().or_else(|| parent.assets.clone()),
        downloads: if child.downloads.client.is_some() {
            child.downloads.clone()
        } else {
            parent.downloads.clone()
        },
        java_version: child
            .java_version
            .clone()
            .or_else(|| parent.java_version.clone()),
        libraries,
        arguments,
        minecraft_arguments: child
            .minecraft_arguments
            .clone()
            .or_else(|| parent.minecraft_arguments.clone()),
        compliance_level: child.compliance_level.or(parent.compliance_level),
        minimum_launcher_version: child
            .minimum_launcher_version
            .or(parent.minimum_launcher_version),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERSION_1201_SNIPPET: &str = r#"{
        "id": "1.20.1",
        "type": "release",
        "mainClass": "net.minecraft.client.main.Main",
        "assetIndex": {"id": "5", "sha1": "a1b2c3", "size": 100, "totalSize": 200, "url": "https://example.invalid/5.json"},
        "assets": "5",
        "downloads": {"client": {"sha1": "deadbeef", "size": 12345, "url": "https://example.invalid/client.jar"}},
        "javaVersion": {"component": "java-runtime-gamma", "majorVersion": 17},
        "libraries": [
            {
                "name": "org.ow2.asm:asm:9.3",
                "downloads": {"artifact": {"path": "org/ow2/asm/asm/9.3/asm-9.3.jar", "sha1": "aa", "size": 10, "url": "https://example.invalid/asm.jar"}}
            },
            {
                "name": "org.lwjgl:lwjgl:3.3.1",
                "natives": {"osx": "natives-macos", "linux": "natives-linux"},
                "rules": [{"action": "allow", "os": {"name": "osx", "arch": "arm64"}}]
            }
        ],
        "arguments": {
            "game": ["--username", "${auth_player_name}", {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"}],
            "jvm": [{"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]}]
        }
    }"#;

    #[test]
    fn parses_real_version_json_shape() {
        let v: VersionJson = serde_json::from_str(VERSION_1201_SNIPPET).expect("应能解析 1.20.1");
        assert_eq!(v.id, "1.20.1");
        assert_eq!(v.main_class, "net.minecraft.client.main.Main");
        assert_eq!(v.java_version.as_ref().map(|j| j.major_version), Some(17));
        assert_eq!(v.asset_index.as_ref().map(|a| a.id.as_str()), Some("5"));
        assert_eq!(v.libraries.len(), 2);
        assert_eq!(
            v.downloads.client.as_ref().map(|c| c.size),
            Some(12345),
            "客户端 jar 大小必须读出，下载进度要用"
        );
    }

    #[test]
    fn library_paths_fall_back_to_maven_coordinates() {
        let v: VersionJson = serde_json::from_str(VERSION_1201_SNIPPET).expect("解析");
        assert_eq!(
            v.libraries[0].artifact_path().as_deref(),
            Some("org/ow2/asm/asm/9.3/asm-9.3.jar")
        );
        assert_eq!(
            v.libraries[1].artifact_path().as_deref(),
            Some("org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar"),
            "没有 downloads 时必须由 maven 坐标推导"
        );
        assert!(v.libraries[1].is_native());
        assert!(!v.libraries[0].is_native());
    }

    #[test]
    fn maven_coordinate_supports_classifier() {
        let c = Coordinate::parse("org.lwjgl:lwjgl:3.3.1:natives-macos").expect("坐标");
        assert_eq!(
            c.to_path(),
            "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-macos.jar"
        );
        assert!(Coordinate::parse("bad").is_none());
        assert!(Coordinate::parse("a:b").is_none());
    }

    #[test]
    fn arguments_support_plain_and_conditional_forms() {
        let v: VersionJson = serde_json::from_str(VERSION_1201_SNIPPET).expect("解析");
        let args = v.arguments.expect("现代版本应有 arguments");
        assert_eq!(args.game.len(), 3);
        match &args.game[2] {
            Argument::Conditional { rules, value } => {
                assert_eq!(rules[0].action, RuleAction::Allow);
                assert_eq!(value.as_slice(), ["--demo"]);
            }
            Argument::Plain(s) => panic!("应为条件参数，实际是纯字符串 {s}"),
        }
        assert!(matches!(args.jvm[0], Argument::Conditional { .. }));
    }

    #[test]
    fn asset_index_parses_legacy_flags() {
        let raw = r#"{"objects":{"minecraft/sounds/note.ogg":{"hash":"0123456789abcdef0123456789abcdef01234567","size":42}},"virtual":true}"#;
        let idx: AssetIndex = serde_json::from_str(raw).expect("解析");
        assert_eq!(idx.is_virtual, Some(true));
        assert_eq!(idx.objects.len(), 1);
        assert_eq!(
            idx.objects["minecraft/sounds/note.ogg"].size, 42,
            "虚拟索引也要保留 size"
        );
    }

    #[test]
    fn empty_rules_allow_everything() {
        let ctx = RuleContext::current();
        assert!(rules_allow(&[], &ctx));
    }

    #[test]
    fn os_rule_filters_other_platforms() {
        let json = r#"[
            {"action":"allow","os":{"name":"osx"}},
            {"action":"disallow","os":{"name":"windows"}}
        ]"#;
        let rules: Vec<Rule> = serde_json::from_str(json).expect("解析");
        let mac = RuleContext {
            os_name: "osx".to_owned(),
            ..RuleContext::current()
        };
        let win = RuleContext {
            os_name: "windows".to_owned(),
            ..RuleContext::current()
        };
        assert!(rules_allow(&rules, &mac), "macOS 应放行");
        assert!(!rules_allow(&rules, &win), "Windows 应拒绝");
    }

    #[test]
    fn later_rule_overrides_earlier_one() {
        let json = r#"[
            {"action":"allow"},
            {"action":"disallow","os":{"name":"linux"}}
        ]"#;
        let rules: Vec<Rule> = serde_json::from_str(json).expect("解析");
        let linux = RuleContext {
            os_name: "linux".to_owned(),
            ..RuleContext::current()
        };
        assert!(!rules_allow(&rules, &linux), "后一条 disallow 必须生效");
    }

    #[test]
    fn feature_rules_default_to_false() {
        let json = r#"[{"action":"allow","features":{"is_demo_user":true}}]"#;
        let rules: Vec<Rule> = serde_json::from_str(json).expect("解析");
        let ctx = RuleContext::current();
        assert!(!rules_allow(&rules, &ctx), "没开 demo 就不该放行");
        assert!(rules_allow(&rules, &ctx.with_feature("is_demo_user", true)));
    }

    #[test]
    fn arch_rule_matches_arm64() {
        let json = r#"[{"action":"allow","os":{"arch":"arm64"}}]"#;
        let rules: Vec<Rule> = serde_json::from_str(json).expect("解析");
        let arm = RuleContext {
            os_arch: Some("arm64".to_owned()),
            ..RuleContext::current()
        };
        let x86 = RuleContext {
            os_arch: Some("x86_64".to_owned()),
            ..RuleContext::current()
        };
        assert!(rules_allow(&rules, &arm));
        assert!(!rules_allow(&rules, &x86));
    }

    #[test]
    fn resolves_maven_style_library_from_fabric_profile() {
        // Fabric 的 profile JSON 就长这样：没有 `downloads`，只有 name + url + 摘要。
        let library: Library = serde_json::from_str(
            r#"{
                "name": "org.ow2.asm:asm:9.6",
                "url": "https://maven.fabricmc.net/",
                "sha1": "aa205cf0a06dbd8e04ece91c0b37c3f5d567546a",
                "size": 123598
            }"#,
        )
        .expect("解析");
        let artifact = library.resolve_artifact().expect("构件");
        assert_eq!(
            artifact.path.as_deref(),
            Some("org/ow2/asm/asm/9.6/asm-9.6.jar")
        );
        assert_eq!(
            artifact.url,
            "https://maven.fabricmc.net/org/ow2/asm/asm/9.6/asm-9.6.jar"
        );
        assert_eq!(artifact.size, 123598);
        assert_eq!(artifact.sha1, "aa205cf0a06dbd8e04ece91c0b37c3f5d567546a");
    }

    #[test]
    fn resolves_maven_style_library_without_url_uses_official_base() {
        let library: Library =
            serde_json::from_str(r#"{"name": "com.example:demo:1.0"}"#).expect("解析");
        let artifact = library.resolve_artifact().expect("构件");
        assert_eq!(
            artifact.url,
            "https://libraries.minecraft.net/com/example/demo/1.0/demo-1.0.jar"
        );
    }

    #[test]
    fn merge_versions_keeps_parent_libraries_and_child_main_class() {
        let parent: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "assetIndex": {"id": "5", "sha1": "", "size": 0, "totalSize": 0, "url": "u"},
                "javaVersion": {"component": "java-runtime-gamma", "majorVersion": 17},
                "libraries": [
                    {"name": "com.a:one:1.0", "downloads": {"artifact": {"path": "com/a/one/1.0/one-1.0.jar", "sha1": "aa", "size": 1, "url": "https://x/one.jar"}}},
                    {"name": "com.a:two:1.0", "downloads": {"artifact": {"path": "com/a/two/1.0/two-1.0.jar", "sha1": "bb", "size": 1, "url": "https://x/two.jar"}}}
                ],
                "arguments": {"game": ["--username", "${auth_player_name}"], "jvm": ["-cp", "${classpath}"]}
            }"#,
        )
        .expect("父");
        let child: VersionJson = serde_json::from_str(
            r#"{
                "id": "fabric-loader-0.15.11-1.20.1",
                "inheritsFrom": "1.20.1",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries": [
                    {"name": "net.fabricmc:fabric-loader:0.15.11", "url": "https://maven.fabricmc.net/", "sha1": "cc", "size": 2}
                ],
                "arguments": {"game": [], "jvm": []}
            }"#,
        )
        .expect("子");

        let merged = merge_versions(&parent, &child);
        assert_eq!(merged.id, "fabric-loader-0.15.11-1.20.1");
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(merged.inherits_from.as_deref(), Some("1.20.1"));
        assert_eq!(merged.libraries.len(), 3, "父的两个库不能丢");
        assert_eq!(
            merged.libraries[2].name,
            "net.fabricmc:fabric-loader:0.15.11"
        );
        assert_eq!(
            merged.asset_index.as_ref().map(|a| a.id.as_str()),
            Some("5"),
            "资源索引来自父版本"
        );
        assert_eq!(
            merged.java_version.as_ref().map(|j| j.major_version),
            Some(17)
        );
        let game = merged
            .arguments
            .as_ref()
            .map(|a| a.game.len())
            .unwrap_or_default();
        assert_eq!(game, 2, "父的 2 条 game 参数要保住");
    }

    #[test]
    fn merge_versions_child_type_wins_when_present() {
        let parent: VersionJson =
            serde_json::from_str(r#"{"id": "1.20.1", "type": "release"}"#).expect("父");
        let child: VersionJson =
            serde_json::from_str(r#"{"id": "x", "type": "modified"}"#).expect("子");
        assert_eq!(merge_versions(&parent, &child).version_type, "modified");
        let blank_child: VersionJson = serde_json::from_str(r#"{"id": "y"}"#).expect("子");
        assert_eq!(
            merge_versions(&parent, &blank_child).version_type,
            "release"
        );
    }

    #[test]
    fn merge_versions_is_not_idempotent_by_itself() {
        // 摊平过的 JSON 再合一次会让 game 参数翻倍——启动层靠 `already_merged`
        // 挡住，这个测试把这个前提钉住，别哪天有人把去重逻辑塞进 merge。
        let parent: VersionJson = serde_json::from_str(
            r#"{"id": "1.20.1", "mainClass": "a.Main", "arguments": {"game": ["--gameDir", "g"], "jvm": []}}"#,
        )
        .expect("父");
        let child: VersionJson = serde_json::from_str(
            r#"{"id": "x-forge-1", "arguments": {"game": ["--launchTarget", "forgeclient"], "jvm": []}}"#,
        )
        .expect("子");
        let once = merge_versions(&parent, &child);
        let twice = merge_versions(&parent, &once);
        assert_eq!(once.arguments.as_ref().unwrap().game.len(), 4);
        assert_eq!(
            twice.arguments.as_ref().unwrap().game.len(),
            6,
            "二次合并会重复父参数，调用方必须先判 already_merged"
        );
    }
}

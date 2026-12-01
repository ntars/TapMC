//! 模组元数据解析、依赖检查与冲突检测。
//!
//! 三种元数据格式，覆盖全部主流加载器：
//!
//!| 文件 | 谁在用 |
//!| --- | --- |
//!| `META-INF/mods.toml` / `META-INF/neoforge.mods.toml` | Forge 1.13+ / NeoForge |
//!| `fabric.mod.json` | Fabric / Quilt / Legacy Fabric |
//!| `mcmod.info` | Forge 1.12.2 及以前 |
//!
//! 三条设计约束：
//! 1. **解析失败不能拖垮整批扫描**：真实 modpack 里总有作者的 jar 元数据写错，
//!    `scan_dir` 对单个文件失败只 warn，不中断。
//! 2. **一个 jar 可以声明多个模组**（`mods.toml` 的 `[[mods]]` 是多值），
//!    全部返回，`id` 以第一个为准。
//! 3. 手册 T-26 的裁决：**检测到冲突只给建议，绝不自动禁用**。本 crate 只产出
//!    `Conflict` 列表，动不动文件由 UI 决定。

#![forbid(unsafe_code)]

mod conflict;
mod fabric_json;
mod install;
mod manage;
mod mcmod_info;
mod mods_toml;
mod quilt_json;
mod scan;
mod source;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tapmc_core::LoaderKind;
use thiserror::Error;

pub use conflict::{analyze, Conflict, ConflictReason, DependencyReport, MissingDep};
pub use install::{
    install_from_modrinth, install_local, loader_filter, ContentKind, InstallContentError,
    InstalledContent,
};
pub use manage::{
    check_updates, list as list_mods, remove as remove_mod, set_enabled as set_mod_enabled,
    sha1_of, ManageError, ModEntry, ModListing, UpdateInfo,
};
pub use scan::{
    disabled_path, enabled_path, is_disabled, scan_dir, scan_files, ScanFailure, ScanReport,
};
pub use source::{
    modrinth_loader, CurseForge, FileVersion, Modrinth, SearchHit, SourceError, SourceFile,
    SourceVersion,
};

/// 元数据来自哪种文件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModFormat {
    /// `META-INF/mods.toml`（Forge 1.13+）。
    ModsToml,
    /// `META-INF/neoforge.mods.toml`（NeoForge 1.20.2+）。
    NeoForgeToml,
    /// `fabric.mod.json`。
    FabricJson,
    /// `quilt.mod.json`（Quilt 原生；只有它、没有 `fabric.mod.json` 的 jar 不少）。
    QuiltJson,
    /// `mcmod.info`（Forge 1.12.2 及以前）。
    McModInfo,
}

impl ModFormat {
    /// 人话名字。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::ModsToml => "mods.toml",
            Self::NeoForgeToml => "neoforge.mods.toml",
            Self::FabricJson => "fabric.mod.json",
            Self::QuiltJson => "quilt.mod.json",
            Self::McModInfo => "mcmod.info",
        }
    }
}

/// 依赖关系类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModDepKind {
    /// 必需前置，缺了加载器会拒绝启动。
    Required,
    /// 可选依赖，缺了只是少功能。
    Optional,
    /// 不兼容声明。
    Incompatible,
    /// 内嵌（Jar-in-Jar），已随本 jar 一起分发。
    Embedded,
}

impl ModDepKind {
    /// 人话名字。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Required => "必需",
            Self::Optional => "可选",
            Self::Incompatible => "不兼容",
            Self::Embedded => "内嵌",
        }
    }
}

/// 一条依赖声明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModDep {
    /// 被依赖的模组 id（Fabric 里是 `fabric-api`/`minecraft`/`fabricloader` 这类）。
    pub id: String,
    /// 关系类型。
    pub kind: ModDepKind,
    /// 版本范围原文，例如 `[1.20.1,1.21)` 或 `>=0.15`。`None` 表示任意版本。
    pub version_range: Option<String>,
    /// 作者写的说明（`mods.toml` 的 `reason`）。
    pub reason: Option<String>,
}

/// 一个模组文件解析出来的全部信息。
///
/// 一个 jar 里可能有多个 `[[mods]]` 条目（聚合包），`mods` 保留全部，
/// 顶层便捷字段取第一个。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModFile {
    /// jar 路径。
    pub path: PathBuf,
    /// 模组 id（`mods.toml` 的 `modId`、Fabric 的 `id`、`mcmod.info` 的 `modid`）。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 版本号原文。
    pub version: String,
    /// 元数据里声明的加载器。
    pub loader: LoaderKind,
    /// 支持的游戏版本（Fabric/Forge 新式可能为空——它们写在依赖的 `minecraft` 里）。
    pub game_versions: Vec<String>,
    /// 依赖声明。
    pub dependencies: Vec<ModDep>,
    /// 元数据来源。
    pub format: ModFormat,
    /// 这个 jar 里的全部模组 id（聚合包会多于一个）。
    pub all_ids: Vec<String>,
    /// 元数据是否来自外层 jar 里嵌套的 jar（`META-INF/jarjar/` 或 `META-INF/jars/`）。
    ///
    /// Forge 的 `-all.jar`（如 `kotlinforforge-all.jar`）外层根本没有 `mods.toml`，
    /// 真正的模组声明在嵌套 jar 里；加载器认它，我们也要认。
    pub nested: bool,
    /// 这个 jar 内嵌（Jar-in-Jar）的模组 id。
    ///
    /// Forge 的 JarJar 与 Fabric 的 JIJ 都允许把前置塞进 `META-INF/jarjar/`
    /// 或 `META-INF/jars/`，加载器会把它们当成已安装——`journeymap` 就是这样
    /// 带着 `common-networking` 的。依赖检查必须同样算作「已提供」，否则会
    /// 报出假缺失，用户照提示去装反而装出重复 id。
    pub embedded: Vec<String>,
}

impl ModFile {
    /// 文件名，用于日志与 UI。
    #[must_use]
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }

    /// 是否对指定游戏版本可用。没有版本声明时按「可用」处理——
    /// 宁可让用户自己发现不兼容，也不要在元数据缺失时挡住安装。
    #[must_use]
    pub fn supports(&self, game_version: &str) -> bool {
        if self.game_versions.is_empty() {
            return true;
        }
        self.game_versions.iter().any(|v| v == game_version)
    }
}

/// 解析错误。
#[derive(Debug, Error)]
pub enum ModError {
    /// 读文件失败。
    #[error("读取 {path} 失败：{source}")]
    Io {
        /// 路径。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
    /// zip 结构损坏。
    #[error("{path} 不是有效的 jar：{source}")]
    Zip {
        /// 路径。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: zip::result::ZipError,
    },
    /// TOML 语法错误。
    #[error("{path} 的 {what} 解析失败：{message}")]
    Toml {
        /// 路径。
        path: PathBuf,
        /// 哪个条目。
        what: &'static str,
        /// 解析器消息。
        message: String,
    },
    /// JSON 语法错误。
    #[error("{path} 的 {what} 解析失败：{source}")]
    Json {
        /// 路径。
        path: PathBuf,
        /// 哪个条目。
        what: &'static str,
        /// 底层错误。
        #[source]
        source: serde_json::Error,
    },
    /// 一个元数据文件都没有。
    #[error(
        "{path} 里没有可识别的模组元数据（mods.toml / fabric.mod.json / quilt.mod.json / mcmod.info）"
    )]
    NoMetadata {
        /// 路径。
        path: PathBuf,
    },
    /// 元数据在，但关键字段缺失。
    #[error("{path} 的 {what} 缺少必要字段 `{field}`")]
    MissingField {
        /// 路径。
        path: PathBuf,
        /// 哪个条目。
        what: &'static str,
        /// 字段名。
        field: &'static str,
    },
}

/// 读一个 jar，解析出模组信息。
pub fn read_mod(path: &Path) -> Result<ModFile, ModError> {
    let file = std::fs::File::open(path).map_err(|source| ModError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|source| ModError::Zip {
        path: path.to_path_buf(),
        source,
    })?;
    parse_archive(path, &mut archive, true)
}

/// 在已打开的 zip 里找元数据；`allow_nested` 为真时继续往下钻一层嵌套 jar。
fn parse_archive<R: std::io::Read + std::io::Seek>(
    path: &Path,
    archive: &mut zip::ZipArchive<R>,
    allow_nested: bool,
) -> Result<ModFile, ModError> {
    // 顺序有讲究，判据是「谁更需要这份文件」：
    // 1. `fabric.mod.json` 排最前——Fabric 没有它就不加载，所以有它的 jar
    //    一定是 Fabric 可加载的；多加载器包里它信息也最全
    //    （`yet_another_config_lib_v3` 的 fabric 包同时带 toml，按 toml 读会把
    //    Fabric 包标成 NeoForge）。
    // 2. `quilt.mod.json` 紧随其后：Quilt 原生模组常有它、没有 fabric 那份。
    // 3. `mods.toml` 在 `neoforge.mods.toml` 之前：NeoForge 两种都读、Forge 只读
    //    `mods.toml`，同时给两份的 jar（YACL 这种）标成 Forge 兼容面更大；
    //    NeoForge 专属 jar 只有 neoforge 那份，照样能认出来。
    // 4. `mcmod.info` 是 1.12.2 及以前的老格式，最后兜底。
    for (entry, format) in [
        ("fabric.mod.json", ModFormat::FabricJson),
        ("quilt.mod.json", ModFormat::QuiltJson),
        ("META-INF/mods.toml", ModFormat::ModsToml),
        ("META-INF/neoforge.mods.toml", ModFormat::NeoForgeToml),
        ("mcmod.info", ModFormat::McModInfo),
    ] {
        let Some(text) = read_entry(archive, path, entry)? else {
            continue;
        };
        let mut parsed = match format {
            ModFormat::ModsToml => mods_toml::parse(path, &text, LoaderKind::Forge, format)?,
            ModFormat::NeoForgeToml => mods_toml::parse(path, &text, LoaderKind::NeoForge, format)?,
            ModFormat::FabricJson => fabric_json::parse(path, &text, format)?,
            ModFormat::QuiltJson => quilt_json::parse(path, &text, format)?,
            ModFormat::McModInfo => mcmod_info::parse(path, &text, format)?,
        };
        parsed.path = path.to_path_buf();
        parsed.embedded = embedded_ids(path, archive)?;
        return Ok(parsed);
    }

    if allow_nested {
        if let Some(parsed) = parse_nested(path, archive)? {
            return Ok(parsed);
        }
    }

    Err(ModError::NoMetadata {
        path: path.to_path_buf(),
    })
}

/// 读一个 zip 条目成字符串；条目不存在返回 `Ok(None)`。
fn read_entry<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    path: &Path,
    entry: &str,
) -> Result<Option<String>, ModError> {
    let Ok(mut handle) = archive.by_name(entry) else {
        return Ok(None);
    };
    let mut text = String::new();
    use std::io::Read;
    handle
        .read_to_string(&mut text)
        .map_err(|source| ModError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(Some(text))
}

/// 钻一层嵌套 jar：Forge 的 `META-INF/jarjar/`、Fabric/Quilt 的 `META-INF/jars/`。
///
/// 只钻一层，并且只认第一个解析得出来的——嵌套里再套嵌套属于加载器自己的事，
/// 我们在依赖图里只需要知道「这个外层 jar 提供了哪些模组 id」。
fn parse_nested<R: std::io::Read + std::io::Seek>(
    path: &Path,
    archive: &mut zip::ZipArchive<R>,
) -> Result<Option<ModFile>, ModError> {
    let mut candidates: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            let entry = archive.by_index(index).ok()?;
            let name = entry.name().to_owned();
            let nested = name.starts_with("META-INF/jarjar/") || name.starts_with("META-INF/jars/");
            (nested && name.ends_with(".jar")).then_some(name)
        })
        .collect();
    candidates.sort();

    for name in candidates {
        let Some(bytes) = read_entry_bytes(archive, path, &name)? else {
            continue;
        };
        let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else {
            continue;
        };
        if let Ok(mut parsed) = parse_archive(path, &mut inner, false) {
            parsed.path = path.to_path_buf();
            parsed.nested = true;
            tracing::debug!(
                outer = %path.display(),
                inner = %name,
                id = %parsed.id,
                "元数据来自嵌套 jar"
            );
            return Ok(Some(parsed));
        }
    }
    Ok(None)
}

/// 收集 `META-INF/jarjar/`、`META-INF/jars/` 里所有嵌套 jar 的模组 id。
///
/// 与 `parse_nested` 的区别：那个是「外层没有元数据时的兜底」，只取第一个；
/// 这个是「外层有元数据时，把内嵌的都登记下来当已安装」。
fn embedded_ids<R: std::io::Read + std::io::Seek>(
    path: &Path,
    archive: &mut zip::ZipArchive<R>,
) -> Result<Vec<String>, ModError> {
    let mut candidates: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            let entry = archive.by_index(index).ok()?;
            let name = entry.name().to_owned();
            let nested = name.starts_with("META-INF/jarjar/") || name.starts_with("META-INF/jars/");
            (nested && name.ends_with(".jar")).then_some(name)
        })
        .collect();
    candidates.sort();

    let mut ids = Vec::new();
    for name in candidates {
        let Some(bytes) = read_entry_bytes(archive, path, &name)? else {
            continue;
        };
        let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else {
            continue;
        };
        if let Ok(parsed) = parse_archive(path, &mut inner, false) {
            ids.extend(parsed.all_ids.iter().cloned());
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn read_entry_bytes<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    path: &Path,
    entry: &str,
) -> Result<Option<Vec<u8>>, ModError> {
    let Ok(mut handle) = archive.by_name(entry) else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    use std::io::Read;
    handle
        .read_to_end(&mut bytes)
        .map_err(|source| ModError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(Some(bytes))
}

/// 从版本范围字符串里判断某个版本是否满足。
///
/// 只支持 Minecraft 生态实际在用的四种写法，够用且不会猜错：
/// `*` / 空（任意）、`>=x` / `>x` / `<=x` / `<x` / `=x`、`[a,b)` 这类 Maven 区间、
/// 以及裸版本号（等价 `=x`）。
///
/// 比较用「按点分段数值比较」，`1.20.1` 与 `1.20` 能正确排序；
/// 带后缀的（`0.15.11+build.1`）只比前面的数字段。
#[must_use]
pub fn version_matches(range: &str, version: &str) -> bool {
    let range = range.trim();
    if range.is_empty() || range == "*" {
        return true;
    }
    if let Some(rest) = range.strip_prefix(">=") {
        return compare(version, rest.trim()) != std::cmp::Ordering::Less;
    }
    if let Some(rest) = range.strip_prefix('>') {
        return compare(version, rest.trim()) == std::cmp::Ordering::Greater;
    }
    if let Some(rest) = range.strip_prefix("<=") {
        return compare(version, rest.trim()) != std::cmp::Ordering::Greater;
    }
    if let Some(rest) = range.strip_prefix('<') {
        return compare(version, rest.trim()) == std::cmp::Ordering::Less;
    }
    if let Some(rest) = range.strip_prefix('=') {
        return compare(version, rest.trim()) == std::cmp::Ordering::Equal;
    }
    // Maven 区间：`[1.20,1.21)`、`(1.20,]`。方括号含端点，圆括号不含。
    if (range.starts_with('[') || range.starts_with('(')) && range.ends_with(']')
        || range.ends_with(')')
    {
        let lower_inclusive = range.starts_with('[');
        let upper_inclusive = range.ends_with(']');
        let inner = &range[1..range.len() - 1];
        let (lower, upper) = inner.split_once(',').unwrap_or((inner, ""));
        let lower = lower.trim();
        let upper = upper.trim();
        if !lower.is_empty() {
            let ord = compare(version, lower);
            if ord == std::cmp::Ordering::Less
                || (ord == std::cmp::Ordering::Equal && !lower_inclusive)
            {
                return false;
            }
        }
        if !upper.is_empty() {
            let ord = compare(version, upper);
            if ord == std::cmp::Ordering::Greater
                || (ord == std::cmp::Ordering::Equal && !upper_inclusive)
            {
                return false;
            }
        }
        return true;
    }
    compare(version, range) == std::cmp::Ordering::Equal
}

/// 按点分段比较两个版本号。
///
/// 非数字段（`+build.1`、`-beta`）只参与「有/无」判断，不参与数值比较：
/// `0.15.11+build.1` 与 `0.15.11` 视为相等，避免用户被构建号挡住。
#[must_use]
pub fn compare(left: &str, right: &str) -> std::cmp::Ordering {
    let split = |v: &str| -> Vec<u64> {
        v.split(['.', '-', '+'])
            .map_while(|part| part.parse::<u64>().ok())
            .collect()
    };
    let a = split(left);
    let b = split(right);
    for index in 0..a.len().max(b.len()) {
        let x = a.get(index).copied().unwrap_or(0);
        let y = b.get(index).copied().unwrap_or(0);
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_ranges_cover_minecraft_ecosystem_syntax() {
        assert!(version_matches("*", "1.20.1"));
        assert!(version_matches("", "1.20.1"));
        assert!(version_matches(">=1.20", "1.20.1"));
        assert!(!version_matches(">=1.21", "1.20.1"));
        assert!(version_matches("<1.21", "1.20.1"));
        assert!(!version_matches("<1.20.1", "1.20.1"));
        assert!(version_matches("[1.20,1.21)", "1.20.1"));
        assert!(!version_matches("[1.20,1.21)", "1.21"));
        assert!(version_matches("[1.20.1]", "1.20.1"));
        assert!(!version_matches("(1.20.1]", "1.20.1"));
        assert!(version_matches("1.20.1", "1.20.1"));
        assert!(version_matches(">=0.15", "0.15.11+build.1"));
    }

    #[test]
    fn version_compare_treats_missing_segments_as_zero() {
        assert_eq!(compare("1.20", "1.20.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare("1.20.1", "1.20"), std::cmp::Ordering::Greater);
        assert_eq!(compare("1.9", "1.10"), std::cmp::Ordering::Less);
    }

    #[test]
    fn mod_dep_kind_labels_are_chinese() {
        assert_eq!(ModDepKind::Required.label(), "必需");
        assert_eq!(ModDepKind::Incompatible.label(), "不兼容");
    }

    use std::io::Write;

    /// 造一个临时 jar：`entries` 是 (路径, 内容)。
    fn make_jar(tag: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tapmc-mods-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建目录");
        let path = dir.join(format!("{tag}.jar"));
        let file = std::fs::File::create(&path).expect("建 jar");
        let mut zip = zip::ZipWriter::new(file);
        for (name, body) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("写条目");
            zip.write_all(body).expect("写内容");
        }
        zip.finish().expect("收尾");
        path
    }

    const QUILT: &str = r#"{
        "schema_version": 1,
        "quilt_loader": {
            "group": "dev.lost",
            "id": "dynamic_fps",
            "version": "3.11.4+1.20.0",
            "metadata": { "name": "Dynamic FPS" },
            "depends": [
                { "id": "quilt_loader", "versions": ">=0.19.0" },
                { "id": "minecraft", "versions": ">=1.20" },
                { "any": [{ "id": "a" }, { "id": "b" }] }
            ],
            "breaks": [ { "id": "sodium", "versions": "<0.5.0" } ],
            "provides": [ "dynfps" ]
        }
    }"#;

    #[test]
    fn parses_quilt_native_metadata() {
        let path = make_jar("quilt", &[("quilt.mod.json", QUILT.as_bytes())]);
        let parsed = read_mod(&path).expect("quilt 模组要能解析");
        assert_eq!(parsed.id, "dynamic_fps");
        assert_eq!(parsed.name, "Dynamic FPS");
        assert_eq!(parsed.loader, LoaderKind::Quilt);
        assert_eq!(parsed.format, ModFormat::QuiltJson);
        assert!(!parsed.nested);
        // `any` 组折不成单一 id，跳过；其余三条按语义归类。
        assert!(parsed.dependencies.iter().any(|d| d.id == "quilt_loader"
            && d.kind == ModDepKind::Required
            && d.version_range.as_deref() == Some(">=0.19.0")));
        assert!(parsed
            .dependencies
            .iter()
            .any(|d| d.id == "sodium" && d.kind == ModDepKind::Incompatible));
        assert!(!parsed.dependencies.iter().any(|d| d.id == "a"));
        assert!(parsed.all_ids.contains(&"dynfps".to_owned()));
    }

    const NESTED_TOML: &str = r#"
modLoader="javafml"
loaderVersion="[47,)"
license="LGPL-2.1"
[[mods]]
modId="kffmod"
version="4.12.0"
displayName="Kotlin For Forge"
[[dependencies.kffmod]]
    modId="forge"
    mandatory=true
    versionRange="[47,)"
    ordering="NONE"
    side="BOTH"
"#;

    #[test]
    fn reads_metadata_from_nested_jar() {
        // Forge 的 `-all.jar`：外层只有 jarjar 嵌套，没有 mods.toml。
        let inner = make_jar(
            "kff-inner",
            &[("META-INF/mods.toml", NESTED_TOML.as_bytes())],
        );
        let inner_bytes = std::fs::read(&inner).expect("读内层");
        let outer = make_jar(
            "kff-outer",
            &[
                ("META-INF/jarjar/kffmod-4.12.0.jar", inner_bytes.as_slice()),
                ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n"),
            ],
        );
        let parsed = read_mod(&outer).expect("嵌套 jar 里的元数据要能认出来");
        assert_eq!(parsed.id, "kffmod");
        assert!(parsed.nested, "要标出元数据来自嵌套 jar");
        assert_eq!(parsed.path, outer);
    }

    #[test]
    fn jar_without_any_metadata_is_rejected() {
        // Essential / Bukkit 插件这类「容器 jar」：没有元数据，就该失败。
        let path = make_jar(
            "container",
            &[
                ("essential_container_marker.txt", b""),
                ("plugin.yml", b"name: veinminer"),
            ],
        );
        let err = read_mod(&path).expect_err("没有元数据必须报错");
        assert!(matches!(err, ModError::NoMetadata { .. }), "实际：{err}");
    }
}

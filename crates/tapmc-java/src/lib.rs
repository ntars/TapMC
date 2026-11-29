//! Java 运行时探测、下载与匹配。
//!
//! 三件事：**找到**本机已装的 JDK、**下载**缺的那一版、**选**出与版本 JSON 相符的那一个。
//!
//! R-TAP-08：需要哪个 major 必须来自版本 JSON 的 `javaVersion.majorVersion`。
//! 下面的 `FALLBACK_MAJOR_TABLE` 只在 JSON 缺字段时兜底（1.16.5 及以下 → 8，
//! 1.17–1.20.4 → 17，1.20.5+ → 21），它的存在是为了老版本 JSON，不是为了替代 JSON。

#![forbid(unsafe_code)]

mod adoptium;
mod scanner;

pub use adoptium::{api_url, parse_release_list, AdoptiumRelease, ADOPTIUM_API};
pub use scanner::{java_bin_name, JavaScanner};

use std::fmt;
use std::path::{Path, PathBuf};

use tapmc_meta::VersionJson;
use thiserror::Error;

/// 一个可用的 Java 运行时。
///
/// `path` 是 **JAVA_HOME 语义的目录**（含 `bin/`），不是 `bin/java` 本身；
/// 启动器要拼 `-Djava.home` 和 classpath 时用的是目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRuntime {
    pub path: PathBuf,
    pub major: u32,
    pub vendor: String,
    pub arch: Arch,
}

impl JavaRuntime {
    /// 可执行文件路径（`<home>/bin/java`，Windows 带 `.exe`）。
    #[must_use]
    pub fn bin(&self) -> PathBuf {
        self.path.join("bin").join(java_bin_name())
    }

    /// `temurin-21-aarch64` 这样的短标签，用于日志与目录名。
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}-{}-{}", self.vendor, self.major, self.arch.as_str())
    }

    /// 是否是 TapMC 自己下载的（装在 `<root>/java/` 下）。
    ///
    /// 卸载/重装时只动自己下的，不碰用户系统里的 JDK。
    #[must_use]
    pub fn is_managed(&self, java_root: &Path) -> bool {
        // 两边都解符号链接再比：macOS 的 `/tmp` 实际是 `/private/tmp`，
        // 直接 starts_with 会把自家装的 JDK 判成“系统的”。
        canonical_or_self(&self.path).starts_with(canonical_or_self(java_root))
    }
}

impl fmt::Display for JavaRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.label(), self.path.display())
    }
}

/// CPU 架构。用自己一套而不是 `std::env::consts::ARCH` 的字符串，
/// 因为 Adoptium 的命名（`x64` / `aarch64`）和 Rust 的（`x86_64` / `aarch64`）不一致。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Arch {
    Aarch64,
    X86_64,
    X86,
    Other(String),
}

impl Arch {
    /// 解析 `os.arch` 或用户输入。
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "aarch64" | "arm64" | "armv8" | "arm64e" => Self::Aarch64,
            "x86_64" | "amd64" | "x64" => Self::X86_64,
            "x86" | "i386" | "i486" | "i586" | "i686" | "x32" => Self::X86,
            other => Self::Other(other.to_owned()),
        }
    }

    /// 本机架构。
    #[must_use]
    pub fn current() -> Self {
        Self::parse(std::env::consts::ARCH)
    }

    /// Rust 侧写法（`aarch64` / `x86_64`），用于目录名与日志。
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Aarch64 => "aarch64",
            Self::X86_64 => "x86_64",
            Self::X86 => "x86",
            Self::Other(s) => s,
        }
    }

    /// Adoptium API 的 `architecture` 参数取值。
    #[must_use]
    pub fn adoptium_name(&self) -> &str {
        match self {
            Self::Aarch64 => "aarch64",
            Self::X86_64 => "x64",
            Self::X86 => "x86",
            Self::Other(s) => s,
        }
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Java 侧错误。
#[derive(Debug, Error)]
pub enum JavaError {
    #[error("Adoptium 没有适用于 {major} / {os} / {arch} 的 JDK 包")]
    NoRelease {
        major: u32,
        os: &'static str,
        arch: String,
    },
    #[error("请求 {url} 失败：{source}")]
    Http {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("{url} 返回 HTTP {status}")]
    Status { url: String, status: u16 },
    #[error("解析 {what} 失败：{source}")]
    Json {
        what: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("文件操作失败 {path}：{source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("解压 {path} 失败：{reason}")]
    Unpack { path: PathBuf, reason: String },
    #[error("下载失败：{0}")]
    Download(#[from] tapmc_download::DownloadError),
    #[error("摘要格式错误：{0}")]
    Hash(#[from] tapmc_download::HashError),
    #[error("解压后没找到 bin/java（{path}）")]
    NoBinary { path: PathBuf },
    #[error("装好的 Java 版本不符：期望 {expected}，实际 {actual}（{path}）")]
    MajorMismatch {
        expected: u32,
        actual: u32,
        path: PathBuf,
    },
}

/// 版本 JSON 要求的 Java 大版本。**以 JSON 为准**（R-TAP-08）。
#[must_use]
pub fn required_major(version_json: &VersionJson) -> u32 {
    if let Some(java) = &version_json.java_version {
        if java.major_version > 0 {
            return java.major_version;
        }
    }
    infer_major_from_id(&version_json.id)
}

/// 兜底推断：仅在版本 JSON 缺 `javaVersion`（1.12 及更早的清单）时使用。
///
/// 规则来自 §6.7 与实测：1.16.5 及以下用 8，1.17–1.20.4 用 17，1.20.5 起用 21。
/// 写成表而不是数组，是因为区间边界是“人类约定”，数组表达不了 20.5 这种半级。
#[must_use]
pub fn infer_major_from_id(id: &str) -> u32 {
    if let Some(rest) = id.strip_prefix("1.") {
        let mut parts = rest.split('.');
        let minor: u32 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        let patch: u32 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        return match minor {
            0..=16 => 8,
            17..=19 => 17,
            20 if patch < 5 => 17,
            20 => 21,
            _ => 21,
        };
    }

    // 快照：`23w31a`、`24w14a`、`1.21-pre1` 之类。取前两位年份粗判。
    let year: u32 = id
        .chars()
        .take(2)
        .collect::<String>()
        .parse()
        .unwrap_or_default();
    match year {
        0..=20 => 8,
        21..=22 => 17,
        _ => 21,
    }
}

/// 从一组运行时里挑一个满足 `major` 的。
///
/// 同 major 时优先 Temurin（开放、可再分发、跨平台包最全），其次 OpenJDK，最后其他。
/// 找不到就返回 `None`——调用方据此提示用户下载，而不是拿个错版本硬跑。
#[must_use]
pub fn pick(runtimes: &[JavaRuntime], major: u32) -> Option<&JavaRuntime> {
    runtimes
        .iter()
        .filter(|r| r.major == major)
        .min_by_key(|r| (vendor_rank(&r.vendor), r.path.clone()))
}

/// 解符号链接；解不开就原样返回（路径可能还不存在）。
pub(crate) fn canonical_or_self(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn vendor_rank(vendor: &str) -> u8 {
    match vendor {
        "temurin" => 0,
        "openjdk" | "homebrew" => 1,
        "zulu" => 2,
        "corretto" => 3,
        "microsoft" => 4,
        "graalvm" => 5,
        "oracle" => 6,
        _ => 9,
    }
}

/// 把 `java.vendor` 归一化成短名，避免 UI 上出现 “Eclipse Adoptium” / “Oracle Corporation” 这种长串。
#[must_use]
pub fn normalize_vendor(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    for (needle, name) in [
        ("temurin", "temurin"),
        ("adoptium", "temurin"),
        ("adoptopenjdk", "temurin"),
        ("zulu", "zulu"),
        ("azul", "zulu"),
        ("corretto", "corretto"),
        ("amazon", "corretto"),
        ("graalvm", "graalvm"),
        ("microsoft", "microsoft"),
        ("oracle", "oracle"),
        ("semeru", "ibm"),
        ("ibm", "ibm"),
        ("openjdk", "openjdk"),
        ("jetbrains", "jetbrains"),
    ] {
        if lower.contains(needle) {
            return name.to_owned();
        }
    }
    let first = raw.split_whitespace().next().unwrap_or("unknown");
    first.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime(vendor: &str, major: u32, path: &str) -> JavaRuntime {
        JavaRuntime {
            path: PathBuf::from(path),
            major,
            vendor: vendor.to_owned(),
            arch: Arch::Aarch64,
        }
    }

    #[test]
    fn arch_parses_both_naming_conventions() {
        assert_eq!(Arch::parse("arm64"), Arch::Aarch64);
        assert_eq!(Arch::parse("aarch64"), Arch::Aarch64);
        assert_eq!(Arch::parse("AMD64"), Arch::X86_64);
        assert_eq!(Arch::parse("x86_64"), Arch::X86_64);
        assert_eq!(Arch::parse("i686"), Arch::X86);
        assert_eq!(Arch::parse("riscv64"), Arch::Other("riscv64".into()));
        assert_eq!(Arch::X86_64.adoptium_name(), "x64");
        assert_eq!(Arch::Aarch64.adoptium_name(), "aarch64");
    }

    #[test]
    fn infer_major_follows_the_documented_table() {
        // 1.16.5 及以下 → 8
        assert_eq!(infer_major_from_id("1.16.5"), 8);
        assert_eq!(infer_major_from_id("1.12.2"), 8);
        assert_eq!(infer_major_from_id("1.8.9"), 8);
        assert_eq!(infer_major_from_id("1.7.10"), 8, "1.7 的官方启动器也用 8");
        // 1.17–1.20.4 → 17
        assert_eq!(infer_major_from_id("1.17"), 17);
        assert_eq!(infer_major_from_id("1.18.2"), 17);
        assert_eq!(infer_major_from_id("1.20.1"), 17);
        assert_eq!(infer_major_from_id("1.20.4"), 17);
        // 1.20.5+ → 21
        assert_eq!(infer_major_from_id("1.20.5"), 21);
        assert_eq!(infer_major_from_id("1.20.6"), 21);
        assert_eq!(infer_major_from_id("1.21"), 21);
        assert_eq!(infer_major_from_id("1.21.4"), 21);
        // 快照
        assert_eq!(infer_major_from_id("23w31a"), 21);
        assert_eq!(infer_major_from_id("20w45a"), 8);
        assert_eq!(infer_major_from_id("21w37a"), 17);
    }

    #[test]
    fn required_major_prefers_json_over_table() {
        let json: VersionJson = serde_json::from_str(
            r#"{"id":"1.20.1","type":"release","mainClass":"x","javaVersion":{"component":"java-runtime-gamma","majorVersion":17},"downloads":{"client":{"sha1":"a","size":1,"url":"u"}}}"#,
        )
        .expect("解析");
        assert_eq!(required_major(&json), 17);

        // JSON 里没有 javaVersion 时退回表；这里是 1.12.2，表说 8。
        let old: VersionJson = serde_json::from_str(
            r#"{"id":"1.12.2","type":"release","mainClass":"x","downloads":{"client":{"sha1":"a","size":1,"url":"u"}}}"#,
        )
        .expect("解析");
        assert_eq!(required_major(&old), 8);
    }

    #[test]
    fn pick_prefers_temurin_and_respects_major() {
        let list = vec![
            runtime("oracle", 17, "/a"),
            runtime("temurin", 17, "/b"),
            runtime("zulu", 21, "/c"),
            runtime("openjdk", 17, "/d"),
        ];
        assert_eq!(pick(&list, 17).map(|r| r.vendor.as_str()), Some("temurin"));
        assert_eq!(pick(&list, 21).map(|r| r.vendor.as_str()), Some("zulu"));
        assert!(pick(&list, 8).is_none());
        // 同 vendor 时按路径稳定排序，保证每次挑同一个。
        let twins = vec![runtime("temurin", 17, "/z"), runtime("temurin", 17, "/a")];
        assert_eq!(pick(&twins, 17).map(|r| r.path.to_str()), Some(Some("/a")));
    }

    #[test]
    fn vendor_names_are_normalized() {
        assert_eq!(normalize_vendor("Eclipse Adoptium"), "temurin");
        assert_eq!(normalize_vendor("Oracle Corporation"), "oracle");
        assert_eq!(normalize_vendor("Azul Systems, Inc."), "zulu");
        assert_eq!(normalize_vendor("Amazon.com Inc."), "corretto");
        assert_eq!(normalize_vendor("N/A"), "n/a");
    }

    #[test]
    fn managed_flag_only_matches_own_directory() {
        let rt = runtime(
            "temurin",
            21,
            "/home/u/Library/Application Support/TapMC/java/21-temurin-aarch64",
        );
        assert!(rt.is_managed(Path::new("/home/u/Library/Application Support/TapMC/java")));
        assert!(!rt.is_managed(Path::new("/home/u/Library/Application Support/Other/java")));
    }

    #[test]
    fn bin_path_uses_platform_executable_name() {
        let rt = runtime("temurin", 21, "/x/jdk");
        let bin = rt.bin();
        assert!(bin.ends_with(java_bin_name()));
        assert_eq!(
            bin.parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str()),
            Some("bin")
        );
    }

    #[test]
    fn label_is_stable_for_logs() {
        let rt = runtime("temurin", 21, "/x");
        assert_eq!(rt.label(), "temurin-21-aarch64");
    }
}

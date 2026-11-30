//! Adoptium（Eclipse Temurin）发布查询。
//!
//! 只用 v3 API 的 `assets/latest/{major}/hotspot`：它一次给全 URL、大小、sha256，
//! 不用先查 release 再拼 GitHub URL（那条路要处理 `%2B` 转义和 tag 命名，脆弱）。

use tapmc_download::Hash;

use crate::{Arch, JavaError};

/// Adoptium v3 API 根。
pub const ADOPTIUM_API: &str = "https://api.adoptium.net/v3";

/// 一次可下载的发布。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdoptiumRelease {
    pub url: String,
    pub file_name: String,
    pub checksum: String,
    pub size: u64,
    pub version: String,
    pub major: u32,
}

/// 本平台在 Adoptium API 里的 `os` 取值。
#[must_use]
pub fn adoptium_os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "mac",
        "windows" => "win",
        "linux" => "linux",
        other => other,
    }
}

/// 拼查询 URL。参数顺序固定，便于测试与日志比对。
#[must_use]
pub fn api_url(major: u32, arch: Arch) -> String {
    format!(
        "{ADOPTIUM_API}/assets/latest/{major}/hotspot?architecture={}&image_type=jdk&os={}&vendor=eclipse",
        arch.adoptium_name(),
        adoptium_os()
    )
}

#[derive(Debug, serde::Deserialize)]
struct Asset {
    binary: Binary,
    version: AssetVersion,
}

#[derive(Debug, serde::Deserialize)]
struct Binary {
    package: Package,
}

#[derive(Debug, serde::Deserialize)]
struct Package {
    checksum: String,
    link: String,
    name: String,
    size: u64,
}

#[derive(Debug, serde::Deserialize)]
struct AssetVersion {
    major: u32,
    #[serde(default)]
    semver: String,
}

/// 从 API 响应体里挑出第一个可用包。
///
/// 取第一个而不是“最匹配的那个”：请求里已经带了 os/arch/vendor，
/// 服务端按 latest 排序，第一个就是最新的合用版本；再自己排序只会引入偏差。
pub fn parse_release_list(
    body: &[u8],
    major: u32,
    arch: Arch,
) -> Result<AdoptiumRelease, JavaError> {
    let assets: Vec<Asset> = serde_json::from_slice(body).map_err(|source| JavaError::Json {
        what: "Adoptium assets",
        source,
    })?;

    let Some(asset) = assets.into_iter().next() else {
        return Err(JavaError::NoRelease {
            major,
            os: adoptium_os(),
            arch: arch.as_str().to_owned(),
        });
    };

    // 校验摘要格式，坏数据要在下载 200MB 之前就拒掉。
    Hash::sha256(&asset.binary.package.checksum)?;

    Ok(AdoptiumRelease {
        url: asset.binary.package.link,
        file_name: asset.binary.package.name,
        checksum: asset.binary.package.checksum,
        size: asset.binary.package.size,
        version: if asset.version.semver.is_empty() {
            format!("{}", asset.version.major)
        } else {
            asset.version.semver
        },
        major: asset.version.major,
    })
}

/// 查最新发布。
///
/// Apple Silicon 上 Java 8 有一个已知空洞：Adoptium 从没发布过 `mac/aarch64` 的 8，
/// 只有 `mac/x64`（Zulu 有 arm64 版但不在 Adoptium 索引里）。所以 `NoRelease` 时
/// 在 macOS + aarch64 组合下回退 x64 —— Rosetta 2 能跑，MC 1.12.2 本身也是 x64。
/// 其它平台组合不做这个回退：Linux/Windows 的 arm64 没有 Rosetta 兜底。
pub async fn latest_release(major: u32, arch: Arch) -> Result<AdoptiumRelease, JavaError> {
    match fetch_release(major, arch.clone()).await {
        Ok(release) => Ok(release),
        Err(err @ JavaError::NoRelease { .. })
            if cfg!(target_os = "macos") && arch == Arch::Aarch64 =>
        {
            tracing::warn!(
                major,
                "Adoptium 没有 mac/aarch64 包，回退 mac/x64（Rosetta 2 运行）"
            );
            match fetch_release(major, Arch::X86_64).await {
                Ok(release) => Ok(release),
                // x64 也没有时把**原始**错误报出来：用户要看到自己平台的真实空洞，
                // 而不是“x64 也没有”这种二次翻译。
                Err(_) => Err(err),
            }
        }
        Err(err) => Err(err),
    }
}

async fn fetch_release(major: u32, arch: Arch) -> Result<AdoptiumRelease, JavaError> {
    let url = api_url(major, arch.clone());
    let response = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("TapMC/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|source| JavaError::Http {
            url: url.clone(),
            source,
        })?
        .get(&url)
        .send()
        .await
        .map_err(|source| JavaError::Http {
            url: url.clone(),
            source,
        })?;

    let status = response.status();
    if !status.is_success() {
        return Err(JavaError::Status {
            url,
            status: status.as_u16(),
        });
    }

    let body = response.bytes().await.map_err(|source| JavaError::Http {
        url: url.clone(),
        source,
    })?;
    parse_release_list(&body, major, arch)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
      {
        "binary": {
          "architecture": "aarch64",
          "image_type": "jdk",
          "os": "mac",
          "package": {
            "checksum": "0d2d0d1f5e0d5b0f0b8f46b2c3e6f0a1b2c3d4e5f60718293a4b5c6d7e8f9012",
            "link": "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.5%2B11/OpenJDK21U-jdk_aarch64_mac_hotspot_21.0.5_11.tar.gz",
            "name": "OpenJDK21U-jdk_aarch64_mac_hotspot_21.0.5_11.tar.gz",
            "size": 205073969
          },
          "release_name": "jdk-21.0.5+11"
        },
        "release_name": "jdk-21.0.5+11",
        "version": { "major": 21, "minor": 0, "security": 5, "semver": "21.0.5+11" }
      }
    ]"#;

    #[test]
    fn parses_first_asset() {
        let release = parse_release_list(SAMPLE.as_bytes(), 21, Arch::Aarch64).expect("解析");
        assert_eq!(release.major, 21);
        assert_eq!(release.size, 205_073_969);
        assert_eq!(release.version, "21.0.5+11");
        assert!(release.url.contains("OpenJDK21U-jdk_aarch64_mac_hotspot"));
        assert!(release.file_name.ends_with(".tar.gz"));
    }

    #[test]
    fn empty_list_reports_no_release() {
        let err = parse_release_list(b"[]", 8, Arch::X86).expect_err("必须报错");
        assert!(
            matches!(err, JavaError::NoRelease { major: 8, .. }),
            "{err}"
        );
    }

    #[test]
    fn bad_checksum_is_rejected_before_download() {
        let broken = SAMPLE.replace(
            "0d2d0d1f5e0d5b0f0b8f46b2c3e6f0a1b2c3d4e5f60718293a4b5c6d7e8f9012",
            "nothex",
        );
        let err = parse_release_list(broken.as_bytes(), 21, Arch::Aarch64).expect_err("必须报错");
        assert!(
            matches!(err, JavaError::Hash(_)),
            "坏摘要必须在下载前被拒，实际 {err}"
        );
    }

    #[test]
    fn malformed_json_is_a_json_error() {
        let err = parse_release_list(b"{", 21, Arch::Aarch64).expect_err("必须报错");
        assert!(matches!(err, JavaError::Json { .. }), "{err}");
    }

    #[test]
    fn api_url_carries_all_three_filters() {
        let url = api_url(17, Arch::X86_64);
        assert!(url.starts_with("https://api.adoptium.net/v3/assets/latest/17/hotspot?"));
        assert!(url.contains("architecture=x64"));
        assert!(url.contains("image_type=jdk"));
        assert!(url.contains("vendor=eclipse"));
        assert_eq!(adoptium_os(), "mac", "测试机是 macOS");
    }
}

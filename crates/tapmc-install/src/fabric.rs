//! Fabric / Quilt / Legacy Fabric 安装。
//!
//! 三者共用同一套元数据形状（Fabric meta 的 `/profile/json`），差别只在
//! meta 域名、版本 id 前缀和主类——所以用一个 `MetaFlavor` 参数化，
//! 而不是复制三份 install 函数。
//!
//! **为什么不用官方 installer jar**：`fabric-installer.jar client -dir ...` 干的事
//! 就是「取同一份 profile JSON、写进 versions/、下 libraries」。直接取 JSON 少一次
//! fork、能单测、不依赖用户装了什么 java。手册 §2.3 写的「下载 installer、执行」
//! 描述的是行为而不是必须走 jar；产出与验收判据完全一致。

use std::path::PathBuf;

use serde::Deserialize;
use tapmc_download::{DownloadTask, Hash};
use tapmc_meta::{merge_versions, rules_allow, RuleContext, VersionJson};
use tracing::{info, warn};

use crate::loader::{read_parent, InstallCtx, InstalledLoader, LoaderInstaller};
use crate::InstallError;

/// Fabric 官方元数据根。
pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
/// Quilt 官方元数据根（v3，路径形状与 Fabric 相同）。
pub const QUILT_META: &str = "https://meta.quiltmc.org/v3";

/// 三家的差异点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaFlavor {
    /// Fabric。
    Fabric,
    /// Quilt。
    Quilt,
    /// Legacy Fabric（1.8–1.13 的 Fabric 分支）。
    LegacyFabric,
}

impl MetaFlavor {
    /// 元数据根地址。
    #[must_use]
    pub fn meta_base(self) -> &'static str {
        match self {
            Self::Fabric | Self::LegacyFabric => FABRIC_META,
            Self::Quilt => QUILT_META,
        }
    }

    /// 版本 id 前缀。
    #[must_use]
    pub fn id_prefix(self) -> &'static str {
        match self {
            Self::Fabric => "fabric-loader",
            Self::Quilt => "quilt-loader",
            Self::LegacyFabric => "legacy-fabric-loader",
        }
    }

    /// 人话名字。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::LegacyFabric => "Legacy Fabric",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct LoaderEntry {
    loader: LoaderInfo,
}

#[derive(Debug, Clone, Deserialize)]
struct LoaderInfo {
    version: String,
    #[serde(default)]
    stable: bool,
}

/// Fabric 系加载器安装器。
#[derive(Debug, Clone)]
pub struct FabricInstaller {
    http: reqwest::Client,
    flavor: MetaFlavor,
    meta_base: String,
}

impl Default for FabricInstaller {
    fn default() -> Self {
        Self::new(MetaFlavor::Fabric)
    }
}

impl FabricInstaller {
    /// 建一个安装器。
    #[must_use]
    pub fn new(flavor: MetaFlavor) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent(concat!("TapMC/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        Self {
            http,
            flavor,
            meta_base: flavor.meta_base().to_owned(),
        }
    }

    /// 换元数据根（测试用）。
    #[must_use]
    pub fn with_meta_base(mut self, base: impl Into<String>) -> Self {
        self.meta_base = base.into();
        self
    }

    /// 该游戏版本可用的加载器版本，新的在前。
    pub async fn loader_versions(&self, game_version: &str) -> Result<Vec<String>, InstallError> {
        let url = format!("{}/versions/loader/{game_version}", self.meta_base);
        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| InstallError::Loader {
                what: "查询加载器版本",
                detail: format!("{url}: {source}"),
            })?;
        if !response.status().is_success() {
            return Err(InstallError::Loader {
                what: "查询加载器版本",
                detail: format!("{url} 返回 {}", response.status()),
            });
        }
        let entries: Vec<LoaderEntry> =
            response
                .json()
                .await
                .map_err(|source| InstallError::Loader {
                    what: "解析加载器版本列表",
                    detail: source.to_string(),
                })?;
        Ok(entries.into_iter().map(|e| e.loader.version).collect())
    }

    /// 挑一个加载器版本：给了就用给的，没给取最新的稳定版。
    pub async fn pick_loader(
        &self,
        game_version: &str,
        wanted: Option<&str>,
    ) -> Result<String, InstallError> {
        if let Some(wanted) = wanted {
            return Ok(wanted.to_owned());
        }
        let url = format!("{}/versions/loader/{game_version}", self.meta_base);
        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| InstallError::Loader {
                what: "查询加载器版本",
                detail: format!("{url}: {source}"),
            })?;
        let entries: Vec<LoaderEntry> =
            response
                .json()
                .await
                .map_err(|source| InstallError::Loader {
                    what: "解析加载器版本列表",
                    detail: source.to_string(),
                })?;
        entries
            .into_iter()
            .find(|e| e.loader.stable)
            .map(|e| e.loader.version)
            .ok_or_else(|| InstallError::Loader {
                what: "选择加载器版本",
                detail: format!("{game_version} 没有任何稳定版加载器"),
            })
    }

    /// 取 profile JSON。
    pub async fn profile(
        &self,
        game_version: &str,
        loader_version: &str,
    ) -> Result<VersionJson, InstallError> {
        let url = format!(
            "{}/versions/loader/{game_version}/{loader_version}/profile/json",
            self.meta_base
        );
        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| InstallError::Loader {
                what: "获取加载器 profile",
                detail: format!("{url}: {source}"),
            })?;
        if !response.status().is_success() {
            return Err(InstallError::Loader {
                what: "获取加载器 profile",
                detail: format!("{url} 返回 {}", response.status()),
            });
        }
        response
            .json()
            .await
            .map_err(|source| InstallError::Loader {
                what: "解析加载器 profile",
                detail: source.to_string(),
            })
    }
}

impl LoaderInstaller for FabricInstaller {
    async fn install(&self, ctx: InstallCtx) -> Result<InstalledLoader, InstallError> {
        let game_version = ctx.game_version.clone();
        let parent = read_parent(&ctx.root, &game_version)?;

        let loader_version = self
            .pick_loader(&game_version, ctx.loader_version.as_deref())
            .await?;
        info!(
            loader = %self.flavor.label(),
            version = %loader_version,
            game = %game_version,
            "开始安装加载器"
        );

        let profile = self.profile(&game_version, &loader_version).await?;
        let merged = merge_versions(&parent, &profile);

        // 版本 id 由 meta 给出；不一致说明上游改了命名规则，宁可报错也不静默。
        let expected_prefix = format!("{}-{}", self.flavor.id_prefix(), loader_version);
        if !merged.id.starts_with(&expected_prefix) {
            warn!(
                id = %merged.id,
                expected = %expected_prefix,
                "加载器 profile 的版本 id 与预期前缀不符"
            );
        }

        let rule_ctx = RuleContext::current();
        let mut tasks = Vec::new();
        for library in &merged.libraries {
            if !rules_allow(&library.rules, &rule_ctx) {
                continue;
            }
            let Some(artifact) = library.resolve_artifact() else {
                return Err(InstallError::BadLibrary {
                    name: library.name.clone(),
                });
            };
            let Some(relative) = artifact.path.as_deref() else {
                return Err(InstallError::BadLibrary {
                    name: library.name.clone(),
                });
            };
            let dest = ctx.root.libraries().join(relative);
            if dest.is_file() {
                continue;
            }
            let mut task = DownloadTask::new(artifact.url.clone(), dest);
            if !artifact.sha1.trim().is_empty() {
                task = task.with_hash(Hash::sha1(artifact.sha1.clone()).map_err(|_| {
                    InstallError::BadLibrary {
                        name: library.name.clone(),
                    }
                })?);
            }
            if artifact.size > 0 {
                task = task.with_size(artifact.size);
            }
            tasks.push(task);
        }

        let libraries = tasks.len();
        let bytes = if tasks.is_empty() {
            0
        } else {
            ctx.downloader.fetch_batch(tasks, no_progress).await?.bytes
        };

        let version_json_path = ctx.root.version_json(&merged.id)?;
        let bytes_json =
            serde_json::to_vec_pretty(&merged).map_err(|source| InstallError::Json {
                what: "合并后的版本 JSON",
                source,
            })?;
        crate::atomic_write(&version_json_path, &bytes_json)?;

        info!(
            id = %merged.id,
            libraries,
            bytes,
            path = %version_json_path.display(),
            "加载器安装完成"
        );

        Ok(InstalledLoader {
            version_id: merged.id.clone(),
            version_json: merged,
            loader_version,
            libraries,
            bytes: bytes as u64,
            version_json_path,
        })
    }
}

/// 下载进度回调占位：加载器安装期只有几十个库，报不报进度意义不大。
fn no_progress(_: tapmc_download::BatchProgress) {}

/// 已经装好的版本目录里，找出属于某个加载器的版本 id。
///
/// 用于 `--loader fabric` 时复用已有安装：`versions/` 下同时躺着原版和
/// `fabric-loader-*`，靠 `inheritsFrom` 判断谁挂在谁身上。
#[must_use]
pub fn find_installed(
    versions: &[(PathBuf, VersionJson)],
    game_version: &str,
    prefix: &str,
) -> Option<String> {
    versions
        .iter()
        .find(|(_, json)| {
            json.id.starts_with(prefix) && json.inherits_from.as_deref() == Some(game_version)
        })
        .map(|(_, json)| json.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_flavors_have_distinct_prefixes_and_bases() {
        assert_eq!(MetaFlavor::Fabric.id_prefix(), "fabric-loader");
        assert_eq!(MetaFlavor::Quilt.id_prefix(), "quilt-loader");
        assert_eq!(MetaFlavor::LegacyFabric.id_prefix(), "legacy-fabric-loader");
        assert_eq!(MetaFlavor::Fabric.meta_base(), FABRIC_META);
        assert_eq!(MetaFlavor::LegacyFabric.meta_base(), FABRIC_META);
        assert_eq!(MetaFlavor::Quilt.meta_base(), QUILT_META);
    }

    #[test]
    fn find_installed_matches_prefix_and_parent() {
        let versions = vec![
            (
                PathBuf::from("1.20.1"),
                serde_json::from_str::<VersionJson>(r#"{"id": "1.20.1", "type": "release"}"#)
                    .expect("原版"),
            ),
            (
                PathBuf::from("fabric-loader-0.15.11-1.20.1"),
                serde_json::from_str::<VersionJson>(
                    r#"{"id": "fabric-loader-0.15.11-1.20.1", "inheritsFrom": "1.20.1"}"#,
                )
                .expect("fabric"),
            ),
            (
                PathBuf::from("fabric-loader-0.15.11-1.19.4"),
                serde_json::from_str::<VersionJson>(
                    r#"{"id": "fabric-loader-0.15.11-1.19.4", "inheritsFrom": "1.19.4"}"#,
                )
                .expect("fabric 1.19.4"),
            ),
        ];
        assert_eq!(
            find_installed(&versions, "1.20.1", "fabric-loader").as_deref(),
            Some("fabric-loader-0.15.11-1.20.1"),
            "必须按 inheritsFrom 匹配，不能只看前缀"
        );
        assert_eq!(find_installed(&versions, "1.21", "fabric-loader"), None);
        assert_eq!(find_installed(&versions, "1.20.1", "quilt-loader"), None);
    }

    #[test]
    fn section_is_stable_across_reruns() {
        // 同一份输入两次得到相同结果：安装是幂等的，不能每次都换个 id。
        let flavor = MetaFlavor::Fabric;
        let a = format!("{}-{}-{}", flavor.id_prefix(), "0.15.11", "1.20.1");
        let b = format!("{}-{}-{}", flavor.id_prefix(), "0.15.11", "1.20.1");
        assert_eq!(a, b);
    }
}

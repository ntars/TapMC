//! 元数据客户端：三级缓存的网络部分。
//!
//! 降级顺序固定：**新鲜缓存 → 官方源 → 镜像源 → 陈旧缓存 → 报错**。
//! 陈旧缓存排在报错之前，是因为“用三天前的版本清单启动”比“完全启动不了”有用得多。

use std::time::Duration;

use tapmc_paths::Root;

use crate::cache::MetaCache;
use crate::{
    AssetIndex, AssetIndexRef, MetaError, VersionJson, VersionManifest, MANIFEST_TTL_SECS,
};

/// 一个元数据源。
///
/// `base` 为空表示官方源（URL 原样使用）；非空时把 mojang 域名下的路径
/// 平移到镜像，例如 `https://piston-meta.mojang.com/mc/...`
/// → `https://bmclapi2.bangbang93.com/mc/...`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaSource {
    /// 展示名（日志用）。
    pub name: String,
    /// 版本清单地址。
    pub manifest_url: String,
    /// 镜像根地址；官方源为 `None`。
    pub base: Option<String>,
}

impl MetaSource {
    /// 官方源。
    #[must_use]
    pub fn official() -> Self {
        Self {
            name: "official".to_owned(),
            manifest_url: crate::OFFICIAL_MANIFEST_URL.to_owned(),
            base: None,
        }
    }

    /// BMCLAPI 镜像（国内直连 Mojang 常被墙，这是社区长期维护的镜像）。
    ///
    /// 只作为**备用**：镜像滞后于官方，主源可用时不该用它。
    #[must_use]
    pub fn bmclapi() -> Self {
        Self {
            name: "bmclapi".to_owned(),
            manifest_url: "https://bmclapi2.bangbang93.com/mc/game/version_manifest_v2.json"
                .to_owned(),
            base: Some("https://bmclapi2.bangbang93.com".to_owned()),
        }
    }

    /// 把官方 URL 映射到本源。
    ///
    /// 只改写 mojang 的元数据域名，其他域名（例如第三方 CDN）原样返回——
    /// 把不认识的主机也拼到镜像上只会得到 404。
    #[must_use]
    pub fn map_url(&self, official_url: &str) -> String {
        let Some(base) = &self.base else {
            return official_url.to_owned();
        };
        const MOJANG_HOSTS: [&str; 4] = [
            "piston-meta.mojang.com",
            "launchermeta.mojang.com",
            "launcher.mojang.com",
            "piston-data.mojang.com",
        ];
        let Some((scheme, rest)) = official_url.split_once("://") else {
            return official_url.to_owned();
        };
        let _ = scheme;
        let Some((host, path)) = rest.split_once('/') else {
            return official_url.to_owned();
        };
        if MOJANG_HOSTS.contains(&host) {
            format!("{}/{path}", base.trim_end_matches('/'))
        } else {
            official_url.to_owned()
        }
    }
}

/// 元数据客户端。
#[derive(Debug, Clone)]
pub struct MetaClient {
    http: reqwest::Client,
    sources: Vec<MetaSource>,
    cache: MetaCache,
    root: Root,
    manifest_ttl_secs: u64,
}

impl MetaClient {
    /// 用默认源（官方 → BMCLAPI）构造。
    #[must_use]
    pub fn new(root: &Root) -> Self {
        Self::with_sources(root, vec![MetaSource::official(), MetaSource::bmclapi()])
    }

    /// 指定源列表构造（测试可传空列表以强制只读缓存）。
    #[must_use]
    pub fn with_sources(root: &Root, sources: Vec<MetaSource>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("TapMC/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        Self {
            http,
            sources,
            cache: MetaCache::new(root.meta_cache()),
            root: root.clone(),
            manifest_ttl_secs: MANIFEST_TTL_SECS,
        }
    }

    /// 调整 manifest 缓存有效期（测试与“强制刷新”用）。
    #[must_use]
    pub fn with_manifest_ttl(mut self, secs: u64) -> Self {
        self.manifest_ttl_secs = secs;
        self
    }

    /// 底层缓存（供“清理缓存”与诊断使用）。
    #[must_use]
    pub fn cache(&self) -> &MetaCache {
        &self.cache
    }

    /// 取版本清单。
    ///
    /// 新鲜缓存直接返回；否则逐源拉取；全失败则用陈旧缓存兜底。
    ///
    /// # Errors
    /// 无网络且无任何缓存时返回 [`MetaError::NoSource`]。
    pub async fn manifest(&self) -> Result<VersionManifest, MetaError> {
        let path = self.cache.manifest_path();
        if self.cache.is_fresh(&path, self.manifest_ttl_secs) {
            if let Some(cached) = self.cache.read_json(&path) {
                tracing::debug!("版本清单命中新鲜缓存");
                return Ok(cached);
            }
        }
        match self.fetch_manifest().await {
            Ok(manifest) => {
                if let Err(err) = self.cache.write_json(&path, &manifest) {
                    tracing::warn!(error = %err, "版本清单写缓存失败（不影响本次使用）");
                }
                Ok(manifest)
            }
            Err(err) => match self.cache.read_json(&path) {
                Some(stale) => {
                    tracing::warn!(error = %err, "版本清单拉取失败，回落到陈旧缓存");
                    Ok(stale)
                }
                None => Err(err),
            },
        }
    }

    /// 强制刷新（忽略新鲜度）。失败时仍然回落缓存。
    ///
    /// # Errors
    /// 无网络且无缓存。
    pub async fn refresh_manifest(&self) -> Result<VersionManifest, MetaError> {
        let path = self.cache.manifest_path();
        match self.fetch_manifest().await {
            Ok(manifest) => {
                self.cache.write_json(&path, &manifest)?;
                Ok(manifest)
            }
            Err(err) => self.cache.read_json(&path).ok_or(err),
        }
    }

    /// 取某个版本的完整 JSON（永久缓存）。
    ///
    /// # Errors
    /// 缓存缺失、清单里没有该版本、且所有源都失败时返回错误。
    pub async fn version(&self, id: &str) -> Result<VersionJson, MetaError> {
        let path = self.cache.version_path(id)?;
        if let Some(cached) = self.cache.read_json(&path) {
            tracing::debug!(version = id, "版本 JSON 命中缓存");
            return Ok(cached);
        }
        let manifest = self.manifest().await?;
        let summary = manifest
            .versions
            .iter()
            .find(|v| v.id == id)
            .ok_or(MetaError::NoSource {
                what: "版本 JSON（清单里没有这个版本）",
            })?;
        let mut last_err = MetaError::NoSource {
            what: "版本 JSON"
        };
        for source in &self.sources {
            let url = source.map_url(&summary.url);
            match self.get_json::<VersionJson>(&url, "版本 JSON").await {
                Ok(json) => {
                    if let Err(err) = self.cache.write_json(&path, &json) {
                        tracing::warn!(error = %err, "版本 JSON 写缓存失败");
                    }
                    return Ok(json);
                }
                Err(err) => {
                    tracing::warn!(source = %source.name, error = %err, "版本 JSON 拉取失败，换下一个源");
                    last_err = err;
                }
            }
        }
        self.cache.read_json(&path).ok_or(last_err)
    }

    /// 取资源索引（落在 `assets/indexes/<id>.json`，游戏本体也要读它）。
    ///
    /// # Errors
    /// 索引缺失、版本 JSON 无索引引用、且所有源都失败。
    pub async fn asset_index(&self, index_id: &str) -> Result<AssetIndex, MetaError> {
        let path = self.root.asset_index_file(index_id);
        if let Some(cached) = self.cache.read_json(&path) {
            return Ok(cached);
        }
        // 索引的 URL 只能从版本 JSON 里拿；调用方要么先取过 version()，要么这里代取。
        let reference = self.find_asset_index_ref(index_id).await?;
        let mut last_err = MetaError::NoSource {
            what: "资源索引"
        };
        for source in &self.sources {
            let url = source.map_url(&reference.url);
            match self.get_json::<AssetIndex>(&url, "资源索引").await {
                Ok(index) => {
                    if let Err(err) = self.cache.write_json(&path, &index) {
                        tracing::warn!(error = %err, "资源索引写缓存失败");
                    }
                    return Ok(index);
                }
                Err(err) => {
                    tracing::warn!(source = %source.name, error = %err, "资源索引拉取失败，换下一个源");
                    last_err = err;
                }
            }
        }
        self.cache.read_json(&path).ok_or(last_err)
    }

    /// 用已知引用取索引（安装流程本来就有版本 JSON，省一次查找）。
    ///
    /// # Errors
    /// 所有源都失败且无缓存。
    pub async fn asset_index_with(
        &self,
        reference: &AssetIndexRef,
    ) -> Result<AssetIndex, MetaError> {
        let path = self.root.asset_index_file(&reference.id);
        if let Some(cached) = self.cache.read_json(&path) {
            return Ok(cached);
        }
        let mut last_err = MetaError::NoSource {
            what: "资源索引"
        };
        for source in &self.sources {
            let url = source.map_url(&reference.url);
            match self.get_json::<AssetIndex>(&url, "资源索引").await {
                Ok(index) => {
                    if let Err(err) = self.cache.write_json(&path, &index) {
                        tracing::warn!(error = %err, "资源索引写缓存失败");
                    }
                    return Ok(index);
                }
                Err(err) => {
                    last_err = err;
                }
            }
        }
        self.cache.read_json(&path).ok_or(last_err)
    }

    /// 在所有已加载的版本 JSON 缓存里找索引引用。
    ///
    /// 索引 id 与版本 id 不是一回事（1.20.1 的索引是 `5`），没有直接映射，
    /// 只能扫。扫不到就让调用方显式传 [`AssetIndexRef`]。
    async fn find_asset_index_ref(&self, index_id: &str) -> Result<AssetIndexRef, MetaError> {
        let manifest = self.manifest().await?;
        for summary in &manifest.versions {
            if let Ok(path) = self.cache.version_path(&summary.id) {
                if let Some(json) = self.cache.read_json::<VersionJson>(&path) {
                    if let Some(reference) = json.asset_index {
                        if reference.id == index_id {
                            return Ok(reference);
                        }
                    }
                }
            }
        }
        Err(MetaError::NoSource {
            what: "资源索引引用（先取 version() 再取索引）",
        })
    }

    async fn fetch_manifest(&self) -> Result<VersionManifest, MetaError> {
        let mut last_err = MetaError::NoSource {
            what: "版本清单"
        };
        for source in &self.sources {
            match self
                .get_json::<VersionManifest>(&source.manifest_url, "版本清单")
                .await
            {
                Ok(manifest) => return Ok(manifest),
                Err(err) => {
                    tracing::warn!(source = %source.name, error = %err, "版本清单拉取失败，换下一个源");
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
        what: &'static str,
    ) -> Result<T, MetaError> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|source| MetaError::Http {
                url: url.to_owned(),
                source,
            })?;
        let status = response.status();
        if !status.is_success() {
            return Err(MetaError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }
        let bytes = response.bytes().await.map_err(|source| MetaError::Http {
            url: url.to_owned(),
            source,
        })?;
        serde_json::from_slice(&bytes).map_err(|source| MetaError::Json { what, source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> Root {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Root::new(std::env::temp_dir().join(format!(
            "tapmc-meta-client-{tag}-{}-{nanos}",
            std::process::id()
        )))
    }

    #[test]
    fn official_source_keeps_urls_untouched() {
        let official = MetaSource::official();
        let url = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
        assert_eq!(official.map_url(url), url);
    }

    #[test]
    fn mirror_rewrites_only_mojang_hosts() {
        let mirror = MetaSource::bmclapi();
        assert_eq!(
            mirror.map_url("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"),
            "https://bmclapi2.bangbang93.com/mc/game/version_manifest_v2.json"
        );
        assert_eq!(
            mirror.map_url("https://launchermeta.mojang.com/v1/packages/abc/5.json"),
            "https://bmclapi2.bangbang93.com/v1/packages/abc/5.json"
        );
        let third_party = "https://cdn.example.com/file.jar";
        assert_eq!(
            mirror.map_url(third_party),
            third_party,
            "不认识的主机不能被拼到镜像上"
        );
        assert_eq!(mirror.map_url("not a url"), "not a url");
    }

    #[tokio::test]
    async fn manifest_falls_back_to_cache_without_sources() {
        let root = temp_root("offline");
        let client = MetaClient::with_sources(&root, Vec::new());
        let seeded = VersionManifest {
            latest: crate::LatestVersions {
                release: "1.20.1".to_owned(),
                snapshot: "23w31a".to_owned(),
            },
            versions: vec![crate::VersionSummary {
                id: "1.20.1".to_owned(),
                version_type: "release".to_owned(),
                url: "https://piston-meta.mojang.com/v1/packages/x/1.20.1.json".to_owned(),
                sha1: "0".repeat(40),
                time: None,
                release_time: None,
                compliance_level: Some(1),
            }],
        };
        client
            .cache()
            .write_json(&client.cache().manifest_path(), &seeded)
            .expect("写入种子缓存");

        let got = client.manifest().await.expect("断网也必须命中缓存");
        assert_eq!(got.latest.release, "1.20.1");
        assert_eq!(got.versions.len(), 1);

        let _ = std::fs::remove_dir_all(root.path());
    }

    #[tokio::test]
    async fn missing_cache_and_no_sources_reports_no_source() {
        let root = temp_root("nosource");
        let client = MetaClient::with_sources(&root, Vec::new());
        let err = client.manifest().await.expect_err("无源无缓存必须报错");
        assert!(matches!(err, MetaError::NoSource { .. }), "{err}");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[tokio::test]
    async fn stale_manifest_is_still_usable() {
        let root = temp_root("stale");
        let client = MetaClient::with_sources(&root, Vec::new()).with_manifest_ttl(0);
        let seeded = VersionManifest {
            latest: crate::LatestVersions {
                release: "1.19.4".to_owned(),
                snapshot: "23w14a".to_owned(),
            },
            versions: Vec::new(),
        };
        client
            .cache()
            .write_json(&client.cache().manifest_path(), &seeded)
            .expect("写入");
        let got = client.manifest().await.expect("ttl=0 时应走陈旧缓存兜底");
        assert_eq!(got.latest.release, "1.19.4");
        let _ = std::fs::remove_dir_all(root.path());
    }
}

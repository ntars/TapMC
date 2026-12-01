//! 模组源：Modrinth 与 CurseForge 的查询接口（T-M2-08）。
//!
//! 这里**只查元数据**，不下载、不落盘：文件地址交回给调用方，由
//! `tapmc-download` 统一下载（R-TAP 规定下载只有一处实现）。
//!
//! CurseForge 官方 API 要 Key，且其条款不允许启动器自带 Key 转发请求。
//! 所以 `CurseForge::new()` 只从环境变量 `TAPMC_CURSEFORGE_KEY` 取，
//! 没有就明确告诉用户「自己去申请/或走浏览器手动下载」，不在代码里塞任何 Key。

use serde::Deserialize;
use tapmc_core::LoaderKind;

/// 一次搜索命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// 源内的稳定 id（Modrinth 是 project id，CurseForge 是 mod id）。
    pub id: String,
    /// 人读名字。
    pub title: String,
    /// 短标识（Modrinth 的 slug），命令行按它装。
    pub slug: String,
    /// 简介。
    pub description: String,
    /// 下载量。
    pub downloads: u64,
    /// 最近更新时间（RFC 3339）。
    pub updated: String,
}

/// 源里的一个可下载文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// 直链。
    pub url: String,
    /// 建议文件名（Modrinth 给的 `filename` 就是真名）。
    pub filename: String,
    /// 声明的 SHA1（没有就是空串）。
    pub sha1: String,
    /// 声明的字节数（0 表示未知）。
    pub size: u64,
}

/// 源里的一个版本记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceVersion {
    /// 版本号字面量。
    pub version: String,
    /// 支持的加载器名（小写）。
    pub loaders: Vec<String>,
    /// 支持的游戏版本。
    pub game_versions: Vec<String>,
    /// 文件列表（多加载器 jar 会各占一项）。
    pub files: Vec<SourceFile>,
}

/// 一个文件对应的版本信息（按哈希反查的结果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVersion {
    /// 项目 id。
    pub project_id: String,
    /// 版本号原文。
    pub version: String,
}

/// 源查询失败。
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// 网络层失败。
    #[error("请求 {url} 失败：{source}")]
    Request {
        /// 请求地址。
        url: String,
        /// 底层错误。
        #[source]
        source: reqwest::Error,
    },
    /// 服务端返回非 2xx。
    #[error("请求 {url} 返回 HTTP {status}")]
    Status {
        /// 请求地址。
        url: String,
        /// 状态码。
        status: u16,
    },
    /// JSON 结构对不上。
    #[error("解析 {url} 的响应失败：{source}")]
    Json {
        /// 请求地址。
        url: String,
        /// 底层错误。
        #[source]
        source: serde_json::Error,
    },
    /// 源里没有适合当前实例的文件。
    #[error("{project} 没有适配 {game} / {loader} 的文件")]
    NoMatch {
        /// 项目标识。
        project: String,
        /// 目标游戏版本。
        game: String,
        /// 目标加载器。
        loader: String,
    },
    /// 缺少访问凭据。
    #[error("{0}")]
    MissingKey(String),
}

impl SourceError {
    fn request(url: &str, source: reqwest::Error) -> Self {
        Self::Request {
            url: url.to_owned(),
            source,
        }
    }
}

/// Modrinth 客户端。
#[derive(Debug, Clone)]
pub struct Modrinth {
    http: reqwest::Client,
    base: String,
}

impl Default for Modrinth {
    fn default() -> Self {
        Self::new()
    }
}

impl Modrinth {
    /// 官方 v2 接口。
    #[must_use]
    pub fn new() -> Self {
        Self {
            http: build_client(),
            base: "https://api.modrinth.com/v2".to_owned(),
        }
    }

    /// 指向自建镜像/测试服务器。
    #[must_use]
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = base.into().trim_end_matches('/').to_owned();
        self
    }

    /// 搜索模组（`project_type=mod` 的简写）。
    pub async fn search(
        &self,
        query: &str,
        loader: Option<LoaderKind>,
        game_version: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, SourceError> {
        self.search_kind("mod", query, loader, game_version, limit)
            .await
    }

    /// 按内容类型搜索。
    ///
    /// `project_type` 取 Modrinth 的四类：`mod` / `resourcepack` / `shader` / `datapack`。
    /// 资源包与光影没有「加载器」概念，传了也会被忽略（`modrinth_loader` 返回 `None`）。
    pub async fn search_kind(
        &self,
        project_type: &str,
        query: &str,
        loader: Option<LoaderKind>,
        game_version: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, SourceError> {
        let mut url = format!(
            "{}/search?query={}&limit={}&index=relevance",
            self.base,
            urlencode(query),
            limit.clamp(1, 50)
        );
        let mut facets = vec![format!("[\"project_type:{project_type}\"]")];
        if let Some(loader) = loader.and_then(modrinth_loader) {
            facets.push(format!("[\"categories:{loader}\"]"));
        }
        if let Some(game) = game_version {
            facets.push(format!("[\"versions:{game}\"]"));
        }
        url.push_str("&facets=");
        url.push_str(&urlencode(&format!("[{}]", facets.join(","))));

        let raw: RawSearch = self.get_json(&url).await?;
        Ok(raw
            .hits
            .into_iter()
            .map(|hit| SearchHit {
                id: hit.project_id,
                title: hit.title,
                slug: hit.slug,
                description: hit.description,
                downloads: hit.downloads,
                updated: hit.date_modified,
            })
            .collect())
    }

    /// 拉一个项目的全部版本（已按发布日期倒序）。
    pub async fn versions(&self, project: &str) -> Result<Vec<SourceVersion>, SourceError> {
        let url = format!(
            "{}/project/{}/version",
            self.base,
            urlencode(project.trim())
        );
        let raw: Vec<RawVersion> = self.get_json(&url).await?;
        Ok(raw
            .into_iter()
            .map(|version| SourceVersion {
                version: version.version_number,
                loaders: version.loaders,
                game_versions: version.game_versions,
                files: version
                    .files
                    .into_iter()
                    .map(|file| SourceFile {
                        url: file.url,
                        filename: file.filename,
                        sha1: file.hashes.sha1.unwrap_or_default(),
                        size: file.size,
                    })
                    .collect(),
            })
            .collect())
    }

    /// 挑一个能装进当前实例的模组版本，返回版本号与文件。
    ///
    /// 判定顺序：加载器匹配 → 游戏版本匹配 → 取列表里第一个（接口已按时间倒序）。
    /// 「加载器匹配」按 `LoaderKind` 归一化，Fabric 实例不会捡到 Forge 的 jar。
    pub async fn resolve(
        &self,
        project: &str,
        game_version: &str,
        loader: LoaderKind,
    ) -> Result<(SourceVersion, SourceFile), SourceError> {
        self.resolve_file(project, Some(game_version), Some(loader), ".jar")
            .await
    }

    /// 挑一个能用的版本，按扩展名过滤。
    ///
    /// 资源包与光影是 `.zip`，且不参与加载器匹配（它们的 `loaders` 里通常只写
    /// `minecraft`），所以 `loader` 传 `None`。游戏版本也是可选的：老的资源包
    /// 只标了主版本，硬按小版本筛会把能用的包筛没。
    pub async fn resolve_file(
        &self,
        project: &str,
        game_version: Option<&str>,
        loader: Option<LoaderKind>,
        extension: &str,
    ) -> Result<(SourceVersion, SourceFile), SourceError> {
        let versions = self.versions(project).await?;
        let wanted = loader.and_then(modrinth_loader);
        for version in versions {
            if let Some(game) = game_version {
                if !version.game_versions.iter().any(|g| g == game) {
                    continue;
                }
            }
            if let Some(wanted) = wanted {
                if !version.loaders.iter().any(|l| l == wanted) {
                    continue;
                }
            }
            if let Some(file) = version
                .files
                .iter()
                .find(|file| file.filename.ends_with(extension))
                .cloned()
            {
                return Ok((version, file));
            }
        }
        Err(SourceError::NoMatch {
            project: project.to_owned(),
            game: game_version.unwrap_or("*").to_owned(),
            loader: loader.map_or_else(|| "any".to_owned(), |l| l.to_string()),
        })
    }

    /// 按文件 SHA-1 反查它属于哪个版本（更新检测用）。
    ///
    /// Modrinth 的这个接口对「源上没有的哈希」直接 404，那不是错误，是「本地改过/自制的 jar」，
    /// 所以返回 `Ok(None)` 而不是 `Err`。
    pub async fn version_by_sha1(&self, sha1: &str) -> Result<Option<FileVersion>, SourceError> {
        let url = format!(
            "{}/version_file/{}?algorithm=sha1",
            self.base,
            urlencode(sha1.trim())
        );
        let raw: Option<RawVersion> = self.get_json_opt(&url).await?;
        Ok(raw.map(|version| FileVersion {
            project_id: version.project_id.unwrap_or_default(),
            version: version.version_number,
        }))
    }

    async fn get_json_opt<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
    ) -> Result<Option<T>, SourceError> {
        let response = self
            .http
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(SourceError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }
        let text = response
            .text()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| SourceError::Json {
                url: url.to_owned(),
                source,
            })
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<T, SourceError> {
        let response = self
            .http
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        let status = response.status();
        if !status.is_success() {
            return Err(SourceError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }
        let text = response
            .text()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        serde_json::from_str(&text).map_err(|source| SourceError::Json {
            url: url.to_owned(),
            source,
        })
    }
}

/// CurseForge 客户端。只在用户自己配了 Key 时可用。
#[derive(Debug, Clone)]
pub struct CurseForge {
    http: reqwest::Client,
    base: String,
    key: String,
}

impl CurseForge {
    /// 从 `TAPMC_CURSEFORGE_KEY` 读 Key。
    ///
    /// 没有 Key 时给出的是「怎么拿到 Key / 怎么绕开」的说明，
    /// 不是一句「不支持」——CurseForge 条款禁止启动器内置 Key，只能这样。
    pub fn from_env() -> Result<Self, SourceError> {
        match std::env::var("TAPMC_CURSEFORGE_KEY") {
            Ok(key) if !key.trim().is_empty() => Ok(Self {
                http: build_client(),
                base: "https://api.curseforge.com/v1".to_owned(),
                key: key.trim().to_owned(),
            }),
            _ => Err(SourceError::MissingKey(
                "未设置 TAPMC_CURSEFORGE_KEY：CurseForge 的 API 条款不允许启动器内置 Key。\
                 去 https://console.curseforge.com/ 申请后 export TAPMC_CURSEFORGE_KEY=...；\
                 或者打开项目网页手动下载，再用 `tapmc-cli mods add --file <路径>` 装进来。"
                    .to_owned(),
            )),
        }
    }

    /// 指向测试服务器。
    #[must_use]
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = base.into().trim_end_matches('/').to_owned();
        self
    }

    /// 搜索。
    pub async fn search(
        &self,
        query: &str,
        game_version: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, SourceError> {
        let mut url = format!(
            "{}/mods/search?gameId=432&searchFilter={}&pageSize={}&sortField=2&sortOrder=desc",
            self.base,
            urlencode(query),
            limit.clamp(1, 50)
        );
        if let Some(game) = game_version {
            url.push_str(&format!("&gameVersion={}", urlencode(game)));
        }
        let raw: RawCfSearch = self.get_json(&url).await?;
        Ok(raw
            .data
            .into_iter()
            .map(|item| SearchHit {
                id: item.id.to_string(),
                title: item.name.clone(),
                slug: item.slug,
                description: item.summary,
                downloads: item.download_count,
                updated: item.date_modified,
            })
            .collect())
    }

    /// 拉一个项目的文件列表。
    pub async fn files(&self, mod_id: &str) -> Result<Vec<SourceVersion>, SourceError> {
        let url = format!("{}/mods/{}/files", self.base, urlencode(mod_id));
        let raw: RawCfFiles = self.get_json(&url).await?;
        Ok(raw
            .data
            .into_iter()
            .map(|file| SourceVersion {
                version: file.display_name,
                loaders: Vec::new(),
                game_versions: file.game_versions,
                files: vec![SourceFile {
                    url: file.download_url.unwrap_or_default(),
                    filename: file.file_name,
                    sha1: String::new(),
                    size: file.file_length,
                }],
            })
            .filter(|version| !version.files[0].url.is_empty())
            .collect())
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<T, SourceError> {
        let response = self
            .http
            .get(url)
            .header("x-api-key", &self.key)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        let status = response.status();
        if !status.is_success() {
            return Err(SourceError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }
        let text = response
            .text()
            .await
            .map_err(|source| SourceError::request(url, source))?;
        serde_json::from_str(&text).map_err(|source| SourceError::Json {
            url: url.to_owned(),
            source,
        })
    }
}

/// 各源都要求带 User-Agent，Modrinth 还会按它限流。
const USER_AGENT: &str = concat!("TapMC/", env!("CARGO_PKG_VERSION"), " (Minecraft launcher)");

fn build_client() -> reqwest::Client {
    tapmc_http::client(std::time::Duration::from_secs(30))
}

/// `LoaderKind` → Modrinth 的类别名。
#[must_use]
pub fn modrinth_loader(loader: LoaderKind) -> Option<&'static str> {
    match loader {
        LoaderKind::Vanilla => None,
        LoaderKind::Fabric => Some("fabric"),
        LoaderKind::Quilt => Some("quilt"),
        LoaderKind::LegacyFabric => Some("legacy-fabric"),
        LoaderKind::Forge => Some("forge"),
        LoaderKind::NeoForge => Some("neoforge"),
        LoaderKind::LiteLoader => Some("liteloader"),
        LoaderKind::OptiFine => Some("optifine"),
    }
}

/// 极简百分号编码：只保留 RFC 3986 的非保留字符。
fn urlencode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[derive(Debug, Deserialize)]
struct RawSearch {
    hits: Vec<RawHit>,
}

#[derive(Debug, Deserialize)]
struct RawHit {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    downloads: u64,
    date_modified: String,
}

#[derive(Debug, Deserialize)]
struct RawVersion {
    version_number: String,
    #[serde(default)]
    project_id: Option<String>,
    loaders: Vec<String>,
    game_versions: Vec<String>,
    files: Vec<RawFile>,
}

#[derive(Debug, Deserialize)]
struct RawFile {
    url: String,
    filename: String,
    #[serde(default)]
    hashes: RawHashes,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Default, Deserialize)]
struct RawHashes {
    sha1: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawCfSearch {
    data: Vec<RawCfMod>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfMod {
    id: u64,
    slug: String,
    name: String,
    summary: String,
    download_count: u64,
    date_modified: String,
}

#[derive(Debug, Deserialize)]
struct RawCfFiles {
    data: Vec<RawCfFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfFile {
    display_name: String,
    file_name: String,
    file_length: u64,
    download_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urlencode_keeps_unreserved_and_escapes_the_rest() {
        assert_eq!(urlencode("jei"), "jei");
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(
            urlencode("[\"versions:1.20.1\"]"),
            "%5B%22versions%3A1.20.1%22%5D"
        );
    }

    #[test]
    fn modrinth_loader_names_match_api_categories() {
        assert_eq!(modrinth_loader(LoaderKind::Fabric), Some("fabric"));
        assert_eq!(modrinth_loader(LoaderKind::NeoForge), Some("neoforge"));
        assert_eq!(
            modrinth_loader(LoaderKind::LegacyFabric),
            Some("legacy-fabric")
        );
        assert_eq!(modrinth_loader(LoaderKind::Vanilla), None);
    }

    #[test]
    fn resolve_error_names_project_game_and_loader() {
        let err = SourceError::NoMatch {
            project: "jei".to_owned(),
            game: "1.20.1".to_owned(),
            loader: "Forge".to_owned(),
        };
        let text = err.to_string();
        assert!(text.contains("jei") && text.contains("1.20.1") && text.contains("Forge"));
    }

    #[test]
    fn missing_key_message_explains_how_to_get_one() {
        let err = SourceError::MissingKey("未设置 TAPMC_CURSEFORGE_KEY".to_owned());
        assert!(err.to_string().contains("TAPMC_CURSEFORGE_KEY"));
    }
}

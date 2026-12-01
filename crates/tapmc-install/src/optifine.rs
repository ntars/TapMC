//! OptiFine 引导安装。
//!
//! OptiFine 只发 GUI installer：jar 里是个 Swing 界面，得点「Install」、得勾选
//! 一份不允许再分发的协议。手册对它的裁决是**不自动化**——下载、把安装说明摆在
//! 用户面前、用户自己装完、我们再扫描 `versions/` 把结果认出来。
//!
//! 下载本身还有个坑：`https://optifine.net/downloads` 上的链接是
//! `adloadx?f=OptiFine_<ver>_<edition>.jar&x=<6 位码>`，它返回的不是 jar 而是
//! 一个 HTML 中间页，里面藏着 `downloadx?f=...&x=<32 位 token>`，那个地址才吐
//! 真正的 zip。少走一步就会把 14KB 的 HTML 存成 `.jar`。

use std::path::{Path, PathBuf};

use tapmc_meta::VersionJson;
use tapmc_paths::Root;
use tracing::{debug, info};

use crate::InstallError;

/// 下载列表页。
pub const DOWNLOADS_PAGE: &str = "https://optifine.net/downloads";
/// 站点根，拼相对链接用。
pub const SITE: &str = "https://optifine.net/";

/// 一次扫描出来的 OptiFine 安装。
#[derive(Debug, Clone)]
pub struct OptiFineInstall {
    /// 版本 id，例如 `1.20.1-OptiFine_HD_U_I6`。
    pub version_id: String,
    /// 版本 JSON 路径。
    pub version_json: PathBuf,
    /// 版本 JSON 本身。
    pub version: VersionJson,
    /// 挂在哪个原版版本上。
    pub game_version: String,
    /// OptiFine 自己的版本号（id 里 `OptiFine_` 之后那段）。
    pub of_version: String,
}

/// OptiFine 的下载与引导。
#[derive(Debug, Clone)]
pub struct OptiFineGuide {
    http: reqwest::Client,
    page: String,
}

impl Default for OptiFineGuide {
    fn default() -> Self {
        Self::new()
    }
}

impl OptiFineGuide {
    /// 建一个引导器。
    #[must_use]
    pub fn new() -> Self {
        Self {
            http: tapmc_http::client(std::time::Duration::from_secs(60)),
            page: DOWNLOADS_PAGE.to_owned(),
        }
    }

    /// 换下载页地址（测试用）。
    #[must_use]
    pub fn with_page(mut self, page: impl Into<String>) -> Self {
        self.page = page.into();
        self
    }

    /// 列出某个游戏版本的所有可下载 jar（新的在前）。
    ///
    /// 只做字符串扫描：页面是 2010 年代的手写 HTML，为它引入 HTML 解析器不值。
    pub async fn candidates(&self, game_version: &str) -> Result<Vec<String>, InstallError> {
        let html = self
            .http
            .get(&self.page)
            .send()
            .await
            .map_err(|err| InstallError::Loader {
                what: "获取 OptiFine 下载页",
                detail: format!("{}：{err}", self.page),
            })?
            .error_for_status()
            .map_err(|err| InstallError::Loader {
                what: "获取 OptiFine 下载页",
                detail: err.to_string(),
            })?
            .text()
            .await
            .map_err(|err| InstallError::Loader {
                what: "读取 OptiFine 下载页",
                detail: err.to_string(),
            })?;
        Ok(parse_candidates(&html, game_version))
    }

    /// 把指定游戏版本的 OptiFine jar 下到缓存目录，返回文件路径。
    ///
    /// `wanted` 可以给完整文件名（`OptiFine_1.20.1_HD_U_I6.jar`）或只给版本号。
    pub async fn download(
        &self,
        root: &Root,
        game_version: &str,
        wanted: Option<&str>,
    ) -> Result<PathBuf, InstallError> {
        let candidates = self.candidates(game_version).await?;
        let file = match wanted {
            Some(wanted) => candidates
                .iter()
                .find(|f| {
                    f.as_str() == wanted || f.trim_start_matches("OptiFine_").starts_with(wanted)
                })
                .cloned()
                .ok_or_else(|| InstallError::Loader {
                    what: "选择 OptiFine 版本",
                    detail: format!(
                        "{game_version} 没有 `{wanted}`（可选：{}）",
                        candidates.join("、")
                    ),
                })?,
            None => candidates
                .first()
                .cloned()
                .ok_or_else(|| InstallError::Loader {
                    what: "选择 OptiFine 版本",
                    detail: format!("{game_version} 在下载页上没有条目"),
                })?,
        };

        let dir = root.cache().join("optifine");
        std::fs::create_dir_all(&dir).map_err(|source| InstallError::Io {
            path: dir.clone(),
            source,
        })?;
        let dest = dir.join(&file);
        if dest.is_file() {
            info!(path = %dest.display(), "OptiFine jar 已在缓存里");
            return Ok(dest);
        }

        // 第一步：adloadx 中间页，里面藏着带 token 的真地址。
        let stage_one = format!("{SITE}adloadx?f={file}");
        let html = self
            .http
            .get(&stage_one)
            .header(reqwest::header::REFERER, &self.page)
            .send()
            .await
            .map_err(|err| InstallError::Loader {
                what: "获取 OptiFine 下载中间页",
                detail: format!("{stage_one}：{err}"),
            })?
            .error_for_status()
            .map_err(|err| InstallError::Loader {
                what: "获取 OptiFine 下载中间页",
                detail: err.to_string(),
            })?
            .text()
            .await
            .map_err(|err| InstallError::Loader {
                what: "读取 OptiFine 下载中间页",
                detail: err.to_string(),
            })?;
        let real = parse_download_token(&html).ok_or_else(|| InstallError::Loader {
            what: "解析 OptiFine 下载链接",
            detail: "中间页里没有 downloadx 链接".to_owned(),
        })?;

        // 第二步：真 jar。
        let bytes = self
            .http
            .get(format!("{SITE}{real}"))
            .header(reqwest::header::REFERER, &stage_one)
            .send()
            .await
            .map_err(|err| InstallError::Loader {
                what: "下载 OptiFine",
                detail: err.to_string(),
            })?
            .error_for_status()
            .map_err(|err| InstallError::Loader {
                what: "下载 OptiFine",
                detail: err.to_string(),
            })?
            .bytes()
            .await
            .map_err(|err| InstallError::Loader {
                what: "读取 OptiFine 响应",
                detail: err.to_string(),
            })?;

        // 拿到的必须是 zip：OptiFine 的中间页也是 200，只认状态码会把 HTML 存成 jar。
        if !bytes.starts_with(b"PK") {
            return Err(InstallError::Loader {
                what: "下载 OptiFine",
                detail: format!("返回的不是 zip（{} 字节）", bytes.len()),
            });
        }
        crate::atomic_write(&dest, &bytes)?;
        debug!(path = %dest.display(), size = bytes.len(), "OptiFine jar 已下载");
        Ok(dest)
    }
}

/// 从下载页 HTML 里抠出某个游戏版本的所有 `OptiFine_<ver>_*.jar` 文件名。
#[must_use]
pub fn parse_candidates(html: &str, game_version: &str) -> Vec<String> {
    let prefix = format!("OptiFine_{game_version}_");
    let mut out: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("adloadx?f=") {
        rest = &rest[pos + "adloadx?f=".len()..];
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c == '&' || c == '<' || c.is_whitespace())
            .unwrap_or(rest.len());
        let file = &rest[..end];
        if file.starts_with(&prefix) && file.ends_with(".jar") && !out.iter().any(|f| f == file) {
            out.push(file.to_owned());
        }
    }
    out
}

/// 从中间页 HTML 里抠出 `downloadx?f=...&x=...`。
#[must_use]
pub fn parse_download_token(html: &str) -> Option<String> {
    let start = html.find("downloadx?")?;
    let rest = &html[start..];
    let end = rest
        .find(|c: char| c == '"' || c == '\'' || c == '<' || c.is_whitespace())
        .unwrap_or(rest.len());
    // HTML 里 `&` 会写成 `&amp;`，拼回真 URL 前要还原。
    Some(rest[..end].replace("&amp;", "&"))
}

/// 扫描 `versions/`，找出挂在某个原版版本上的 OptiFine 安装。
#[must_use]
pub fn scan(root: &Root, game_version: &str) -> Vec<OptiFineInstall> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.versions()) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(of_pos) = name.find("OptiFine_") else {
            continue;
        };
        let json_path = dir.join(format!("{name}.json"));
        if !json_path.is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(&json_path) else {
            continue;
        };
        let Ok(version) = serde_json::from_slice::<VersionJson>(&bytes) else {
            continue;
        };
        let attached = version
            .inherits_from
            .clone()
            .unwrap_or_else(|| name[..of_pos].trim_end_matches('-').to_owned());
        if attached != game_version {
            continue;
        }
        out.push(OptiFineInstall {
            version_id: version.id.clone(),
            version_json: json_path,
            version,
            game_version: attached,
            of_version: name[of_pos + "OptiFine_".len()..].to_owned(),
        });
    }
    out.sort_by(|a, b| a.version_id.cmp(&b.version_id));
    out
}

/// 给用户的安装说明。**这是 OptiFine 这条路的全部「自动」部分**。
#[must_use]
pub fn instructions(jar: &Path, root: &Path, java: &str) -> String {
    format!(
        "OptiFine 只提供图形安装器，TapMC 不代跑（它会弹窗、要勾协议、还会改你自己的启动器目录）。\n\
         \n\
         1. 运行：\n     {java} -jar \"{}\"\n\
         2. 在窗口里选 “Install”，安装目录填：\n     {}\n\
         3. 装完回到这里重新执行同一条命令，TapMC 会自动扫描并识别。\n",
        jar.display(),
        root.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
        <a href="adloadx?f=OptiFine_1.20.1_HD_U_I6.jar&x=abc123">Download</a>
        <a href="adloadx?f=OptiFine_1.20.1_HD_U_I5.jar&x=abc123">Download</a>
        <a href="adloadx?f=OptiFine_1.20.1_HD_U_I6.jar&x=abc123">Download</a>
        <a href="adloadx?f=OptiFine_1.12.2_HD_U_G5.jar&x=def456">Download</a>
    "#;

    #[test]
    fn candidates_are_filtered_by_game_version_and_deduped() {
        let got = parse_candidates(PAGE, "1.20.1");
        assert_eq!(
            got,
            vec![
                "OptiFine_1.20.1_HD_U_I6.jar".to_owned(),
                "OptiFine_1.20.1_HD_U_I5.jar".to_owned()
            ]
        );
        assert_eq!(parse_candidates(PAGE, "1.21").len(), 0);
    }

    #[test]
    fn download_token_is_extracted_and_unescaped() {
        let html = r#"<a href="downloadx?f=OptiFine_1.20.1_HD_U_I6.jar&amp;x=fb57554b77d6c13e071ecdd089a26298">here</a>"#;
        assert_eq!(
            parse_download_token(html).as_deref(),
            Some("downloadx?f=OptiFine_1.20.1_HD_U_I6.jar&x=fb57554b77d6c13e071ecdd089a26298")
        );
        assert_eq!(parse_download_token("<html></html>"), None);
    }

    #[test]
    fn instructions_mention_jar_root_and_rescan() {
        let text = instructions(
            Path::new("/tmp/OptiFine_1.20.1_HD_U_I6.jar"),
            Path::new("/Users/x/TapMC"),
            "java",
        );
        assert!(text.contains("OptiFine_1.20.1_HD_U_I6.jar"));
        assert!(text.contains("/Users/x/TapMC"));
        assert!(text.contains("重新执行"));
    }
}

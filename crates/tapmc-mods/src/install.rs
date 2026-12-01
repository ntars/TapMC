//! 从模组源装内容（模组 / 资源包 / 光影）。
//!
//! 这一段原来长在 `tapmc-cli` 的 `mods_add_from_modrinth` 里。GUI 与 CLI 都要
//! 「搜到 → 点装」这一条链，逻辑抄第二遍就一定会漂（R-TAP 的「下载只有一处实现」
//! 也是同一个道理），所以下沉到 crate 里，两边只负责收集参数和展示进度。

use std::path::{Path, PathBuf};

use tapmc_core::{Instance, InstanceId, LoaderKind};
use tapmc_paths::Root;

use crate::source::{Modrinth, SourceError};

/// 能装进实例的内容类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    /// `.jar` 进 `mods/`。
    Mod,
    /// `.zip` 进 `resourcepacks/`。
    ResourcePack,
    /// `.zip` 进 `shaderpacks/`。
    Shader,
}

impl ContentKind {
    /// Modrinth 的 `project_type` 取值。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ContentKind::Mod => "mod",
            ContentKind::ResourcePack => "resourcepack",
            ContentKind::Shader => "shader",
        }
    }

    /// 从字符串解析；UI 传来的就是这个字面量。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "mod" => Some(ContentKind::Mod),
            "resourcepack" => Some(ContentKind::ResourcePack),
            "shader" => Some(ContentKind::Shader),
            _ => None,
        }
    }

    /// 落盘文件名必须以它结尾。
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            ContentKind::Mod => ".jar",
            ContentKind::ResourcePack | ContentKind::Shader => ".zip",
        }
    }

    /// 目标目录。模组按 `LoaderKind` 归一化，资源包/光影固定。
    #[must_use]
    pub fn target_dir(self, root: &Root, id: &InstanceId) -> PathBuf {
        match self {
            ContentKind::Mod => root.mods_dir(id),
            ContentKind::ResourcePack => root.resourcepacks_dir(id),
            ContentKind::Shader => root.shaderpacks_dir(id),
        }
    }
}

/// 装好一个文件的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledContent {
    /// 落盘文件名。
    pub filename: String,
    /// 落盘绝对路径。
    pub path: PathBuf,
    /// 内容自己的 id（模组读 `fabric.mod.json`/`mods.toml`；资源包拿文件名）。
    pub id: String,
    /// 展示名。
    pub name: String,
    /// 内容自己的版本。
    pub version: String,
    /// 源里的版本号。
    pub source_version: String,
    /// 字节数。
    pub bytes: u64,
}

/// 装内容失败。
#[derive(Debug, thiserror::Error)]
pub enum InstallContentError {
    /// 源查询失败。
    #[error("{0}")]
    Source(#[from] SourceError),
    /// 下载失败。
    #[error("下载 {file} 失败：{reason}")]
    Download {
        /// 文件名。
        file: String,
        /// 下载器给的说明。
        reason: String,
    },
    /// 源给的哈希不合法。
    #[error("源给的 SHA1 不合法：{0}")]
    Hash(String),
    /// jar 解析失败（只有模组会走这一步）。
    #[error("{file}：{reason}")]
    Parse {
        /// 文件名。
        file: String,
        /// 解析器的说明。
        reason: String,
    },
    /// 目标已存在且没给覆盖。
    #[error("{path} 已存在")]
    Exists {
        /// 目标路径。
        path: PathBuf,
    },
    /// 写盘失败。
    #[error("写入 {path} 失败：{source}")]
    Io {
        /// 目标路径。
        path: PathBuf,
        /// 底层错误。
        source: std::io::Error,
    },
}

/// 装一个项目到实例。
///
/// `on_stage` 在「查源 / 下载 / 落盘」三个节点各调一次，供 UI 更新那一行字。
/// 不传进度百分比：单个文件最多几 MB，百分比条还没画出形状就结束了。
pub async fn install_from_modrinth<P>(
    root: &Root,
    instance: &Instance,
    project: &str,
    kind: ContentKind,
    force: bool,
    on_stage: P,
) -> Result<InstalledContent, InstallContentError>
where
    P: Fn(&str),
{
    let dir = kind.target_dir(root, &instance.id);
    std::fs::create_dir_all(&dir).map_err(|source| InstallContentError::Io {
        path: dir.clone(),
        source,
    })?;

    let modrinth = Modrinth::new();
    on_stage("查询版本");
    // 资源包/光影不按加载器筛：它们的 `loaders` 里通常只写 `minecraft`。
    let loader = match kind {
        ContentKind::Mod => Some(instance.loader),
        ContentKind::ResourcePack | ContentKind::Shader => None,
    };
    // 模组必须匹配游戏版本；资源包跨版本通常也能用，放宽到「只要源里有 zip」。
    let game = match kind {
        ContentKind::Mod => Some(instance.game_version.as_str()),
        ContentKind::ResourcePack | ContentKind::Shader => None,
    };
    let (version, file) = modrinth
        .resolve_file(project, game, loader, kind.extension())
        .await?;

    // 先下到缓存目录再复制：缓存留住之后重装/换实例不用再拉一遍。
    let staged = root.cache().join("mods").join(&file.filename);
    on_stage("下载");
    let mut task = tapmc_download::DownloadTask::new(file.url.clone(), staged.clone());
    if !file.sha1.is_empty() {
        let hash = tapmc_download::Hash::sha1(&file.sha1)
            .map_err(|err| InstallContentError::Hash(err.to_string()))?;
        task = task.with_hash(hash);
    }
    if file.size > 0 {
        task = task.with_size(file.size);
    }
    tapmc_download::Downloader::new()
        .fetch(&task)
        .await
        .map_err(|err| InstallContentError::Download {
            file: file.filename.clone(),
            reason: err.to_string(),
        })?;

    let (id, name, version_text) = match kind {
        ContentKind::Mod => {
            on_stage("校验 jar");
            let parsed = crate::read_mod(&staged).map_err(|err| InstallContentError::Parse {
                file: file.filename.clone(),
                reason: err.to_string(),
            })?;
            (parsed.id, parsed.name, parsed.version)
        }
        // 资源包没有可靠的元数据来源（有的连 `pack.mcmeta` 都不带），
        // 用文件名当 id，展示名去掉扩展名。
        ContentKind::ResourcePack | ContentKind::Shader => {
            let stem = file
                .filename
                .rsplit_once('.')
                .map_or(file.filename.as_str(), |(stem, _)| stem);
            (stem.to_owned(), stem.to_owned(), version.version.clone())
        }
    };

    let dest = dir.join(&file.filename);
    if dest.exists() && !force {
        return Err(InstallContentError::Exists { path: dest });
    }
    on_stage("落盘");
    std::fs::copy(&staged, &dest).map_err(|source| InstallContentError::Io {
        path: dest.clone(),
        source,
    })?;

    Ok(InstalledContent {
        filename: file.filename,
        path: dest,
        id,
        name,
        version: version_text,
        source_version: version.version,
        bytes: file.size,
    })
}

/// 装本地已有文件（`mods add --file`）。只做「解析 → 复制」，不碰网络。
pub fn install_local(
    root: &Root,
    instance: &Instance,
    source: &Path,
    kind: ContentKind,
    force: bool,
) -> Result<InstalledContent, InstallContentError> {
    let dir = kind.target_dir(root, &instance.id);
    std::fs::create_dir_all(&dir).map_err(|err| InstallContentError::Io {
        path: dir.clone(),
        source: err,
    })?;
    let filename = source
        .file_name()
        .ok_or_else(|| InstallContentError::Parse {
            file: source.display().to_string(),
            reason: "不是文件路径".to_owned(),
        })?
        .to_string_lossy()
        .into_owned();
    let (id, name, version) = match kind {
        ContentKind::Mod => {
            let parsed = crate::read_mod(source).map_err(|err| InstallContentError::Parse {
                file: filename.clone(),
                reason: err.to_string(),
            })?;
            (parsed.id, parsed.name, parsed.version)
        }
        ContentKind::ResourcePack | ContentKind::Shader => {
            let stem = filename
                .rsplit_once('.')
                .map_or(filename.as_str(), |(stem, _)| stem);
            (stem.to_owned(), stem.to_owned(), String::new())
        }
    };
    let dest = dir.join(&filename);
    if dest.exists() && !force {
        return Err(InstallContentError::Exists { path: dest });
    }
    let bytes = std::fs::copy(source, &dest).map_err(|err| InstallContentError::Io {
        path: dest.clone(),
        source: err,
    })?;
    Ok(InstalledContent {
        filename,
        path: dest,
        id,
        name,
        version,
        source_version: String::new(),
        bytes,
    })
}

/// 给 UI 用：把 `LoaderKind` 转成 Modrinth 的过滤名；原版返回 `None`。
#[must_use]
pub fn loader_filter(loader: LoaderKind) -> Option<&'static str> {
    crate::source::modrinth_loader(loader)
}

//! 已装模组的管理：列目录、启停、删、查更新。
//!
//! 「禁用」在文件系统层面就是改后缀（`foo.jar` ↔ `foo.jar.disabled`），Minecraft
//! 只认 `.jar`。这是 PCL/HMCL 一路沿用的土办法，好处是切回来零成本，坏处是
//! 文件名会变——所以对外一律用「当前真实文件名」，UI 显示时再剥掉后缀。

use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};

use crate::{is_disabled, scan_dir, ModFile};

/// 目录里的一个模组文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEntry {
    /// 当前真实文件名（禁用态带 `.disabled`）。
    pub filename: String,
    /// 是否禁用。
    pub enabled: bool,
    /// 字节数（模组不会到 4 GiB，用 u32 免得 Dart 侧收到 BigInt）。
    pub size: u32,
    /// 模组 id（解析失败时是文件名）。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 版本号原文。
    pub version: String,
    /// 加载器。
    pub loader: String,
    /// 元数据来自嵌套 jar。
    pub nested: bool,
}

/// 列目录的结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModListing {
    /// 全部模组（启用在前、禁用在后，各自按文件名排序）。
    pub entries: Vec<ModEntry>,
    /// 解析失败的 jar。
    pub failed: Vec<(String, String)>,
    /// 不是 jar 的文件数。
    pub ignored: usize,
}

impl ModListing {
    /// 启用态个数。
    #[must_use]
    pub fn enabled_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.enabled).count()
    }
}

/// 管理操作失败。
#[derive(Debug, thiserror::Error)]
pub enum ManageError {
    /// 目标不存在。
    #[error("{path} 不存在")]
    NotFound {
        /// 找不到的路径。
        path: PathBuf,
    },
    /// 改名/删除失败。
    #[error("操作 {path} 失败：{source}")]
    Io {
        /// 目标路径。
        path: PathBuf,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 文件名不合法（带路径分隔符之类）。
    #[error("文件名不合法：{0}")]
    BadName(String),
}

/// 列出一个 mods 目录。
#[must_use]
pub fn list(dir: &Path) -> ModListing {
    let report = scan_dir(dir);
    let mut entries = Vec::with_capacity(report.mods.len() + report.disabled.len());
    for file in report.mods.iter() {
        entries.push(entry_for(file, true));
    }
    for file in report.disabled.iter() {
        entries.push(entry_for(file, false));
    }
    // 启用在前：用户点开页面先要看到「现在生效的是哪些」。
    entries.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.filename.cmp(&b.filename))
    });
    ModListing {
        entries,
        failed: report
            .failed
            .into_iter()
            .map(|item| {
                (
                    item.path.file_name().map_or_else(
                        || item.path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    ),
                    item.error,
                )
            })
            .collect(),
        ignored: report.ignored,
    }
}

fn entry_for(file: &ModFile, enabled: bool) -> ModEntry {
    ModEntry {
        filename: file.file_name(),
        enabled,
        size: std::fs::metadata(&file.path)
            .map_or(0, |meta| u32::try_from(meta.len()).unwrap_or(u32::MAX)),
        id: file.id.clone(),
        name: file.name.clone(),
        version: file.version.clone(),
        loader: file.loader.as_str().to_owned(),
        nested: file.nested,
    }
}

/// 启用/禁用一个文件。`filename` 是当前真实文件名（带不带 `.disabled` 都行）。
pub fn set_enabled(dir: &Path, filename: &str, enabled: bool) -> Result<PathBuf, ManageError> {
    let path = join_checked(dir, filename)?;
    let source = if path.exists() {
        path
    } else {
        // 用户可能传的是「逻辑名」（不带 .disabled），两种都试一次。
        let alt = if enabled {
            dir.join(format!("{filename}.disabled"))
        } else {
            match filename.strip_suffix(".disabled") {
                Some(stem) => dir.join(stem),
                None => return Err(ManageError::NotFound { path }),
            }
        };
        if alt.exists() {
            alt
        } else {
            return Err(ManageError::NotFound { path });
        }
    };
    let currently_enabled = !is_disabled(&source);
    if currently_enabled == enabled {
        return Ok(source);
    }
    let dest = if enabled {
        crate::enabled_path(&source)
    } else {
        crate::disabled_path(&source)
    };
    std::fs::rename(&source, &dest).map_err(|err| ManageError::Io {
        path: source,
        source: err,
    })?;
    Ok(dest)
}

/// 删一个文件。
pub fn remove(dir: &Path, filename: &str) -> Result<(), ManageError> {
    let path = join_checked(dir, filename)?;
    if !path.exists() {
        return Err(ManageError::NotFound { path });
    }
    std::fs::remove_file(&path).map_err(|err| ManageError::Io { path, source: err })
}

/// 拼路径时挡住 `../`：文件名来自 UI/网络，不该能跑出 mods 目录。
fn join_checked(dir: &Path, filename: &str) -> Result<PathBuf, ManageError> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
    {
        return Err(ManageError::BadName(filename.to_owned()));
    }
    Ok(dir.join(filename))
}

/// 算一个文件的 SHA-1（模组源按哈希查版本）。
#[must_use]
pub fn sha1_of(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = Sha1::new();
    hasher.update(&bytes);
    Some(hex::encode(hasher.finalize()))
}

/// 一个文件的更新情况。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// 当前文件名。
    pub filename: String,
    /// 本地版本。
    pub local_version: String,
    /// 源上的最新版本。
    pub latest_version: String,
    /// 源上的项目 id（拼链接给用户用）。
    pub project_id: String,
}

/// 逐个查已启用模组在源上的最新版本，只返回「源上版本号与本地不同」的项。
///
/// 查不到（自制的/改过的 jar 返回 404）就跳过；网络错误只 `warn` 不中断——
/// 更新检测失败不该把整个模组页拖垮。
pub async fn check_updates(dir: &Path) -> Vec<UpdateInfo> {
    let listing = list(dir);
    let modrinth = crate::Modrinth::new();
    let mut out = Vec::new();
    for entry in listing.entries.iter().filter(|entry| entry.enabled) {
        let Some(sha1) = sha1_of(&dir.join(&entry.filename)) else {
            continue;
        };
        match modrinth.version_by_sha1(&sha1).await {
            Ok(Some(found)) if found.version != entry.version => out.push(UpdateInfo {
                filename: entry.filename.clone(),
                local_version: entry.version.clone(),
                latest_version: found.version,
                project_id: found.project_id,
            }),
            Ok(_) => {}
            Err(err) => tracing::warn!("查 {} 的源版本失败：{err}", entry.filename),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tapmc-manage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn toggle_round_trip_keeps_mtime_path() {
        let dir = tempdir();
        let jar = dir.join("a.jar");
        std::fs::write(&jar, b"x").unwrap();

        let disabled = set_enabled(&dir, "a.jar", false).unwrap();
        assert_eq!(disabled.file_name().unwrap(), "a.jar.disabled");
        assert!(!jar.exists());

        let enabled = set_enabled(&dir, "a.jar.disabled", true).unwrap();
        assert_eq!(enabled.file_name().unwrap(), "a.jar");
        assert!(jar.exists());

        // 重复设成同一状态不该报错，也不该改名。
        assert_eq!(set_enabled(&dir, "a.jar", true).unwrap(), jar);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_is_not_found() {
        let dir = tempdir();
        let err = set_enabled(&dir, "nope.jar", false).unwrap_err();
        assert!(matches!(err, ManageError::NotFound { .. }));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn path_traversal_is_rejected() {
        let dir = tempdir();
        for bad in ["../evil.jar", "sub/evil.jar", "..", ""] {
            assert!(matches!(remove(&dir, bad), Err(ManageError::BadName(_))));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn list_splits_enabled_and_disabled() {
        let dir = tempdir();
        std::fs::write(dir.join("b.jar"), b"x").unwrap();
        std::fs::write(dir.join("a.jar.disabled"), b"x").unwrap();
        std::fs::write(dir.join("readme.txt"), b"x").unwrap();

        let listing = list(&dir);
        // 两个 jar 都解析不出元数据（内容不是 zip），所以失败列表有两条、entries 为空。
        assert!(listing.entries.is_empty());
        assert_eq!(listing.failed.len(), 2);
        assert_eq!(listing.ignored, 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}

//! 批量扫描 `mods/` 目录。
//!
//! 三条行为约定：
//!
//! 1. **单个文件失败不中断整批**（真实整合包里总有写错的 jar 元数据），
//!    失败进 `failed`，成功进 `mods` / `disabled`。
//! 2. **禁用态用后缀标记，不删文件**：`xxx.jar.disabled` 是 Forge/Fabric
//!    生态的通行做法，游戏不会加载它，用户随时能改回来。
//! 3. 目录不存在返回空报告而不是错误——新建实例还没装模组是正常状态。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::read_mod;

/// 禁用态后缀。
const DISABLED_SUFFIX: &str = ".disabled";

/// 一个解析失败的文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanFailure {
    /// 文件路径。
    pub path: PathBuf,
    /// 失败原因（人话）。
    pub error: String,
}

/// 一次扫描的结果。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReport {
    /// 启用态的模组。
    pub mods: Vec<crate::ModFile>,
    /// 禁用态的模组（`*.jar.disabled`）。
    pub disabled: Vec<crate::ModFile>,
    /// 解析失败的文件。
    pub failed: Vec<ScanFailure>,
    /// 不是 jar 也没被识别为禁用 jar 的文件数（`.txt`、`README` 等）。
    pub ignored: usize,
}

impl ScanReport {
    /// 尝试解析过的文件数（成功 + 失败）。
    #[must_use]
    pub fn attempted(&self) -> usize {
        self.mods.len() + self.disabled.len() + self.failed.len()
    }

    /// 解析成功率。没有可解析文件时按 1.0（空目录不算失败）。
    #[must_use]
    pub fn success_rate(&self) -> f64 {
        let attempted = self.attempted();
        if attempted == 0 {
            return 1.0;
        }
        f64::from(u32::try_from(self.mods.len() + self.disabled.len()).unwrap_or(u32::MAX))
            / f64::from(u32::try_from(attempted).unwrap_or(u32::MAX))
    }

    /// 全部模组 id（启用 + 禁用），用于依赖检查时把禁用也算「装了」。
    #[must_use]
    pub fn all_ids(&self) -> Vec<String> {
        self.mods
            .iter()
            .chain(self.disabled.iter())
            .flat_map(|item| item.all_ids.iter().cloned())
            .collect()
    }

    /// 按模组 id 找（先找启用态）。
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&crate::ModFile> {
        self.mods
            .iter()
            .find(|item| item.id == id || item.all_ids.iter().any(|other| other == id))
            .or_else(|| {
                self.disabled
                    .iter()
                    .find(|item| item.id == id || item.all_ids.iter().any(|other| other == id))
            })
    }

    /// 按文件名找（`jei-1.20.1.jar` 或 `jei-1.20.1.jar.disabled` 都认）。
    #[must_use]
    pub fn find_file(&self, file_name: &str) -> Option<&crate::ModFile> {
        self.mods
            .iter()
            .chain(self.disabled.iter())
            .find(|item| item.file_name() == file_name)
    }
}

/// 扫一个目录。
///
/// 目录不存在或读不了时返回空报告：调用方（CLI/GUI）据此显示「没有模组」，
/// 而不是弹一个用户无法处理的 IO 错误。
#[must_use]
pub fn scan_dir(dir: &Path) -> ScanReport {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return ScanReport::default();
    };
    let mut paths = Vec::new();
    let mut ignored = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            ignored += 1;
            continue;
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
            ignored += 1;
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        if name.ends_with(".jar") || name.ends_with(DISABLED_SUFFIX) {
            paths.push(path);
        } else {
            ignored += 1;
        }
    }
    let mut report = scan_files(paths);
    report.ignored = ignored;
    report
}

/// 扫一批文件（`scan_dir` 的实现主体，也供 GUI 指定单个文件时使用）。
#[must_use]
pub fn scan_files(paths: impl IntoIterator<Item = PathBuf>) -> ScanReport {
    let mut report = ScanReport::default();
    let mut sorted: Vec<PathBuf> = paths.into_iter().collect();
    // 排序让输出可复现（测试与 UI 都受益）。
    sorted.sort();
    for path in sorted {
        match read_mod(&path) {
            Ok(parsed) => {
                if is_disabled(&path) {
                    report.disabled.push(parsed);
                } else {
                    report.mods.push(parsed);
                }
            }
            Err(error) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %error,
                    "模组元数据解析失败，已跳过"
                );
                report.failed.push(ScanFailure {
                    path,
                    error: error.to_string(),
                });
            }
        }
    }
    report
}

/// 这个路径是不是禁用态。
#[must_use]
pub fn is_disabled(path: &Path) -> bool {
    path.file_name()
        .map(|name| {
            name.to_string_lossy()
                .to_lowercase()
                .ends_with(DISABLED_SUFFIX)
        })
        .unwrap_or(false)
}

/// 启用 → 禁用。返回新路径；已经是禁用态时原样返回。
#[must_use]
pub fn disabled_path(path: &Path) -> PathBuf {
    if is_disabled(path) {
        return path.to_path_buf();
    }
    let mut name = path.file_name().map(|n| n.to_owned()).unwrap_or_default();
    name.push(DISABLED_SUFFIX);
    path.with_file_name(name)
}

/// 禁用 → 启用。返回新路径；本来就是启用态时原样返回。
#[must_use]
pub fn enabled_path(path: &Path) -> PathBuf {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return path.to_path_buf();
    };
    if !name.to_lowercase().ends_with(DISABLED_SUFFIX) {
        return path.to_path_buf();
    }
    path.with_file_name(&name[..name.len() - DISABLED_SUFFIX.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tapmc-mods-scan-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn missing_dir_is_empty_report_not_error() {
        let report = scan_dir(Path::new("/definitely/not/a/real/mods/dir"));
        assert!(report.mods.is_empty());
        assert!(report.failed.is_empty());
        assert_eq!(report.attempted(), 0);
        assert!((report.success_rate() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn non_jar_files_are_ignored_not_failed() {
        let dir = temp_dir("ignore");
        std::fs::write(dir.join("notes.txt"), "hello").expect("写文件");
        std::fs::write(dir.join("broken.jar"), "not a zip").expect("写文件");
        let report = scan_dir(&dir);
        assert_eq!(report.ignored, 1, "txt 应被忽略");
        assert_eq!(
            report.attempted(),
            1,
            "坏 jar 要么解析成功要么进 failed，总之被处理"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_jar_does_not_abort_batch() {
        let dir = temp_dir("broken");
        std::fs::write(dir.join("a.jar"), "definitely not a zip").expect("写文件");
        std::fs::write(dir.join("b.jar"), "also not a zip").expect("写文件");
        let report = scan_dir(&dir);
        // `read_mod` 的 zip 失败会退化，但不管退不退化，两个文件都要被处理。
        assert_eq!(report.attempted(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn disabled_suffix_round_trip() {
        let path = Path::new("/tmp/mods/jei-1.20.1.jar");
        let off = disabled_path(path);
        assert_eq!(off, Path::new("/tmp/mods/jei-1.20.1.jar.disabled"));
        assert!(is_disabled(&off));
        assert_eq!(enabled_path(&off), path);
        assert_eq!(disabled_path(&off), off, "已是禁用态不应重复加后缀");
        assert_eq!(enabled_path(path), path, "已是启用态不应去掉扩展名");
    }
}

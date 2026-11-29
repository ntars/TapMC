//! 下载任务与断点续传的边车文件。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::hash::Hash;

/// 一个下载任务。
///
/// `dest` 是“最终文件”的路径；下载过程中真正的字节写在 `<dest>.part`，
/// 边车 `<dest>.part.json` 记录这份 part 属于哪个 URL、期望多大。
/// 只有校验通过才 rename 成 `dest`——半截文件永远不会以正式文件名出现，
/// 这样游戏/启动器任何时刻读到的都是完整文件（R-TAP-05 的下载侧对应）。
#[derive(Debug, Clone)]
pub struct DownloadTask {
    /// 主下载地址。
    pub url: String,
    /// 最终落地路径。
    pub dest: PathBuf,
    /// 期望摘要；`None` 表示不校验（仅限本地生成的文件）。
    pub hash: Option<Hash>,
    /// 期望大小；`None` 表示未知。
    pub size: Option<u64>,
    /// 备用地址，主地址连续失败后依次尝试。
    pub mirrors: Vec<String>,
}

impl DownloadTask {
    /// 最小任务：只有地址与目的地。
    #[must_use]
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            hash: None,
            size: None,
            mirrors: Vec::new(),
        }
    }

    /// 附带期望摘要。
    #[must_use]
    pub fn with_hash(mut self, hash: Hash) -> Self {
        self.hash = Some(hash);
        self
    }

    /// 附带期望大小。
    #[must_use]
    pub fn with_size(mut self, size: u64) -> Self {
        self.size = Some(size);
        self
    }

    /// 附带备用源。
    #[must_use]
    pub fn with_mirrors(mut self, mirrors: Vec<String>) -> Self {
        self.mirrors = mirrors;
        self
    }

    /// `<dest>.part`。
    #[must_use]
    pub fn part_path(&self) -> PathBuf {
        append_suffix(&self.dest, ".part")
    }

    /// `<dest>.part.json`。
    #[must_use]
    pub fn sidecar_path(&self) -> PathBuf {
        append_suffix(&self.dest, ".part.json")
    }

    /// 该 URL 的所有候选（主地址在前）。
    #[must_use]
    pub fn candidates(&self) -> Vec<&str> {
        std::iter::once(self.url.as_str())
            .chain(self.mirrors.iter().map(String::as_str))
            .collect()
    }
}

/// part 边车内容。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PartMeta {
    /// 这份 part 来自哪个 URL。URL 变了就不能续传（内容可能不是同一个文件）。
    pub url: String,
    /// 期望大小。
    pub expected_size: Option<u64>,
    /// 期望摘要（便于人肉排查）。
    pub expected_hash: Option<String>,
    /// 创建时间（unix 秒），用于“放太久的 part 直接丢掉”。
    pub created_unix: u64,
}

/// 在路径末尾追加后缀（保留原文件名，不做扩展名替换）。
#[must_use]
pub fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut raw = path.as_os_str().to_os_string();
    raw.push(suffix);
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_paths_keep_the_original_name() {
        let task = DownloadTask::new("https://example.invalid/a.jar", "/tmp/libraries/a.jar");
        assert_eq!(task.part_path(), PathBuf::from("/tmp/libraries/a.jar.part"));
        assert_eq!(
            task.sidecar_path(),
            PathBuf::from("/tmp/libraries/a.jar.part.json"),
            "边车必须与 part 相邻，清理时必须一起删"
        );
    }

    #[test]
    fn candidates_put_primary_first() {
        let task = DownloadTask::new("https://primary/x", "/tmp/x")
            .with_mirrors(vec!["https://m1/x".into(), "https://m2/x".into()]);
        assert_eq!(
            task.candidates(),
            vec!["https://primary/x", "https://m1/x", "https://m2/x"]
        );
    }

    #[test]
    fn suffix_appends_to_dotted_names() {
        assert_eq!(
            append_suffix(Path::new("1.20.1.json"), ".part"),
            PathBuf::from("1.20.1.json.part"),
            "不能把 .json 当扩展名替换掉"
        );
    }
}

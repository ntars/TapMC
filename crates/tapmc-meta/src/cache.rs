//! 三级缓存的磁盘层。
//!
//! 与网络逻辑分开，是为了让“断网命中缓存”可以被单测覆盖：
//! 这里只有读写与新鲜度判断，不碰 reqwest。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::MetaError;

/// 缓存根目录的封装。
///
/// 布局：
/// ```text
/// <dir>/
/// ├── version_manifest_v2.json        # + .fetched 侧车
/// └── versions/<version-id>.json      # + .fetched 侧车
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaCache {
    dir: PathBuf,
}

impl MetaCache {
    /// 用缓存根目录构造（不建目录，写入时才建）。
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// 缓存根目录。
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// manifest 缓存文件。
    #[must_use]
    pub fn manifest_path(&self) -> PathBuf {
        self.dir.join("version_manifest_v2.json")
    }

    /// 某个版本的 JSON 缓存文件。
    ///
    /// # Errors
    /// 版本 id 含路径分隔符时返回 [`MetaError::Cache`]。
    pub fn version_path(&self, version_id: &str) -> Result<PathBuf, MetaError> {
        if version_id.is_empty()
            || version_id.len() > 128
            || !version_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
        {
            return Err(MetaError::Cache {
                path: self.dir.join("versions").join(version_id),
                source: std::io::Error::new(std::io::ErrorKind::InvalidInput, "版本 id 含非法字符"),
            });
        }
        Ok(self.dir.join("versions").join(format!("{version_id}.json")))
    }

    /// 新鲜度侧车文件路径：`<file>.fetched`。
    #[must_use]
    pub fn fetched_at_path(path: &Path) -> PathBuf {
        let mut raw = path.as_os_str().to_owned();
        raw.push(".fetched");
        PathBuf::from(raw)
    }

    /// 读 JSON；文件不存在或内容损坏都返回 `None`。
    ///
    /// 故意不返回 `Result`：缓存坏了等价于没有缓存，调用方应静默重下，
    /// 而不是把“缓存文件第 3 个字节坏了”这种噪音抛给用户。
    #[must_use]
    pub fn read_json<T: DeserializeOwned>(&self, path: &Path) -> Option<T> {
        let raw = std::fs::read(path).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    /// 原子写 JSON，并刷新 `.fetched` 时间戳。
    ///
    /// 先写 `*.tmp` 再 rename：断电或并发时不会留下半个 JSON，
    /// 半截文件会被下一次 `read_json` 当成损坏缓存而重下，白白多一次请求。
    ///
    /// # Errors
    /// 目录创建、写临时文件、rename 任一失败。
    pub fn write_json<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), MetaError> {
        let bytes = serde_json::to_vec(value).map_err(|source| MetaError::Json {
            what: "缓存序列化",
            source,
        })?;
        self.write_bytes(path, &bytes)
    }

    /// 原子写字节，并刷新 `.fetched` 时间戳。
    ///
    /// # Errors
    /// 目录创建、写临时文件、rename 任一失败。
    pub fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<(), MetaError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| MetaError::Cache {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes).map_err(|source| MetaError::Cache {
            path: tmp.clone(),
            source,
        })?;
        std::fs::rename(&tmp, path).map_err(|source| MetaError::Cache {
            path: path.to_path_buf(),
            source,
        })?;
        let stamp = now_unix().to_string();
        let sidecar = Self::fetched_at_path(path);
        std::fs::write(&sidecar, stamp).map_err(|source| MetaError::Cache {
            path: sidecar,
            source,
        })?;
        Ok(())
    }

    /// 缓存文件的年龄（秒）。文件或侧车都不存在时返回 `None`。
    #[must_use]
    pub fn age_secs(&self, path: &Path) -> Option<u64> {
        let fetched = match std::fs::read_to_string(Self::fetched_at_path(path)) {
            Ok(raw) => raw.trim().parse::<u64>().ok()?,
            Err(_) => {
                // 侧车丢了就退回 mtime：老缓存不该因为少一个侧车就永久失效。
                let meta = std::fs::metadata(path).ok()?;
                let modified = meta.modified().ok()?;
                modified.duration_since(UNIX_EPOCH).ok()?.as_secs()
            }
        };
        Some(now_unix().saturating_sub(fetched))
    }

    /// 缓存是否仍在有效期内。
    #[must_use]
    pub fn is_fresh(&self, path: &Path, ttl_secs: u64) -> bool {
        self.age_secs(path).is_some_and(|age| age < ttl_secs)
    }

    /// 清空整个缓存目录（“清理缓存”按钮）。
    ///
    /// # Errors
    /// 目录存在但删除失败。
    pub fn clear(&self) -> Result<(), MetaError> {
        match std::fs::remove_dir_all(&self.dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(MetaError::Cache {
                path: self.dir.clone(),
                source,
            }),
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    struct TmpCache {
        cache: MetaCache,
    }

    impl TmpCache {
        fn new(tag: &str) -> Self {
            let nanos = now_unix() as u128 * 1_000_000_000 + std::process::id() as u128;
            let dir = std::env::temp_dir().join(format!("tapmc-meta-{tag}-{nanos}"));
            Self {
                cache: MetaCache::new(dir),
            }
        }
    }

    impl Drop for TmpCache {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.cache.dir());
        }
    }

    #[test]
    fn write_then_read_roundtrips() {
        let t = TmpCache::new("roundtrip");
        let path = t.cache.manifest_path();
        let mut map = BTreeMap::new();
        map.insert("id", "1.20.1");
        t.cache.write_json(&path, &map).expect("写入");
        let back: BTreeMap<String, String> = t.cache.read_json(&path).expect("读出");
        assert_eq!(back["id"], "1.20.1");
        assert!(
            MetaCache::fetched_at_path(&path).exists(),
            "必须写 .fetched 侧车，否则新鲜度只能靠 mtime"
        );
    }

    #[test]
    fn missing_or_corrupt_cache_reads_as_none() {
        let t = TmpCache::new("corrupt");
        assert!(t
            .cache
            .read_json::<BTreeMap<String, String>>(&t.cache.manifest_path())
            .is_none());
        let path = t.cache.manifest_path();
        t.cache
            .write_bytes(&path, b"{ this is not json")
            .expect("写入");
        assert!(
            t.cache
                .read_json::<BTreeMap<String, String>>(&path)
                .is_none(),
            "损坏缓存必须静默当没有"
        );
    }

    #[test]
    fn freshness_honours_ttl() {
        let t = TmpCache::new("ttl");
        let path = t.cache.manifest_path();
        t.cache.write_bytes(&path, b"{}").expect("写入");
        assert!(t.cache.is_fresh(&path, 60), "刚写入的缓存是新鲜的");
        assert!(!t.cache.is_fresh(&path, 0), "ttl=0 时任何缓存都已过期");
        assert!(t.cache.age_secs(&path).is_some());
    }

    #[test]
    fn version_path_rejects_traversal() {
        let t = TmpCache::new("traversal");
        assert!(t.cache.version_path("1.20.1").is_ok());
        assert!(t.cache.version_path("../etc/passwd").is_err());
        assert!(t.cache.version_path("a/b").is_err());
        assert!(t.cache.version_path("").is_err());
    }

    #[test]
    fn clear_is_idempotent() {
        let t = TmpCache::new("clear");
        t.cache
            .write_bytes(&t.cache.manifest_path(), b"{}")
            .expect("写入");
        t.cache.clear().expect("首次清理");
        t.cache.clear().expect("再次清理应无害");
        assert!(!t.cache.dir().exists());
    }
}

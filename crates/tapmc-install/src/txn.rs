//! 事务性文件操作（R-TAP-05）。
//!
//! 规矩只有三条：
//! 1. 在 `<root>/.txn/<uuid>/` 下把结果完整做出来；
//! 2. 全做成功才 `rename` 到目标位置；
//! 3. 任一步失败就把 `.txn/<uuid>/` 删掉，目标位置保持原样。
//!
//! `rename` 在同一文件系统内是原子的，所以 `.txn/` 必须与目标同在 `<root>` 下
//! （见 `tapmc_paths::Root::txn_dir` 的注释）。

use std::path::{Path, PathBuf};

use tapmc_paths::Root;

use crate::InstallError;

/// 一次事务。
///
/// 没 `commit` 就 `drop` 时自动删暂存目录——这是“失败 = 什么都没发生”的兜底，
/// 调用方不需要写 `catch` 去清理。
pub struct Transaction {
    dir: PathBuf,
    committed: bool,
}

impl Transaction {
    /// 开一个事务。
    pub fn begin(root: &Root) -> Result<Self, InstallError> {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dir = root.txn_slot(&id);
        std::fs::create_dir_all(&dir).map_err(|source| InstallError::Io {
            path: dir.clone(),
            source,
        })?;
        Ok(Self {
            dir,
            committed: false,
        })
    }

    /// 暂存目录。
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 在暂存区写一个文件（自动建父目录）。
    pub fn write(&self, relative: &Path, bytes: &[u8]) -> Result<PathBuf, InstallError> {
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::write(&path, bytes).map_err(|source| InstallError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    /// 把暂存区里的一个文件原子替换到 `target`。
    pub fn commit_file(&mut self, relative: &Path, target: &Path) -> Result<(), InstallError> {
        let staged = self.dir.join(relative);
        if !staged.is_file() {
            return Err(InstallError::Txn {
                what: format!("{} 不在暂存区", staged.display()),
            });
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        // Windows 上 rename 到已存在的文件会失败，先删。这是唯一一处
        // 「先删后改名」的不原子窗口，但因为写的是自己的配置文件、
        // 且失败后果是“配置缺一次”，可以接受。
        if target.exists() {
            std::fs::remove_file(target).map_err(|source| InstallError::Io {
                path: target.to_path_buf(),
                source,
            })?;
        }
        std::fs::rename(&staged, target).map_err(|source| InstallError::Io {
            path: target.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    /// 把整个暂存目录搬到 `target`。`target` 必须不存在。
    pub fn commit_dir(mut self, target: &Path) -> Result<(), InstallError> {
        if target.exists() {
            return Err(InstallError::Txn {
                what: format!("目标已存在：{}", target.display()),
            });
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::rename(&self.dir, target).map_err(|source| InstallError::Io {
            path: target.to_path_buf(),
            source,
        })?;
        self.committed = true;
        Ok(())
    }

    /// 显式放弃（等价于 drop，但能给出返回值的语义）。
    pub fn rollback(self) {}
}

impl Drop for Transaction {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if self.dir.exists() {
            if let Err(err) = std::fs::remove_dir_all(&self.dir) {
                tracing::warn!(dir = %self.dir.display(), error = %err, "清理事务目录失败");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("tapmc-txn-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建根目录");
        Root::new(dir)
    }

    #[test]
    fn commit_file_replaces_target_atomically() {
        let root = temp_root("commit");
        let target = root.path().join("instances/test/instance.json");
        std::fs::create_dir_all(target.parent().expect("父目录")).expect("建目录");
        std::fs::write(&target, b"old").expect("写旧文件");

        let mut txn = Transaction::begin(&root).expect("开事务");
        txn.write(Path::new("instance.json"), b"new")
            .expect("写暂存");
        assert!(txn.dir().exists());
        txn.commit_file(Path::new("instance.json"), &target)
            .expect("提交");

        assert_eq!(std::fs::read(&target).expect("读"), b"new");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn dropping_without_commit_leaves_target_untouched() {
        let root = temp_root("drop");
        let target = root.path().join("keep.txt");
        std::fs::write(&target, b"original").expect("写");

        {
            let txn = Transaction::begin(&root).expect("开事务");
            txn.write(Path::new("junk.txt"), b"half-done").expect("写");
            assert!(txn.dir().exists());
        }

        assert_eq!(std::fs::read(&target).expect("读"), b"original");
        assert!(
            std::fs::read_dir(root.txn_dir())
                .expect("读 txn")
                .next()
                .is_none(),
            "drop 必须把暂存目录清干净"
        );
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn commit_dir_refuses_existing_target() {
        let root = temp_root("dir");
        let target = root.path().join("versions/1.20.1");
        std::fs::create_dir_all(&target).expect("建目标");

        let txn = Transaction::begin(&root).expect("开事务");
        txn.write(Path::new("a.txt"), b"a").expect("写");
        let err = txn.commit_dir(&target).expect_err("必须拒绝覆盖");
        assert!(matches!(err, InstallError::Txn { .. }), "{err}");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn txn_dir_lives_under_root() {
        let root = temp_root("under");
        let txn = Transaction::begin(&root).expect("开事务");
        assert!(
            txn.dir().starts_with(root.path()),
            "暂存区必须在 root 下，跨文件系统 rename 不原子"
        );
        let _ = std::fs::remove_dir_all(root.path());
    }
}

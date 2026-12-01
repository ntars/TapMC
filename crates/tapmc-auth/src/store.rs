//! `accounts/` 目录的落盘：一个账户一个 JSON，**只写非敏感字段**。
//!
//! 文件本身是 0600：UUID 与邮箱/用户名也算个人信息，没必要让同机其它用户读。
//! token 不在这里——它在系统钥匙串（[`crate::secret`]），键是账户 id。

use std::io::Write;
use std::path::PathBuf;

use tapmc_paths::Root;

use crate::{Account, AuthError};

/// 账户文件路径：`<root>/accounts/<id>.json`。
#[must_use]
pub fn account_path(root: &Root, id: &str) -> PathBuf {
    root.accounts().join(format!("{id}.json"))
}

/// 原子写一个账户文件。
///
/// 先写 `.tmp` 再 rename：掉电或崩溃时不会留下半个 JSON，下一个进程读到的要么是
/// 旧文件、要么是新文件。账户列表读失败会让用户以为「账号丢了」。
pub fn save_account(root: &Root, account: &Account) -> Result<PathBuf, AuthError> {
    let dir = root.accounts();
    std::fs::create_dir_all(&dir).map_err(|source| AuthError::Io {
        path: dir.clone(),
        source,
    })?;

    let path = account_path(root, &account.id);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(account).map_err(|e| AuthError::Json(e.to_string()))?;

    {
        let mut file = std::fs::File::create(&tmp).map_err(|source| AuthError::Io {
            path: tmp.clone(),
            source,
        })?;
        file.write_all(text.as_bytes())
            .map_err(|source| AuthError::Io {
                path: tmp.clone(),
                source,
            })?;
        // 落盘后再 rename，否则断电时 rename 可能先于内容可见。
        file.sync_all().map_err(|source| AuthError::Io {
            path: tmp.clone(),
            source,
        })?;
    }

    restrict_permissions(&tmp)?;
    std::fs::rename(&tmp, &path).map_err(|source| AuthError::Io {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

/// 读目录下所有账户。坏文件跳过并记下来，不让一个手改坏的文件拖垮整个列表。
#[must_use]
pub fn load_all(root: &Root) -> (Vec<Account>, Vec<(String, String)>) {
    let dir = root.accounts();
    let mut accounts = Vec::new();
    let mut failed = Vec::new();

    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (accounts, failed);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
            .to_owned();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Account>(&text) {
                Ok(account) => accounts.push(account),
                Err(err) => failed.push((name, err.to_string())),
            },
            Err(err) => failed.push((name, err.to_string())),
        }
    }
    accounts.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
    (accounts, failed)
}

/// 删除账户文件（幂等）。
pub fn delete_account(root: &Root, id: &str) -> Result<(), AuthError> {
    let path = account_path(root, id);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(AuthError::Io { path, source }),
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &std::path::Path) -> Result<(), AuthError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|source| {
        AuthError::Io {
            path: path.to_path_buf(),
            source,
        }
    })
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &std::path::Path) -> Result<(), AuthError> {
    // Windows 上用 ACL 才严格；账户文件里没有 token，这里不做额外处理。
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("tapmc-auth-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Root::new(dir)
    }

    #[test]
    fn save_then_load_round_trip() {
        let root = temp_root("store");
        let account = Account::offline("Steve");
        let path = save_account(&root, &account).expect("写账户");
        assert!(path.is_file());
        assert_eq!(path, account_path(&root, "offline-Steve"));
        assert!(
            !path.with_extension("json.tmp").exists(),
            "不该留下临时文件"
        );

        let (accounts, failed) = load_all(&root);
        assert!(failed.is_empty());
        assert_eq!(accounts, vec![account]);
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[cfg(unix)]
    #[test]
    fn account_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root("perm");
        let path = save_account(&root, &Account::offline("Alex")).expect("写账户");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn broken_file_is_reported_not_fatal() {
        let root = temp_root("broken");
        std::fs::create_dir_all(root.accounts()).unwrap();
        std::fs::write(root.accounts().join("bad.json"), "{not json").unwrap();
        save_account(&root, &Account::offline("Herobrine")).unwrap();

        let (accounts, failed) = load_all(&root);
        assert_eq!(accounts.len(), 1);
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, "bad.json");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn delete_is_idempotent() {
        let root = temp_root("delete");
        save_account(&root, &Account::offline("Notch")).unwrap();
        delete_account(&root, "offline-Notch").unwrap();
        delete_account(&root, "offline-Notch").unwrap();
        assert!(load_all(&root).0.is_empty());
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn account_json_has_no_token_fields() {
        let root = temp_root("shape");
        let path = save_account(&root, &Account::offline("Steve")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("access"), "账户文件里不许出现 token：{text}");
        assert!(!text.contains("refresh"));
        let _ = std::fs::remove_dir_all(root.path());
    }
}

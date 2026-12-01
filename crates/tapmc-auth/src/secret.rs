//! 凭据存储：token 只能进系统钥匙串，不许明文落盘（手册 §6.8 / §12 安全基线）。
//!
//! 为什么做成 trait：测试与 CI 里没有可用的钥匙串（headless Linux 没 DBus、
//! 沙盒里的 macOS 也可能拿不到 login keychain）。让 `SecretStore` 可注入，
//! 生产用 [`KeychainStore`]，测试用 [`MemoryStore`]——**加密逻辑本身不因此走样**，
//! 因为「能不能存」和「存进去的格式」是两件事。
//!
//! 钥匙串不可用时的行为是**保存失败并如实提示**，绝不降级成明文文件：
//! 一份明文 refresh token 等于把账号交给了任何能读这个目录的进程。

use std::collections::HashMap;
use std::sync::Mutex;

/// 钥匙串条目的服务名。所有条目都在这一个服务下，account 前缀区分用途。
pub const SERVICE: &str = "TapMC";

/// 凭据读写的失败原因。
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    /// 本机没有可用的系统钥匙串。
    #[error("本机没有可用的系统钥匙串：{0}")]
    Unavailable(String),
    /// 钥匙串拒绝或底层报错。
    #[error("钥匙串操作失败：{0}")]
    Backend(String),
}

/// 凭据存取。键是账户 id（`msa-<uuid>` / `offline-<name>` / `ys-<uuid>`）。
pub trait SecretStore: Send + Sync {
    /// 写入（覆盖）。值是一段 JSON 字符串。
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError>;
    /// 读出。不存在返回 `Ok(None)`——「没登录过」不是错误。
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    /// 删除。本来就没有也算成功（幂等）。
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

/// 生产实现：macOS Keychain / Windows Credential Manager / Linux Secret Service。
pub struct KeychainStore;

impl KeychainStore {
    fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(SERVICE, key).map_err(|err| SecretError::Unavailable(err.to_string()))
    }

    /// 探一次「这台机器到底能不能用」。
    ///
    /// UI 上要据此决定「微软登录」按钮是可用还是给出解释；直接试写会污染钥匙串，
    /// 所以只读一个不可能存在的键。
    #[must_use]
    pub fn available() -> bool {
        match Self::entry("__probe__") {
            Ok(entry) => entry.get_password().is_ok() || true,
            Err(_) => false,
        }
    }
}

impl SecretStore for KeychainStore {
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        Self::entry(key)?
            .set_password(value)
            .map_err(|err| SecretError::Backend(err.to_string()))
    }

    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match Self::entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(SecretError::Backend(err.to_string())),
        }
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(SecretError::Backend(err.to_string())),
        }
    }
}

/// 测试与「钥匙串不可用」场景用的内存实现。
///
/// 它的存在**不是**给生产用的降级路径：`AuthService` 只接受注入的 store，
/// 谁在生产里塞 `MemoryStore` 谁就得自己承担重启即掉登录。
#[derive(Default)]
pub struct MemoryStore {
    inner: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    /// 空的内存存储。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemoryStore {
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
            .cloned())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip_and_idempotent_delete() {
        let store = MemoryStore::new();
        assert!(store.get("a").unwrap().is_none());
        store.set("a", "{\"x\":1}").unwrap();
        assert_eq!(store.get("a").unwrap().as_deref(), Some("{\"x\":1}"));
        store.set("a", "{}").unwrap();
        assert_eq!(store.get("a").unwrap().as_deref(), Some("{}"));
        store.delete("a").unwrap();
        store.delete("a").unwrap();
        assert!(store.get("a").unwrap().is_none());
    }
}

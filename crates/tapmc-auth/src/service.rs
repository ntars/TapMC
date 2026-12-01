//! 编排层：把「登录流程」「账户文件」「钥匙串」三件事拼在一起。
//!
//! 上层（FFI / CLI / UI）只需要这一层：给一个账户、要一份能启动的 token。
//! 刷新策略也只在这里——否则每个调用点都会写一遍「先看过期没有」，然后漏掉一处。

use tapmc_paths::Root;

use crate::microsoft::{DeviceCode, DevicePoll, MsClient, DEFAULT_CLIENT_ID};
use crate::store;
use crate::yggdrasil::YggdrasilClient;
use crate::{Account, AccountKind, AuthError, SecretStore, Tokens};

/// 生产用组合：系统钥匙串。
pub type SystemAuth = AuthService<crate::KeychainStore>;

/// 账户服务。
pub struct AuthService<S: SecretStore> {
    root: Root,
    secrets: S,
    ms: MsClient,
    ygg: YggdrasilClient,
}

impl<S: SecretStore> AuthService<S> {
    /// 用内置 Client ID 构造。
    #[must_use]
    pub fn new(root: &Root, secrets: S) -> Self {
        Self::with_client_id(root, secrets, DEFAULT_CLIENT_ID)
    }

    /// 指定 Client ID（开发期用自己的未过审 ID）。
    #[must_use]
    pub fn with_client_id(root: &Root, secrets: S, client_id: impl Into<String>) -> Self {
        Self {
            root: root.clone(),
            secrets,
            ms: MsClient::new(client_id),
            ygg: YggdrasilClient::default(),
        }
    }

    /// 换掉微软端点（测试用）。
    #[must_use]
    pub fn with_ms_client(mut self, ms: MsClient) -> Self {
        self.ms = ms;
        self
    }

    /// 已保存的账户（按创建时间排序）+ 读不出来的文件。
    #[must_use]
    pub fn list(&self) -> (Vec<Account>, Vec<(String, String)>) {
        store::load_all(&self.root)
    }

    /// 按 id 找一个账户。
    #[must_use]
    pub fn find(&self, id: &str) -> Option<Account> {
        store::load_all(&self.root)
            .0
            .into_iter()
            .find(|a| a.id == id)
    }

    /// 读一个账户的 token。没有登录过返回 `Ok(None)`。
    pub fn tokens(&self, id: &str) -> Result<Option<Tokens>, AuthError> {
        match self.secrets.get(&secret_key(id))? {
            Some(text) => serde_json::from_str(&text)
                .map(Some)
                .map_err(|err| AuthError::Json(err.to_string())),
            None => Ok(None),
        }
    }

    /// 离线账户：纯本地生成，不需要网络，也没有 token。
    pub fn login_offline(&self, name: &str) -> Result<Account, AuthError> {
        let account = Account::offline(name);
        store::save_account(&self.root, &account)?;
        tracing::info!(account = %account.id, name = %account.name, "offline account created");
        Ok(account)
    }

    /// 微软登录第 1 步。
    pub async fn device_start(&self) -> Result<DeviceCode, AuthError> {
        self.ms.start_device_code().await
    }

    /// 微软登录第 2 步：轮询一次。
    pub async fn device_poll(&self, device_code: &str) -> Result<DevicePoll, AuthError> {
        self.ms.poll(device_code).await
    }

    /// 微软登录收尾：拿 MSA token 换 Minecraft token + profile，落盘。
    ///
    /// `msa` 是轮询拿到的那份（含 refresh token）——它必须和 Minecraft token 一起存，
    /// 否则 24 小时后用户就得重新输一次验证码。
    pub async fn finish_microsoft(&self, msa: &Tokens) -> Result<Account, AuthError> {
        let (mut mc_tokens, profile) = self.ms.complete_login(&msa.access).await?;
        mc_tokens.refresh = msa.refresh.clone();

        let account = Account {
            id: format!("msa-{}", profile.id),
            name: profile.name,
            uuid: crate::yggdrasil::dash_uuid(&profile.id),
            kind: AccountKind::Microsoft,
            server_url: None,
            created_at: crate::now_rfc3339(),
        };
        self.store_session(&account, &mc_tokens)?;
        tracing::info!(account = %account.id, name = %account.name, "microsoft login finished");
        Ok(account)
    }

    /// 第三方服登录（用户名 + 密码），成功后落盘。
    pub async fn login_yggdrasil(
        &self,
        server: &str,
        username: &str,
        password: &str,
    ) -> Result<Account, AuthError> {
        let session = self.ygg.authenticate(server, username, password).await?;
        let account = YggdrasilClient::to_account(&session);
        self.store_session(&account, &session.tokens)?;
        tracing::info!(account = %account.id, server = %session.server, "yggdrasil login finished");
        Ok(account)
    }

    /// 写账户文件 + 把 token 放进钥匙串。
    ///
    /// 顺序是「先钥匙串、后文件」：如果写文件失败，最坏情况是钥匙串里多一条没人引用的
    /// 记录（无害）；反过来则是「文件里有账户、点启动却拿不到 token」，用户看到的是
    /// 「登录失败」，但界面上明明有这个人。
    pub fn store_session(&self, account: &Account, tokens: &Tokens) -> Result<(), AuthError> {
        let text = serde_json::to_string(tokens).map_err(|e| AuthError::Json(e.to_string()))?;
        self.secrets.set(&secret_key(&account.id), &text)?;
        store::save_account(&self.root, account)?;
        Ok(())
    }

    /// 删除账户：文件与钥匙串都清掉。
    pub fn remove(&self, id: &str) -> Result<(), AuthError> {
        store::delete_account(&self.root, id)?;
        self.secrets.delete(&secret_key(id))?;
        Ok(())
    }

    /// 拿到一份**现在能用**的 token。过期的会自动刷新并写回。
    ///
    /// 离线账户返回空 token（启动参数里会变成 `"0"`）。
    pub async fn ensure_tokens(&self, account: &Account) -> Result<Tokens, AuthError> {
        if account.kind == AccountKind::Offline {
            return Ok(Tokens::default());
        }

        let existing = self.tokens(&account.id)?.ok_or(AuthError::RefreshExpired)?;

        match account.kind {
            AccountKind::Microsoft => {
                if !existing.is_expired(crate::now_unix()) {
                    return Ok(existing);
                }
                let refresh = existing
                    .refresh
                    .as_deref()
                    .ok_or(AuthError::RefreshExpired)?;
                let fresh = self.ms.refresh(refresh).await?;
                self.store_session(account, &fresh)?;
                tracing::info!(account = %account.id, "microsoft token refreshed");
                Ok(fresh)
            }
            AccountKind::Yggdrasil => {
                let server = account
                    .server_url
                    .as_deref()
                    .ok_or(AuthError::RefreshExpired)?;
                if self.ygg.validate(server, &existing).await? {
                    return Ok(existing);
                }
                let session = self
                    .ygg
                    .refresh(
                        server,
                        &existing,
                        &crate::offline::uuid_undashed(&account.uuid),
                    )
                    .await?;
                self.store_session(account, &session.tokens)?;
                tracing::info!(account = %account.id, "yggdrasil token refreshed");
                Ok(session.tokens)
            }
            AccountKind::Offline => Ok(Tokens::default()),
        }
    }
}

/// 钥匙串里的键名。加前缀是为了和同服务下的其它条目区分。
fn secret_key(id: &str) -> String {
    format!("account.{id}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryStore;

    fn temp_root(tag: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("tapmc-auth-svc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Root::new(dir)
    }

    #[test]
    fn offline_login_round_trip_without_tokens() {
        let root = temp_root("offline");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = service.login_offline("Steve").expect("离线登录");

        let (accounts, failed) = service.list();
        assert!(failed.is_empty());
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].id, account.id);
        assert!(service.tokens(&account.id).unwrap().is_none());
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[tokio::test]
    async fn offline_ensure_tokens_is_empty_and_offline_safe() {
        let root = temp_root("offline-ensure");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = service.login_offline("Alex").unwrap();
        let tokens = service.ensure_tokens(&account).await.unwrap();
        assert_eq!(tokens.for_launch(), "0");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn store_session_puts_tokens_in_secret_store_only() {
        let root = temp_root("session");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = Account {
            id: "msa-abc".to_owned(),
            name: "Notch".to_owned(),
            uuid: crate::offline_uuid("Notch"),
            kind: AccountKind::Microsoft,
            server_url: None,
            created_at: crate::now_rfc3339(),
        };
        let tokens = Tokens {
            access: "mc-access".to_owned(),
            refresh: Some("msa-refresh".to_owned()),
            expires_at: Some(crate::now_unix() + 3600),
            client_token: None,
        };
        service.store_session(&account, &tokens).unwrap();

        // 文件里没有 token。
        let text = std::fs::read_to_string(store::account_path(&root, "msa-abc")).unwrap();
        assert!(!text.contains("mc-access"));
        // 钥匙串里有。
        let read = service.tokens("msa-abc").unwrap().unwrap();
        assert_eq!(read, tokens);
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn remove_clears_both_file_and_secret() {
        let root = temp_root("remove");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = service.login_offline("Herobrine").unwrap();
        service
            .store_session(
                &account,
                &Tokens {
                    access: "x".to_owned(),
                    ..Tokens::default()
                },
            )
            .unwrap();
        service.remove(&account.id).unwrap();
        assert!(service.list().0.is_empty());
        assert!(service.tokens(&account.id).unwrap().is_none());
        // 再删一次也不炸。
        service.remove(&account.id).unwrap();
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[tokio::test]
    async fn microsoft_without_tokens_asks_for_relogin() {
        let root = temp_root("no-token");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = Account {
            id: "msa-nope".to_owned(),
            name: "Ghost".to_owned(),
            uuid: crate::offline_uuid("Ghost"),
            kind: AccountKind::Microsoft,
            server_url: None,
            created_at: crate::now_rfc3339(),
        };
        let err = service.ensure_tokens(&account).await.unwrap_err();
        assert!(matches!(err, AuthError::RefreshExpired), "实际：{err}");
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[tokio::test]
    async fn fresh_microsoft_token_is_used_without_network() {
        let root = temp_root("fresh");
        let service = AuthService::new(&root, MemoryStore::new());
        let account = Account {
            id: "msa-fresh".to_owned(),
            name: "Fresh".to_owned(),
            uuid: crate::offline_uuid("Fresh"),
            kind: AccountKind::Microsoft,
            server_url: None,
            created_at: crate::now_rfc3339(),
        };
        let tokens = Tokens {
            access: "still-good".to_owned(),
            refresh: Some("r".to_owned()),
            expires_at: Some(crate::now_unix() + 3600),
            client_token: None,
        };
        service.store_session(&account, &tokens).unwrap();
        let got = service.ensure_tokens(&account).await.unwrap();
        assert_eq!(got.access, "still-good");
        let _ = std::fs::remove_dir_all(root.path());
    }
}

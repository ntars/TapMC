//! 账户的 FFI 出口：列表、离线登录、设备码登录、第三方服登录、删除、设为当前。
//!
//! 这一层只做搬运与错误信息整形；流程本身在 `tapmc-auth` 里（那边有本地假服务端
//! 跑通的完整链路测试）。**密钥不进 Dart**——Dart 只拿 `has_tokens` 与 `current`，
//! token 在 Rust 侧用完就扔，不进 Dart 堆。
//!
//! 「当前账户」存在设置文件里（`account_id`），这样重启之后启动按钮知道该用谁。

use std::sync::OnceLock;

use anyhow::{Context, Result};
use tapmc_auth::microsoft::{DeviceCode, DevicePoll};
use tapmc_auth::{Account, AccountKind, AuthService, KeychainStore};

use crate::api::game::{base_root, load, open_root};

/// 进程内单例。`AuthService` 里有个 reqwest 连接池，每次调用重建会丢掉 keep-alive。
fn service() -> Result<&'static AuthService<KeychainStore>> {
    static SERVICE: OnceLock<AuthService<KeychainStore>> = OnceLock::new();
    if let Some(service) = SERVICE.get() {
        return Ok(service);
    }
    let base = base_root()?;
    let service = AuthService::new(&base, KeychainStore);
    // 并发首次调用时只保留先到的那个，后到的丢弃——两个实例等价，没有副作用。
    let _ = SERVICE.set(service);
    Ok(SERVICE.get().expect("刚刚设置过"))
}

/// 账户一行。
pub struct AccountRow {
    /// 本地 id。
    pub id: String,
    /// 游戏内名字。
    pub name: String,
    /// 带横线 UUID。
    pub uuid: String,
    /// `microsoft` / `offline` / `yggdrasil`。
    pub kind: String,
    /// 第三方认证服地址。
    pub server_url: Option<String>,
    /// 创建时间（RFC 3339）。
    pub created_at: String,
    /// 钥匙串里有没有这个账户的 token。
    pub has_tokens: bool,
    /// 是不是当前选中的账户。
    pub current: bool,
}

/// 设备码（第 1 步的返回值）。
pub struct DeviceCodeRow {
    /// 轮询用长串。
    pub device_code: String,
    /// 给用户输的短码。
    pub user_code: String,
    /// 输码网址。
    pub verification_uri: String,
    /// 有效期（秒）。
    pub expires_in: i64,
    /// 轮询间隔（秒）。
    pub interval: i64,
    /// 服务端整句提示。
    pub message: String,
}

/// 轮询结果的种类。
pub enum PollKind {
    /// 授权完成，`account` 里是登录好的账户。
    Authorized,
    /// 还没授权。
    Pending,
    /// 轮询太快。
    SlowDown,
    /// 用户拒绝。
    Declined,
    /// 设备码过期。
    Expired,
}

/// 一次轮询的结果。
pub struct PollRow {
    /// 结果种类。
    pub kind: PollKind,
    /// `Authorized` 时给出的账户。
    pub account: Option<AccountRow>,
    /// 给人看的一句话（失败时）。
    pub detail: String,
}

/// 本机有没有可用的系统钥匙串。没有的话微软/第三方服登录存不住，只能离线。
pub fn auth_keychain_available() -> bool {
    KeychainStore::available()
}

fn current_account_id() -> Option<String> {
    let base = base_root().ok()?;
    tapmc_settings::load(&base).account_id
}

fn to_row(account: &Account, current: Option<&str>) -> AccountRow {
    let has_tokens = service()
        .ok()
        .and_then(|s| s.tokens(&account.id).ok().flatten())
        .is_some();
    AccountRow {
        id: account.id.clone(),
        name: account.name.clone(),
        uuid: account.uuid.clone(),
        kind: match account.kind {
            AccountKind::Microsoft => "microsoft",
            AccountKind::Offline => "offline",
            AccountKind::Yggdrasil => "yggdrasil",
        }
        .to_owned(),
        server_url: account.server_url.clone(),
        created_at: account.created_at.clone(),
        has_tokens,
        current: current == Some(account.id.as_str()),
    }
}

/// 列出账户。坏文件不阻断列表，错误通过 `failed` 返回给界面提示。
pub fn accounts_list() -> Result<Vec<AccountRow>> {
    let service = service()?;
    let current = current_account_id();
    let (accounts, failed) = service.list();
    for (file, error) in &failed {
        tracing::warn!(file = %file, error = %error, "account file unreadable");
    }
    Ok(accounts
        .iter()
        .map(|a| to_row(a, current.as_deref()))
        .collect())
}

/// 当前账户（设置里选中且文件还在的那个）。
pub fn account_current() -> Result<Option<AccountRow>> {
    let Some(id) = current_account_id() else {
        return Ok(None);
    };
    let service = service()?;
    Ok(service.find(&id).map(|a| to_row(&a, Some(id.as_str()))))
}

/// 离线登录：只输名字，本地生成 UUID。
pub fn auth_login_offline(name: String) -> Result<AccountRow> {
    let service = service()?;
    let account = service
        .login_offline(&name)
        .map_err(|err| anyhow::anyhow!("{}：{}", err, err.advice()))?;
    Ok(to_row(&account, current_account_id().as_deref()))
}

/// 第三方认证服登录（用户名 + 密码，密码不落盘、不过 Dart 之外的地方）。
pub async fn auth_login_yggdrasil(
    server: String,
    username: String,
    password: String,
) -> Result<AccountRow> {
    let service = service()?;
    let account = service
        .login_yggdrasil(&server, &username, &password)
        .await
        .map_err(|err| anyhow::anyhow!("{}：{}", err, err.advice()))?;
    Ok(to_row(&account, current_account_id().as_deref()))
}

/// 微软登录第 1 步：申请设备码。
pub async fn auth_device_start() -> Result<DeviceCodeRow> {
    let service = service()?;
    let code: DeviceCode = service
        .device_start()
        .await
        .map_err(|err| anyhow::anyhow!("{}：{}", err, err.advice()))?;
    Ok(DeviceCodeRow {
        device_code: code.device_code,
        user_code: code.user_code,
        verification_uri: code.verification_uri,
        expires_in: code.expires_in,
        interval: code.interval,
        message: code.message,
    })
}

/// 微软登录第 2 步：轮询一次。由 Dart 侧按 `interval` 排程，不在 Rust 里 sleep。
pub async fn auth_device_poll(device_code: String) -> Result<PollRow> {
    let service = service()?;
    match service.device_poll(&device_code).await {
        Ok(DevicePoll::Authorized(msa)) => {
            let account = service
                .finish_microsoft(&msa)
                .await
                .map_err(|err| anyhow::anyhow!("{}：{}", err, err.advice()))?;
            Ok(PollRow {
                kind: PollKind::Authorized,
                account: Some(to_row(&account, current_account_id().as_deref())),
                detail: String::new(),
            })
        }
        Ok(DevicePoll::Pending) => Ok(PollRow {
            kind: PollKind::Pending,
            account: None,
            detail: String::new(),
        }),
        Ok(DevicePoll::SlowDown) => Ok(PollRow {
            kind: PollKind::SlowDown,
            account: None,
            detail: "轮询太快，稍后再试".to_owned(),
        }),
        Ok(DevicePoll::Declined) => Ok(PollRow {
            kind: PollKind::Declined,
            account: None,
            detail: "你拒绝了授权".to_owned(),
        }),
        Ok(DevicePoll::Expired) => Ok(PollRow {
            kind: PollKind::Expired,
            account: None,
            detail: "验证码过期了，重新开始登录".to_owned(),
        }),
        Err(err) => Ok(PollRow {
            kind: PollKind::Expired,
            account: None,
            detail: format!("{err}：{}", err.advice()),
        }),
    }
}

/// 删除账户（文件 + 钥匙串）。当前账户被删掉时顺手清空设置里的选择。
pub fn auth_remove(id: String) -> Result<()> {
    let service = service()?;
    service
        .remove(&id)
        .map_err(|err| anyhow::anyhow!("{}：{}", err, err.advice()))?;
    if current_account_id().as_deref() == Some(id.as_str()) {
        let base = base_root()?;
        let mut settings = tapmc_settings::load(&base);
        settings.account_id = None;
        tapmc_settings::save(&base, &settings).context("清空当前账户失败")?;
    }
    Ok(())
}

/// 设为当前账户。`None` = 清空（回到离线，用户名取实例名）。
pub fn auth_set_current(id: Option<String>) -> Result<()> {
    let base = base_root()?;
    if let Some(id) = id.as_deref() {
        service()?
            .find(id)
            .with_context(|| format!("账户 {id} 不在列表里"))?;
    }
    let mut settings = tapmc_settings::load(&base);
    settings.account_id = id;
    tapmc_settings::save(&base, &settings).context("保存当前账户失败")?;
    Ok(())
}

/// 启动时解析「用谁跑」：能拿到有效 token 就用账户，否则退回实例名的离线身份。
///
/// 这里**故意不报错**：登录过期不该让「打开游戏」变成不可用。用户会看到一行警告，
/// 游戏照常以离线身份起来——比弹一个「请重新登录」然后什么都不发生有用。
pub(crate) async fn resolve_identity(
    instance: &tapmc_core::Instance,
    offline: bool,
) -> tapmc_launch::LaunchIdentity {
    if offline {
        return tapmc_launch::LaunchIdentity::offline(&instance.name);
    }
    let Some(id) = current_account_id() else {
        return tapmc_launch::LaunchIdentity::offline(&instance.name);
    };
    let Ok(service) = service() else {
        return tapmc_launch::LaunchIdentity::offline(&instance.name);
    };
    let Some(account) = service.find(&id) else {
        tracing::warn!(account = %id, "current account file missing, falling back to offline");
        return tapmc_launch::LaunchIdentity::offline(&instance.name);
    };
    match service.ensure_tokens(&account).await {
        Ok(tokens) => {
            tracing::info!(account = %account.id, name = %account.name, "launching with account");
            tapmc_launch::LaunchIdentity::from_account(&account, &tokens)
        }
        Err(err) => {
            tracing::warn!(account = %account.id, error = %err, "token refresh failed, launching offline");
            tapmc_launch::LaunchIdentity::offline(&instance.name)
        }
    }
}

/// 供 `game::launch_instance` 复用：读实例 + 解析身份。
#[expect(dead_code)]
pub(crate) async fn identity_for(
    instance_id: &str,
    offline: bool,
) -> Result<tapmc_launch::LaunchIdentity> {
    let root = open_root()?;
    let instance = load(&root, instance_id)?;
    Ok(resolve_identity(&instance, offline).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_row_maps_kind_and_current() {
        let account = Account::offline("Steve");
        let row = to_row(&account, Some("offline-Steve"));
        assert_eq!(row.kind, "offline");
        assert!(row.current);
        assert!(!row.has_tokens, "离线账户没有 token");
        assert_eq!(row.uuid, account.uuid);
    }

    #[test]
    fn to_row_marks_non_current() {
        let row = to_row(&Account::offline("Alex"), None);
        assert!(!row.current);
    }
}

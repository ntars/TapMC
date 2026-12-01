//! tapmc-auth — 账户层：微软 OAuth device code / 离线 / authlib-injector。
//!
//! 三种登录方式的共同产物只有一个：[`Account`]（名字、UUID、种类）+ [`Tokens`]。
//! 启动层不需要知道用户是怎么登进来的，只需要「用户名 / UUID / access token /
//! user_type」四项——这正是 `LaunchSpec` 要的东西。
//!
//! 两条硬约束（手册 §6.8 / §12）：
//!
//! 1. **token 不许明文落盘**。`accounts/<id>.json` 只写非敏感字段（名字、UUID、
//!    种类、认证服地址）；access/refresh token 进系统钥匙串，见 [`secret`]。
//! 2. **刷新失败要能说清**。设备码过期、需要重新登录、这个账号没买游戏——三种
//!    结局对用户意味着完全不同的下一步，不能都揉成一句「登录失败」。
//!
//! 为什么 device code 而不是回环重定向：移动端没有稳定的 localhost 回调端口，
//! 桌面端又要处理端口占用；设备码在两端是同一套流程，且不需要内置 client secret。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub mod microsoft;
pub mod offline;
pub mod secret;
pub mod service;
pub mod store;
pub mod yggdrasil;

pub use offline::{clean_username, offline_uuid, uuid_undashed};
pub use secret::{KeychainStore, MemoryStore, SecretError, SecretStore};
pub use service::{AuthService, SystemAuth};
pub use store::{account_path, delete_account, load_all, save_account};

/// 账户种类。落盘值是 snake_case，改名字等于让老账户读不出来。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    /// 微软正版。
    Microsoft,
    /// 离线（只输用户名）。
    Offline,
    /// 第三方认证服（authlib-injector）。
    Yggdrasil,
}

impl AccountKind {
    /// 展示名。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Microsoft => "微软正版",
            Self::Offline => "离线",
            Self::Yggdrasil => "第三方认证服",
        }
    }

    /// 启动参数里的 `user_type`。
    ///
    /// 微软正版是 `msa`；离线与第三方服都走 `legacy`——authlib-injector 认这个值，
    /// 写成 `msa` 会让它去找一个不存在的 Xbox 链。
    #[must_use]
    pub fn user_type(self) -> &'static str {
        match self {
            Self::Microsoft => "msa",
            Self::Offline | Self::Yggdrasil => "legacy",
        }
    }
}

/// 一个已保存的账户（不含任何 token）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// 本地 id：`offline-<name>` / `msa-<uuid>` / `ys-<uuid>`。同时是文件名。
    pub id: String,
    /// 游戏内名字。
    pub name: String,
    /// 带横线的 UUID。
    pub uuid: String,
    /// 登录方式。
    pub kind: AccountKind,
    /// 第三方认证服地址（仅 `Yggdrasil`）。
    #[serde(default)]
    pub server_url: Option<String>,
    /// 创建时间（RFC 3339）。
    pub created_at: String,
}

impl Account {
    /// 离线账户：UUID 由名字推出来，没有 token。
    #[must_use]
    pub fn offline(name: &str) -> Self {
        let cleaned = clean_username(name);
        Self {
            id: format!("offline-{cleaned}"),
            uuid: offline_uuid(&cleaned),
            name: cleaned,
            kind: AccountKind::Offline,
            server_url: None,
            created_at: now_rfc3339(),
        }
    }
}

/// token 集合。**只有它进钥匙串**，`Account` 本身不含敏感信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Tokens {
    /// 访问令牌（微软链路的 Minecraft token / Yggdrasil 的 accessToken）。
    pub access: String,
    /// 刷新令牌。设备码登录后微软会给；第三方服不一定给。
    #[serde(default)]
    pub refresh: Option<String>,
    /// 过期时间（Unix 秒）。`None` = 不过期（离线）或源没告诉我们。
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Yggdrasil 的 clientToken。
    #[serde(default)]
    pub client_token: Option<String>,
}

impl Tokens {
    /// 是否已经过期（留 60 秒余量：走到第 61 秒时游戏才启动，正好卡在边界上最恶心）。
    #[must_use]
    pub fn is_expired(&self, now: i64) -> bool {
        match self.expires_at {
            Some(at) => at - 60 <= now,
            None => false,
        }
    }

    /// 供启动参数使用的令牌字符串。离线账户没有真令牌，给 `"0"`。
    #[must_use]
    pub fn for_launch(&self) -> &str {
        if self.access.is_empty() {
            "0"
        } else {
            &self.access
        }
    }
}

/// 当前 Unix 秒。
#[must_use]
pub fn now_unix() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

/// 当前时间的 RFC 3339 字符串。
#[must_use]
pub fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

/// 账户层的失败原因。
///
/// 每一种都要能翻译成一句「用户下一步能做什么」的话——见 [`AuthError::advice`]。
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// 网络层失败（DNS、超时、TLS）。
    #[error("网络请求失败：{0}")]
    Http(String),
    /// 服务端返回非 2xx。
    #[error("{url} 返回 {status}：{body}")]
    Status {
        /// 请求地址。
        url: String,
        /// HTTP 状态码。
        status: u16,
        /// 响应体（截断后）。
        body: String,
    },
    /// 响应不是预期的 JSON。
    #[error("解析响应失败：{0}")]
    Json(String),
    /// 设备码还没被授权（继续轮询）。
    #[error("等待授权中")]
    Pending,
    /// 用户在这台设备上拒绝了授权。
    #[error("已拒绝授权")]
    Declined,
    /// 设备码过期，要重新开一次。
    #[error("设备码已过期")]
    CodeExpired,
    /// 刷新令牌无效，必须重新登录。
    #[error("登录已失效，需要重新登录")]
    RefreshExpired,
    /// 认证成功但这个账号没有 Minecraft（没买或没迁移）。
    #[error("这个账号没有 Minecraft：{0}")]
    NoProfile(String),
    /// 用户名或密码错误（第三方服）。
    #[error("用户名或密码错误")]
    BadCredentials,
    /// 账户不存在。
    #[error("账户不存在：{0}")]
    NotFound(String),
    /// 凭据存取失败。
    #[error(transparent)]
    Secret(#[from] SecretError),
    /// 文件读写失败。
    #[error("读写账户文件失败 {path}：{source}")]
    Io {
        /// 出错的路径。
        path: std::path::PathBuf,
        /// 底层错误。
        source: std::io::Error,
    },
}

impl AuthError {
    /// 给用户看的一句话建议。
    #[must_use]
    pub fn advice(&self) -> &'static str {
        match self {
            Self::Http(_) => "检查网络后重试；如果开了代理，确认它支持 HTTPS",
            Self::Status { .. } => "服务端拒绝了请求，稍后再试；反复失败请换个网络",
            Self::Json(_) => "认证服务的返回格式变了，请更新 TapMC",
            Self::Pending => "在浏览器里完成授权，这里会自动继续",
            Self::Declined => "你拒绝了授权，可以再点一次登录",
            Self::CodeExpired => "验证码过期了，重新开始登录",
            Self::RefreshExpired => "登录状态已失效，重新登录一次",
            Self::NoProfile(_) => "换个有 Minecraft 的账号，或先在官网买一份",
            Self::BadCredentials => "确认用户名与密码（第三方服不是微软账号密码）",
            Self::NotFound(_) => "这个账户已经不在列表里了",
            Self::Secret(_) => "系统钥匙串不可用，暂时无法安全保存登录状态",
            Self::Io { .. } => "检查根目录写权限，或磁盘是否已满",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_account_derives_id_uuid_and_kind() {
        let account = Account::offline("Notch");
        assert_eq!(account.id, "offline-Notch");
        assert_eq!(account.name, "Notch");
        assert_eq!(account.uuid, "b50ad385-829d-a141-a216-7e7d7539ba7f");
        assert_eq!(account.kind, AccountKind::Offline);
        assert!(account.server_url.is_none());
        assert!(account.created_at.ends_with('Z'));
    }

    #[test]
    fn offline_account_sanitises_names() {
        let account = Account::offline("1.20.1 原版");
        assert_eq!(account.name, "1_20_1___");
        assert_eq!(account.id, "offline-1_20_1___");
    }

    #[test]
    fn user_type_mapping_matches_authlib_expectations() {
        assert_eq!(AccountKind::Microsoft.user_type(), "msa");
        assert_eq!(AccountKind::Offline.user_type(), "legacy");
        // authlib-injector 认 legacy；写成 msa 会让它去找不存在的 Xbox 链。
        assert_eq!(AccountKind::Yggdrasil.user_type(), "legacy");
    }

    #[test]
    fn tokens_expiry_has_sixty_second_margin() {
        let tokens = Tokens {
            access: "x".to_owned(),
            expires_at: Some(1000),
            ..Tokens::default()
        };
        assert!(!tokens.is_expired(900));
        assert!(tokens.is_expired(940));
        assert!(tokens.is_expired(2000));
        // 没有过期时间的令牌（第三方服）永不过期。
        assert!(!Tokens::default().is_expired(i64::MAX / 2));
    }

    #[test]
    fn empty_access_token_becomes_zero_for_launch() {
        assert_eq!(Tokens::default().for_launch(), "0");
        assert_eq!(
            Tokens {
                access: "abc".to_owned(),
                ..Tokens::default()
            }
            .for_launch(),
            "abc"
        );
    }

    #[test]
    fn kind_serialises_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&AccountKind::Yggdrasil).unwrap(),
            "\"yggdrasil\""
        );
    }
}

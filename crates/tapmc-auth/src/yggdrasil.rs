//! 第三方认证服：authlib-injector 的 Yggdrasil 协议。
//!
//! 服务器地址就是用户填的那个 URL（例如 `https://littleskin.cn/api/yggdrasil`），
//! 端点固定拼在它后面：`/authserver/authenticate`、`/authserver/refresh`、
//! `/authserver/validate`。这是 authlib-injector 的约定，不是我们自己定的。
//!
//! 两类错误必须分开：`ForbiddenOperationException`（密码错/账号被封）和
//! 网络/服务端错误。前者让用户改密码，后者让用户换网络——揉在一起等于没说。

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Account, AccountKind, AuthError, Tokens};

const CLIENT_TOKEN_PREFIX: &str = "tapmc";

/// 一个 profile（第三方服的 UUID 是 32 位无横线）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// 32 位无横线 UUID。
    pub id: String,
    /// 游戏内名字。
    pub name: String,
}

/// 认证成功的结果。
#[derive(Debug, Clone)]
pub struct YggdrasilSession {
    /// token 集合。
    pub tokens: Tokens,
    /// 选中的角色。
    pub profile: Profile,
    /// 认证服地址（规范化后）。
    pub server: String,
}

/// 认证服客户端。
#[derive(Debug, Clone)]
pub struct YggdrasilClient {
    http: reqwest::Client,
}

impl Default for YggdrasilClient {
    fn default() -> Self {
        Self::new(Duration::from_secs(30))
    }
}

impl YggdrasilClient {
    /// 指定超时。
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            http: tapmc_http::client(timeout),
        }
    }

    /// 规范化服务地址：去掉末尾斜杠，并且**不能以 `/authserver` 结尾**。
    ///
    /// 用户经常直接把 `https://xxx/api/yggdrasil/authserver` 粘进来（那是 Minecraft
    /// 客户端里填的地址），再拼一次就变成 `/authserver/authserver/...`。
    #[must_use]
    pub fn normalise_server(raw: &str) -> String {
        let trimmed = raw.trim().trim_end_matches('/');
        trimmed.strip_suffix("/authserver").map_or_else(
            || trimmed.to_owned(),
            |head| head.trim_end_matches('/').to_owned(),
        )
    }

    async fn post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<(u16, String), AuthError> {
        let response = self
            .http
            .post(url)
            .json(body)
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        Ok((status, text))
    }

    /// 用户名 + 密码登录。
    ///
    /// 大多数第三方服支持邮箱或角色名登录，这里原样传，不做猜测。
    pub async fn authenticate(
        &self,
        server: &str,
        username: &str,
        password: &str,
    ) -> Result<YggdrasilSession, AuthError> {
        let server = Self::normalise_server(server);
        let url = format!("{server}/authserver/authenticate");
        let body = serde_json::json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username,
            "password": password,
            "clientToken": format!("{CLIENT_TOKEN_PREFIX}-{}", crate::now_unix()),
            "requestUser": false,
        });
        let (status, text) = self.post_json(&url, &body).await?;

        if !status_is_success(status) {
            return Err(classify(status, &url, &text));
        }

        let parsed: AuthenticateResponse =
            serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))?;
        let profile = parsed.selected_profile.ok_or(AuthError::BadCredentials)?; // 认证成功但没有角色：多角色账号要选一个，UI 层再处理

        Ok(YggdrasilSession {
            tokens: Tokens {
                access: parsed.access_token,
                refresh: None,
                // Yggdrasil 的 token 没有过期时间，靠 validate 判断。
                expires_at: None,
                client_token: Some(parsed.client_token),
            },
            profile,
            server,
        })
    }

    /// 刷新令牌。第三方服的 refresh 有的实现要求带上 selectedProfile。
    pub async fn refresh(
        &self,
        server: &str,
        tokens: &Tokens,
        profile_id: &str,
    ) -> Result<YggdrasilSession, AuthError> {
        let server = Self::normalise_server(server);
        let url = format!("{server}/authserver/refresh");
        let body = serde_json::json!({
            "accessToken": tokens.access,
            "clientToken": tokens.client_token.clone().unwrap_or_default(),
            "selectedProfile": { "id": profile_id, "name": "" },
            "requestUser": false,
        });
        let (status, text) = self.post_json(&url, &body).await?;
        if !status_is_success(status) {
            if text.contains("InvalidToken") || text.contains("ForbiddenOperationException") {
                return Err(AuthError::RefreshExpired);
            }
            return Err(classify(status, &url, &text));
        }
        let parsed: AuthenticateResponse =
            serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))?;
        let profile = parsed.selected_profile.ok_or(AuthError::RefreshExpired)?;
        Ok(YggdrasilSession {
            tokens: Tokens {
                access: parsed.access_token,
                refresh: None,
                expires_at: None,
                client_token: Some(parsed.client_token),
            },
            profile,
            server,
        })
    }

    /// 校验令牌是否仍然有效（第三方服没给过期时间，只能问）。
    pub async fn validate(&self, server: &str, tokens: &Tokens) -> Result<bool, AuthError> {
        let server = Self::normalise_server(server);
        let url = format!("{server}/authserver/validate");
        let body = serde_json::json!({
            "accessToken": tokens.access,
            "clientToken": tokens.client_token.clone().unwrap_or_default(),
        });
        let (status, text) = self.post_json(&url, &body).await?;
        if status_is_success(status) {
            return Ok(true);
        }
        if text.contains("InvalidToken") || text.contains("ForbiddenOperationException") {
            return Ok(false);
        }
        Err(classify(status, &url, &text))
    }

    /// 把认证结果变成可保存的 [`Account`]。
    #[must_use]
    pub fn to_account(session: &YggdrasilSession) -> Account {
        Account {
            id: format!("ys-{}", session.profile.id),
            name: session.profile.name.clone(),
            uuid: dash_uuid(&session.profile.id),
            kind: AccountKind::Yggdrasil,
            server_url: Some(session.server.clone()),
            created_at: crate::now_rfc3339(),
        }
    }
}

/// 32 位无横线 UUID → 带横线。
#[must_use]
pub fn dash_uuid(raw: &str) -> String {
    let hex: String = raw.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return raw.to_owned();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn status_is_success(status: u16) -> bool {
    (200..300).contains(&status)
}

fn classify(status: u16, url: &str, body: &str) -> AuthError {
    // Yggdrasil 的约定：401 + ForbiddenOperationException = 凭据问题；
    // 403 = 被封禁/需要验证；其余按服务端错误处理。
    if body.contains("ForbiddenOperationException") {
        return AuthError::BadCredentials;
    }
    AuthError::Status {
        url: url.to_owned(),
        status,
        body: body.chars().take(400).collect(),
    }
}

#[derive(Deserialize)]
struct AuthenticateResponse {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "clientToken", default)]
    client_token: String,
    #[serde(rename = "selectedProfile")]
    selected_profile: Option<Profile>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn serve(route: &'static str, status: u16, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = vec![0u8; 8192];
                let read = socket.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..read]).to_string();
                let path = request
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (code, payload) = if path == route {
                    (status, body)
                } else {
                    (404, r#"{"error":"NotFound"}"#)
                };
                let response = format!(
                    "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn server_url_is_normalised() {
        assert_eq!(
            YggdrasilClient::normalise_server("https://a.cn/api/yggdrasil/"),
            "https://a.cn/api/yggdrasil"
        );
        // 用户常把 Minecraft 客户端里填的 authserver 地址整段粘进来。
        assert_eq!(
            YggdrasilClient::normalise_server("https://a.cn/api/yggdrasil/authserver"),
            "https://a.cn/api/yggdrasil"
        );
        assert_eq!(
            YggdrasilClient::normalise_server("  https://a.cn/x//  "),
            "https://a.cn/x"
        );
    }

    #[test]
    fn dash_uuid_formats_and_passes_through_unknown() {
        assert_eq!(
            dash_uuid("069a79f4a1c14c8a9b1d4c1b8f1e1a1a"),
            "069a79f4-a1c1-4c8a-9b1d-4c1b8f1e1a1a"
        );
        assert_eq!(dash_uuid("short"), "short");
    }

    #[tokio::test]
    async fn authenticate_success_maps_profile_and_tokens() {
        let base = serve(
            "/authserver/authenticate",
            200,
            r#"{"accessToken":"ys-access","clientToken":"ys-client","selectedProfile":{"id":"069a79f4a1c14c8a9b1d4c1b8f1e1a1a","name":"Steve"}}"#,
        )
        .await;
        let client = YggdrasilClient::new(Duration::from_secs(5));
        let session = client
            .authenticate(&base, "steve@example.com", "pw")
            .await
            .expect("第三方服登录");
        assert_eq!(session.tokens.access, "ys-access");
        assert_eq!(session.tokens.client_token.as_deref(), Some("ys-client"));
        assert_eq!(session.profile.name, "Steve");

        let account = YggdrasilClient::to_account(&session);
        assert_eq!(account.kind, AccountKind::Yggdrasil);
        assert_eq!(account.id, "ys-069a79f4a1c14c8a9b1d4c1b8f1e1a1a");
        assert_eq!(account.uuid, "069a79f4-a1c1-4c8a-9b1d-4c1b8f1e1a1a");
        assert_eq!(account.server_url.as_deref(), Some(base.as_str()));
    }

    #[tokio::test]
    async fn wrong_password_is_bad_credentials() {
        let base = serve(
            "/authserver/authenticate",
            401,
            r#"{"error":"ForbiddenOperationException","errorMessage":"Invalid credentials. Invalid username or password."}"#,
        )
        .await;
        let client = YggdrasilClient::new(Duration::from_secs(5));
        let err = client
            .authenticate(&base, "steve", "wrong")
            .await
            .unwrap_err();
        assert!(matches!(err, AuthError::BadCredentials), "实际：{err}");
        assert!(err.advice().contains("第三方服"));
    }

    #[tokio::test]
    async fn validate_distinguishes_invalid_token_from_server_error() {
        let ok = serve("/authserver/validate", 204, "").await;
        let client = YggdrasilClient::new(Duration::from_secs(5));
        let tokens = Tokens {
            access: "a".to_owned(),
            client_token: Some("c".to_owned()),
            ..Tokens::default()
        };
        assert!(client.validate(&ok, &tokens).await.unwrap());

        let invalid = serve(
            "/authserver/validate",
            403,
            r#"{"error":"ForbiddenOperationException","errorMessage":"InvalidToken"}"#,
        )
        .await;
        assert!(!client.validate(&invalid, &tokens).await.unwrap());
    }
}

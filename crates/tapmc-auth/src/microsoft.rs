//! 微软正版登录：device code → Xbox Live → XSTS → Minecraft 服务 → profile。
//!
//! 这是官方给「没有浏览器回调能力」的客户端准备的路子（CLI、主机、桌面壳都走它）。
//! 五步链路任何一步失败，用户看到的原因都不一样：
//!
//! - 第 1、2 步失败 = 网络或 Client ID 不对（内置 ID 还没过审时最可能）；
//! - XSTS 返回 `XErr 2148916233` = 这个微软账号**没有 Xbox 账号**（要先去 xbox.com 建一个）；
//! - XSTS 返回 `2148916238` = 未成年账号没有加入家庭组；
//! - profile 返回 404 = 认证成功但这个账号没买 Minecraft。
//!
//! 端点做成可注入的（[`Endpoints`]），这样整条链路能用本地假服务端跑通——
//! 真实微软登录需要真账号 + 过审的 Client ID，那是外部条件，不能拿它当唯一验证。

use std::time::Duration;

use serde::Deserialize;

use crate::{AuthError, Tokens};

/// Client ID 未配置时的占位。真值在打包卡里替换（需 AppID 白名单审核，见手册 §6.8）。
pub const DEFAULT_CLIENT_ID: &str = "00000000-0000-0000-0000-000000000000";

/// 微软链路的五个端点。测试时整套换成 `http://127.0.0.1:PORT/...`。
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// 设备码申请。
    pub device_code: String,
    /// 令牌交换 / 刷新。
    pub token: String,
    /// Xbox Live 用户认证。
    pub xbox_user: String,
    /// XSTS 授权。
    pub xsts: String,
    /// 用 XSTS 票换 Minecraft token。
    pub mc_login: String,
    /// 查 profile（UUID + 名字）。
    pub mc_profile: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            device_code: "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode"
                .to_owned(),
            token: "https://login.microsoftonline.com/consumers/oauth2/v2.0/token".to_owned(),
            xbox_user: "https://user.auth.xboxlive.com/user/authenticate".to_owned(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".to_owned(),
            mc_login: "https://api.minecraftservices.com/authentication/login_with_xbox".to_owned(),
            mc_profile: "https://api.minecraftservices.com/minecraft/profile".to_owned(),
        }
    }
}

/// 申请到的设备码。UI 要把 `user_code` 与 `verification_uri` 都显示出来。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceCode {
    /// 轮询用的长串，不用给用户看。
    pub device_code: String,
    /// 用户要输的短码（`ABCD-1234`）。
    pub user_code: String,
    /// 输入短码的网址。
    pub verification_uri: String,
    /// 有效期（秒）。
    pub expires_in: i64,
    /// 服务端建议的轮询间隔（秒）。不遵守会被 `slow_down` 反制。
    pub interval: i64,
    /// 服务端给的整句提示（中英文随 Accept-Language）。
    #[serde(default)]
    pub message: String,
}

/// 轮询一次的结果。
#[derive(Debug)]
pub enum DevicePoll {
    /// 用户已在浏览器里完成授权。
    Authorized(Tokens),
    /// 还没点「允许」，隔 `interval` 秒再来。
    Pending,
    /// 轮询太快，服务端要求放慢。
    SlowDown,
    /// 用户点了「拒绝」。
    Declined,
    /// 设备码过期，得重新申请。
    Expired,
}

/// Xbox Live 认证结果（`uhs` 与 XSTS 票都要用）。
#[derive(Debug, Clone, Deserialize)]
pub struct Xui {
    /// 用户哈希，拼进 Minecraft 的 identityToken。
    pub uhs: String,
}

/// XSTS 授权结果。
#[derive(Debug, Clone)]
pub struct XstsTicket {
    /// `uhs`。
    pub uhs: String,
    /// XSTS 票。
    pub token: String,
}

/// Minecraft 服务返回的 token 与 profile。
#[derive(Debug, Clone, Deserialize)]
pub struct McProfile {
    /// 无横线 UUID。
    pub id: String,
    /// 游戏内名字。
    pub name: String,
}

/// 微软认证客户端。`client_id` 与 `endpoints` 都可换，便于本地联调。
#[derive(Debug, Clone)]
pub struct MsClient {
    http: reqwest::Client,
    endpoints: Endpoints,
    client_id: String,
}

const SCOPE: &str = "XboxLive.signin offline_access";

impl MsClient {
    /// 用内置端点与给定 Client ID 构造。
    #[must_use]
    pub fn new(client_id: impl Into<String>) -> Self {
        Self::with_endpoints(client_id, Endpoints::default(), Duration::from_secs(30))
    }

    /// 指定端点（测试用）与超时。
    #[must_use]
    pub fn with_endpoints(
        client_id: impl Into<String>,
        endpoints: Endpoints,
        timeout: Duration,
    ) -> Self {
        Self {
            http: tapmc_http::client(timeout),
            endpoints,
            client_id: client_id.into(),
        }
    }

    /// 第 1 步：申请设备码。
    pub async fn start_device_code(&self) -> Result<DeviceCode, AuthError> {
        let response = self
            .http
            .post(&self.endpoints.device_code)
            .form(&[("client_id", self.client_id.as_str()), ("scope", SCOPE)])
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        if !status.is_success() {
            return Err(AuthError::Status {
                url: self.endpoints.device_code.clone(),
                status: status.as_u16(),
                body: truncate(&body),
            });
        }
        serde_json::from_str(&body).map_err(|err| AuthError::Json(err.to_string()))
    }

    /// 第 2 步：轮询一次。**不要自己 sleep 循环**——间隔由 [`DeviceCode::interval`] 决定，
    /// UI 层应按它排程，用户点取消时能立刻停。
    pub async fn poll(&self, device_code: &str) -> Result<DevicePoll, AuthError> {
        let response = self
            .http
            .post(&self.endpoints.token)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", device_code),
            ])
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;

        if status.is_success() {
            #[derive(Deserialize)]
            struct TokenResponse {
                access_token: String,
                #[serde(default)]
                refresh_token: Option<String>,
                #[serde(default)]
                expires_in: Option<i64>,
            }
            let parsed: TokenResponse =
                serde_json::from_str(&body).map_err(|err| AuthError::Json(err.to_string()))?;
            return Ok(DevicePoll::Authorized(Tokens {
                access: parsed.access_token,
                refresh: parsed.refresh_token,
                expires_at: parsed.expires_in.map(|secs| crate::now_unix() + secs),
                client_token: None,
            }));
        }

        #[derive(Deserialize)]
        struct ErrorResponse {
            error: String,
        }
        let error = serde_json::from_str::<ErrorResponse>(&body)
            .map_err(|_| AuthError::Status {
                url: self.endpoints.token.clone(),
                status: status.as_u16(),
                body: truncate(&body),
            })?
            .error;
        match error.as_str() {
            "authorization_pending" => Ok(DevicePoll::Pending),
            "slow_down" => Ok(DevicePoll::SlowDown),
            "authorization_declined" => Ok(DevicePoll::Declined),
            "expired_token" | "code_expired" => Ok(DevicePoll::Expired),
            "invalid_grant" => Err(AuthError::RefreshExpired),
            other => Err(AuthError::Status {
                url: self.endpoints.token.clone(),
                status: status.as_u16(),
                body: format!("{other}: {}", truncate(&body)),
            }),
        }
    }

    /// 第 3 步：用微软 access token 换 Xbox Live 票。
    async fn xbox_user_token(&self, msa_access: &str) -> Result<XstsTicket, AuthError> {
        let body = serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={msa_access}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        let (uhs, token) = self.post_xbox(&self.endpoints.xbox_user, &body).await?;
        Ok(XstsTicket { uhs, token })
    }

    /// 第 4 步：用 Xbox Live 票换 XSTS 票。
    async fn xsts(&self, xbl: &XstsTicket) -> Result<XstsTicket, AuthError> {
        let body = serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl.token],
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        });
        let (uhs, token) = self.post_xbox(&self.endpoints.xsts, &body).await?;
        Ok(XstsTicket { uhs, token })
    }

    /// Xbox 两个端点共用同一套响应结构：`Token` + `DisplayClaims.xui[0].uhs`。
    async fn post_xbox(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<(String, String), AuthError> {
        let response = self
            .http
            .post(url)
            .json(body)
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;

        if !status.is_success() {
            // Xbox 的错误体里带 `XErr`，它是唯一能说清「这个账号为什么不行」的东西。
            let xerr = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|v| v.get("XErr").and_then(serde_json::Value::as_i64));
            let reason = match xerr {
                Some(2_148_916_233) => "这个微软账号没有 Xbox 账号，先去 xbox.com 建一个",
                Some(2_148_916_238) => "未成年账号需要先加入一个 Microsoft 家庭组",
                Some(2_148_916_239) => "这个账号所在的地区不支持 Xbox Live",
                _ => "Xbox 认证被拒绝",
            };
            return Err(AuthError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
                body: format!("{reason}（{text}）"),
            });
        }

        #[derive(Deserialize)]
        struct XblResponse {
            #[serde(rename = "Token")]
            token: String,
            #[serde(rename = "DisplayClaims")]
            claims: Claims,
        }
        #[derive(Deserialize)]
        struct Claims {
            xui: Vec<Xui>,
        }
        let parsed: XblResponse =
            serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))?;
        let uhs = parsed
            .claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .ok_or_else(|| AuthError::Json("Xbox 响应里没有 uhs".to_owned()))?;
        Ok((uhs, parsed.token))
    }

    /// 第 5 步：XSTS 票 → Minecraft access token（有效期约 24 小时）。
    pub async fn login_minecraft(&self, xsts: &XstsTicket) -> Result<Tokens, AuthError> {
        let body = serde_json::json!({
            "identityToken": format!("XBL3.0 x={};{}", xsts.uhs, xsts.token),
        });
        let response = self
            .http
            .post(&self.endpoints.mc_login)
            .json(&body)
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        if !status.is_success() {
            return Err(AuthError::Status {
                url: self.endpoints.mc_login.clone(),
                status: status.as_u16(),
                body: truncate(&text),
            });
        }
        #[derive(Deserialize)]
        struct McLogin {
            access_token: String,
            #[serde(default)]
            expires_in: Option<i64>,
        }
        let parsed: McLogin =
            serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))?;
        Ok(Tokens {
            access: parsed.access_token,
            refresh: None,
            expires_at: parsed.expires_in.map(|secs| crate::now_unix() + secs),
            client_token: None,
        })
    }

    /// 第 6 步：查 profile。404 意味着「认证成功但没买游戏」。
    pub async fn profile(&self, mc_access: &str) -> Result<McProfile, AuthError> {
        let response = self
            .http
            .get(&self.endpoints.mc_profile)
            .bearer_auth(mc_access)
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        if status.as_u16() == 404 {
            return Err(AuthError::NoProfile(
                "这个账号没有 Minecraft profile（没购买或没迁移）".to_owned(),
            ));
        }
        if !status.is_success() {
            return Err(AuthError::Status {
                url: self.endpoints.mc_profile.clone(),
                status: status.as_u16(),
                body: truncate(&text),
            });
        }
        serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))
    }

    /// 刷新令牌 → 重新走一遍 Xbox 链 → 新的 Minecraft token。
    ///
    /// 微软的 refresh token 换来的只是 MSA access token，Minecraft 的 token 必须
    /// 重新从 XSTS 换。少走一步就会拿到一个能过 profile、但进不了服务器的令牌。
    pub async fn refresh(&self, refresh_token: &str) -> Result<Tokens, AuthError> {
        let response = self
            .http
            .post(&self.endpoints.token)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
                ("scope", SCOPE),
            ])
            .send()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| AuthError::Http(err.to_string()))?;
        if !status.is_success() {
            // invalid_grant = refresh token 作废（改密码、撤权、久不用）。
            if text.contains("invalid_grant") {
                return Err(AuthError::RefreshExpired);
            }
            return Err(AuthError::Status {
                url: self.endpoints.token.clone(),
                status: status.as_u16(),
                body: truncate(&text),
            });
        }
        #[derive(Deserialize)]
        struct Refresh {
            access_token: String,
            #[serde(default)]
            refresh_token: Option<String>,
        }
        let parsed: Refresh =
            serde_json::from_str(&text).map_err(|err| AuthError::Json(err.to_string()))?;

        let xbl = self.xbox_user_token(&parsed.access_token).await?;
        let xsts = self.xsts(&xbl).await?;
        let mut tokens = self.login_minecraft(&xsts).await?;
        // 微软会轮换 refresh token：不保存新的那个，下次刷新就会失败。
        tokens.refresh = parsed
            .refresh_token
            .or_else(|| Some(refresh_token.to_owned()));
        Ok(tokens)
    }

    /// 一次完整的登录：设备码授权完成之后调它。
    pub async fn complete_login(&self, msa_access: &str) -> Result<(Tokens, McProfile), AuthError> {
        let xbl = self.xbox_user_token(msa_access).await?;
        let xsts = self.xsts(&xbl).await?;
        let tokens = self.login_minecraft(&xsts).await?;
        let profile = self.profile(&tokens.access).await?;
        Ok((tokens, profile))
    }
}

fn truncate(body: &str) -> String {
    const LIMIT: usize = 400;
    if body.chars().count() <= LIMIT {
        return body.to_owned();
    }
    let head: String = body.chars().take(LIMIT).collect();
    format!("{head}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// 起一个只认固定路由的假服务端，返回 base URL 与命中计数。
    async fn fake_server(
        routes: Vec<(&'static str, u16, &'static str)>,
    ) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let routes: Arc<Vec<(&'static str, u16, &'static str)>> = Arc::new(routes);

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let routes = routes.clone();
                let counter = counter.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let read = socket.read(&mut buf).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..read]).to_string();
                    let path = request
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/")
                        .to_owned();
                    counter.fetch_add(1, Ordering::SeqCst);
                    let (status, body) = routes
                        .iter()
                        .find(|(route, _, _)| *route == path)
                        .map_or((404, "{\"error\":\"not_found\"}"), |(_, s, b)| (*s, *b));
                    let payload = format!(
                        "HTTP/1.1 {status} OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(payload.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        (format!("http://{addr}"), hits)
    }

    fn endpoints(base: &str) -> Endpoints {
        Endpoints {
            device_code: format!("{base}/devicecode"),
            token: format!("{base}/token"),
            xbox_user: format!("{base}/xbl"),
            xsts: format!("{base}/xsts"),
            mc_login: format!("{base}/mclogin"),
            mc_profile: format!("{base}/profile"),
        }
    }

    #[tokio::test]
    async fn device_code_then_full_login_chain() {
        let (base, _hits) = fake_server(vec![
            (
                "/devicecode",
                200,
                r#"{"device_code":"dc1","user_code":"ABCD-1234","verification_uri":"https://microsoft.com/link","expires_in":900,"interval":5,"message":"去这个网址输码"}"#,
            ),
            (
                "/token",
                200,
                r#"{"access_token":"msa-access","refresh_token":"msa-refresh","expires_in":3600}"#,
            ),
            (
                "/xbl",
                200,
                r#"{"Token":"xbl-token","DisplayClaims":{"xui":[{"uhs":"uhs-1"}]}}"#,
            ),
            (
                "/xsts",
                200,
                r#"{"Token":"xsts-token","DisplayClaims":{"xui":[{"uhs":"uhs-1"}]}}"#,
            ),
            (
                "/mclogin",
                200,
                r#"{"access_token":"mc-access","expires_in":86400}"#,
            ),
            ("/profile", 200, r#"{"id":"069a79f4","name":"Notch"}"#),
        ])
        .await;
        let client = MsClient::with_endpoints("cid", endpoints(&base), Duration::from_secs(5));

        let code = client.start_device_code().await.expect("设备码");
        assert_eq!(code.user_code, "ABCD-1234");
        assert_eq!(code.interval, 5);
        assert!(code.message.contains("输码"));

        let polled = client.poll(&code.device_code).await.expect("轮询");
        let DevicePoll::Authorized(msa) = polled else {
            panic!("应当是授权完成，实际 {polled:?}");
        };
        assert_eq!(msa.access, "msa-access");
        assert_eq!(msa.refresh.as_deref(), Some("msa-refresh"));
        assert!(msa.expires_at.is_some());

        let (tokens, profile) = client.complete_login(&msa.access).await.expect("登录链");
        assert_eq!(tokens.access, "mc-access");
        assert_eq!(profile.name, "Notch");
        assert_eq!(profile.id, "069a79f4");
    }

    #[tokio::test]
    async fn poll_maps_each_oauth_error() {
        for (error, expect) in [
            ("authorization_pending", "pending"),
            ("slow_down", "slow"),
            ("authorization_declined", "declined"),
            ("expired_token", "expired"),
        ] {
            let body = format!(r#"{{"error":"{error}"}}"#);
            let leaked: &'static str = Box::leak(body.into_boxed_str());
            let (base, _) = fake_server(vec![("/token", 400, leaked)]).await;
            let client = MsClient::with_endpoints("cid", endpoints(&base), Duration::from_secs(5));
            let polled = client.poll("dc").await.expect("轮询");
            let got = match polled {
                DevicePoll::Pending => "pending",
                DevicePoll::SlowDown => "slow",
                DevicePoll::Declined => "declined",
                DevicePoll::Expired => "expired",
                DevicePoll::Authorized(_) => "authorized",
            };
            assert_eq!(got, expect, "错误码 {error} 映射错了");
        }
    }

    #[tokio::test]
    async fn refresh_invalid_grant_means_relogin() {
        let (base, _) = fake_server(vec![(
            "/token",
            400,
            r#"{"error":"invalid_grant","error_description":"AADSTS70000"}"#,
        )])
        .await;
        let client = MsClient::with_endpoints("cid", endpoints(&base), Duration::from_secs(5));
        let err = client.refresh("stale").await.unwrap_err();
        assert!(matches!(err, AuthError::RefreshExpired), "实际：{err}");
    }

    #[tokio::test]
    async fn profile_404_means_no_minecraft() {
        let (base, _) = fake_server(vec![
            (
                "/xbl",
                200,
                r#"{"Token":"x","DisplayClaims":{"xui":[{"uhs":"u"}]}}"#,
            ),
            (
                "/xsts",
                200,
                r#"{"Token":"y","DisplayClaims":{"xui":[{"uhs":"u"}]}}"#,
            ),
            ("/mclogin", 200, r#"{"access_token":"mc"}"#),
            ("/profile", 404, r#"{"errorMessage":"Not Found"}"#),
        ])
        .await;
        let client = MsClient::with_endpoints("cid", endpoints(&base), Duration::from_secs(5));
        let err = client.complete_login("msa").await.unwrap_err();
        assert!(matches!(err, AuthError::NoProfile(_)), "实际：{err}");
        assert!(err.advice().contains("买一份"));
    }

    #[tokio::test]
    async fn xsts_xerr_is_translated_to_a_readable_reason() {
        let (base, _) = fake_server(vec![
            (
                "/xbl",
                200,
                r#"{"Token":"x","DisplayClaims":{"xui":[{"uhs":"u"}]}}"#,
            ),
            ("/xsts", 401, r#"{"Identity":"0","XErr":2148916233}"#),
        ])
        .await;
        let client = MsClient::with_endpoints("cid", endpoints(&base), Duration::from_secs(5));
        let err = client.complete_login("msa").await.unwrap_err();
        let text = err.to_string();
        assert!(text.contains("没有 Xbox 账号"), "实际：{text}");
    }
}

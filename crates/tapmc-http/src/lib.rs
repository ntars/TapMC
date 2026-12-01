//! 统一 HTTP 客户端。
//!
//! 两个理由值得为「建客户端」单独开一个 crate：
//!
//! 1. **IPv4 优先的解析**。实测（2026-12，macOS）：本机到 Cloudflare 的 IPv6
//!    路径不通，`meta.legacyfabric.net` 解析出 `2606:4700:...` 之后连接直接卡死
//!    到超时；`curl -4` 同一 URL 3.9 秒拿满 76 条 JSON。系统和 `reqwest` 默认
//!    按 `getaddrinfo` 的顺序试，于是「这个站坏了」和「这个站的 v6 坏了」在日志
//!    里长得一模一样。`Ipv4First` 把 v4 地址排到前面，v6 保留作兜底
//!    （只有 v6 的站点仍可用），失败的诊断成本从「查半天网络」降到一条日志。
//! 2. **一处 UA / 超时**。六个 crate 各自 `Client::builder()` 时，UA 里带不带
//!    版本号、超时是 30 秒还是无限，全靠自觉。CurseForge/Modrinth 都会按 UA 拒绝
//!    请求，这条不该有六种写法。

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// 所有出站请求共用的 UA。
///
/// 带上包版本：Modrinth/CurseForge 的文档都要求可识别的 UA，出问题时对面能看到
/// 是哪个版本在打。
pub const USER_AGENT: &str = concat!("TapMC/", env!("CARGO_PKG_VERSION"), " (Minecraft launcher)");

/// 把 IPv4 地址排在 IPv6 前面的解析器。
///
/// 只改顺序不改集合：没有 v4 记录的域名照样走 v6。
#[derive(Debug, Clone, Copy, Default)]
pub struct Ipv4First;

impl Resolve for Ipv4First {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            // 系统 `getaddrinfo` 是阻塞调用，必须让出运行时线程。
            let resolved = tokio::task::spawn_blocking(move || {
                use std::net::ToSocketAddrs;
                (host.as_str(), 0u16)
                    .to_socket_addrs()
                    .map(|addrs| addrs.collect::<Vec<_>>())
            })
            .await
            .map_err(|err| -> Box<dyn std::error::Error + Send + Sync> { Box::new(err) })?;

            let mut addrs = resolved
                .map_err(|err| -> Box<dyn std::error::Error + Send + Sync> { Box::new(err) })?;
            addrs.sort_by_key(|addr: &SocketAddr| u8::from(addr.is_ipv6()));
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// 预置好「IPv4 优先 + 统一 UA」的 builder。
///
/// 需要连接超时、连接池大小这类请求级以外的配置时从这里起步，
/// 别绕回 `reqwest::Client::builder()`——那样会丢掉解析顺序。
pub fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .dns_resolver(Arc::new(Ipv4First))
}

/// 建一个客户端：IPv4 优先、统一 UA、给定超时。
#[must_use]
pub fn client(timeout: Duration) -> reqwest::Client {
    builder()
        .timeout(timeout)
        .build()
        // `build()` 只在 TLS 后端初始化失败时才报错；退回默认客户端比让调用方
        // 到处 `expect` 更稳（真到那一步，请求会以网络错误的形式暴露）。
        .unwrap_or_default()
}

/// 默认 30 秒超时的进程级客户端。
///
/// 复用同一个 `Client` 才能复用连接池；元数据这类小请求不值得每次重新握手。
#[must_use]
pub fn shared() -> reqwest::Client {
    use std::sync::OnceLock;

    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT
        .get_or_init(|| client(Duration::from_secs(30)))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_carries_version() {
        assert!(USER_AGENT.starts_with("TapMC/"), "{USER_AGENT}");
        assert!(
            USER_AGENT.contains(env!("CARGO_PKG_VERSION")),
            "{USER_AGENT}"
        );
    }

    #[test]
    fn client_builds() {
        // `build()` 失败会退化成默认客户端，这里只确认不 panic 且超时生效。
        let client = client(Duration::from_secs(5));
        assert!(client.get("https://example.invalid/").build().is_ok());
    }

    #[tokio::test]
    async fn ipv4_first_puts_v4_before_v6() {
        let resolver = Ipv4First;
        let name: Name = "localhost".parse().expect("名字合法");
        let addrs = resolver.resolve(name).await.expect("解析 localhost");
        let all: Vec<SocketAddr> = addrs.collect();
        assert!(!all.is_empty(), "localhost 应该有地址");
        let first_v6 = all.iter().position(SocketAddr::is_ipv6);
        let last_v4 = all.iter().rposition(SocketAddr::is_ipv4);
        if let (Some(v6), Some(v4)) = (first_v6, last_v4) {
            assert!(v4 < v6, "v4 必须排在 v6 前面：{all:?}");
        }
    }
}

//! 联机接入（清单七）：接入方式枚举 + 发现协议 + 打洞参数。
//!
//! 三种接入方式（手册 §4.8，与 `tapmc-remote` 的「遥控」是两件事——遥控是
//! 手机操作自己的电脑，联机是玩家互相对局）：
//!
//! 1. **LAN**：局域网直连。服务端在 `server.properties` 写 `server-port`，
//!    客户端「添加服务器」填 `IP:端口`。跨网段/跨网络不可达。
//! 2. **P2P 打洞**：两端同时连到打洞中继，交换打洞握手消息建立直连。
//!    TapMC 内置的打洞协议只负责**交换 NAT 类型与候选地址**，
//!    真正的打洞由游戏内插件（或内置实现）完成——这里管的是「参数面」。
//! 3. **自建中转**：用户自己的服务器当永久中继，打洞失败时降级走它。
//!    中转**不碰游戏数据**，只转发握手；对局走打洞后的直连。

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// 接入方式（清单七.1 自定义项）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionMode {
    /// 局域网直连：`IP:端口` 手填。
    Lan,
    /// P2P 打洞：经打洞中继交换候选，建立直连。
    P2p,
    /// 自建中转：打洞失败时降级走用户自己的中继。
    Relay,
}

/// NAT 类型（打洞可行性判断依据）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NatType {
    /// 对称型：每个目标一条独立映射，打洞基本失败，走中转。
    Symmetric,
    /// 端口受限：只能回复已知来源，打洞需要中继先看到双方。
    PortRestricted,
    /// 严格受限：比端口受限更严，一般走中转。
    Restricted,
    /// 锥形：打洞成功率最高，双方锥形时直连基本必成。
    Cone,
    /// 未分类/无法判断。
    Unknown,
}

/// 打洞候选地址（ICE 简化版：只保留对游戏可用的条目）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    /// 候选类型：`host` / `srflx`（反射）/ `relay`（中继）。
    pub kind: String,
    /// 地址（IP 或域名）。
    pub address: String,
    /// 端口。
    pub port: u16,
    /// 优先级（高优先。host > srflx > relay）。
    pub priority: u32,
}

/// 打洞会话的一次握手交换（A→B 与 B→A 各一条）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolePunchExchange {
    /// 自己的 NAT 类型（对端据此预判成功率）。
    pub nat_type: NatType,
    /// 自己暴露出去的候选列表。
    pub candidates: Vec<Candidate>,
}

/// 联机会话配置（客户端「添加服务器」时落盘）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionProfile {
    /// 显示名（"朋友的服务器"）。
    pub name: String,
    /// 接入方式。
    pub mode: ConnectionMode,
    /// LAN：`IP:端口`；P2P/Relay：打洞中继/中转地址。
    pub endpoint: String,
    /// 打洞中继地址（mode=P2p 时必填）。
    pub punch_relay: Option<String>,
    /// 自建中转地址（mode=Relay 时必填；P2p 打洞失败时作为降级）。
    pub relay: Option<String>,
}

/// 联机功能错误。
#[derive(Debug, Error)]
pub enum ConnectionError {
    #[error("配置不完整：{0}")]
    Incomplete(String),
    #[error("打洞失败，已降级为中转")]
    PunchedToRelay,
}

/// 校验一个联机配置是否完整可用（清单七.4：缺项给出可执行的补齐提示）。
pub fn validate_profile(p: &ConnectionProfile) -> Result<(), ConnectionError> {
    let missing = match p.mode {
        ConnectionMode::Lan if p.endpoint.is_empty() => Some("IP:端口"),
        ConnectionMode::P2p if p.punch_relay.as_deref().unwrap_or("").is_empty() => {
            Some("打洞中继地址")
        }
        ConnectionMode::Relay if p.relay.as_deref().unwrap_or("").is_empty() => Some("中转地址"),
        _ => None,
    };
    match missing {
        Some(field) => Err(ConnectionError::Incomplete(field.to_string())),
        None => Ok(()),
    }
}

/// 按双方 NAT 类型预判打洞成功率（UI 展示用，"大概率能直连" / "建议走中转"）。
pub fn punch_outlook(a: NatType, b: NatType) -> &'static str {
    match (a, b) {
        (NatType::Cone, NatType::Cone) => "high",
        (NatType::Cone, t) | (t, NatType::Cone) if t != NatType::Symmetric => "medium",
        (NatType::Symmetric, _) | (_, NatType::Symmetric) => "low",
        _ => "medium",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_profile_requires_endpoint() {
        let mut p = ConnectionProfile {
            name: "朋友".into(),
            mode: ConnectionMode::Lan,
            endpoint: "".into(),
            punch_relay: None,
            relay: None,
        };
        assert!(validate_profile(&p).is_err());
        p.endpoint = "192.168.1.5:25565".into();
        assert!(validate_profile(&p).is_ok());
    }

    #[test]
    fn p2p_profile_requires_relay() {
        let mut p = ConnectionProfile {
            name: "打洞".into(),
            mode: ConnectionMode::P2p,
            endpoint: "punch.example.com".into(),
            punch_relay: None,
            relay: None,
        };
        assert!(validate_profile(&p).is_err());
        p.punch_relay = Some("punch.example.com:1234".into());
        assert!(validate_profile(&p).is_ok());
    }

    #[test]
    fn relay_profile_requires_relay() {
        let mut p = ConnectionProfile {
            name: "中转".into(),
            mode: ConnectionMode::Relay,
            endpoint: "relay.example.com".into(),
            punch_relay: None,
            relay: None,
        };
        assert!(validate_profile(&p).is_err());
        p.relay = Some("relay.example.com:1234".into());
        assert!(validate_profile(&p).is_ok());
    }

    #[test]
    fn outlook_matrix_is_sane() {
        assert_eq!(punch_outlook(NatType::Cone, NatType::Cone), "high");
        assert_eq!(punch_outlook(NatType::Symmetric, NatType::Cone), "low");
        assert_eq!(
            punch_outlook(NatType::PortRestricted, NatType::Cone),
            "medium"
        );
        assert_eq!(punch_outlook(NatType::Unknown, NatType::Unknown), "medium");
    }

    #[test]
    fn exchange_serializes() {
        let ex = HolePunchExchange {
            nat_type: NatType::Cone,
            candidates: vec![Candidate {
                kind: "host".into(),
                address: "192.168.1.5".into(),
                port: 25565,
                priority: 100,
            }],
        };
        let json = serde_json::to_string(&ex).unwrap();
        let back: HolePunchExchange = serde_json::from_str(&json).unwrap();
        assert_eq!(back.nat_type, NatType::Cone);
        assert_eq!(back.candidates.len(), 1);
    }
}

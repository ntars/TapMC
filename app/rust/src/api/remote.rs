//! 遥控协议 FFI（T-M6-01）。
//!
//! 覆盖手册 §4.7：WebSocket + JSON 消息协议定义。

use serde::{Deserialize, Serialize};

/// 遥控消息类型（T-M6-01）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RemoteMessage {
    /// 配对请求：客户端发送 6 位配对码。
    #[serde(rename = "pair_request")]
    PairRequest { code: String },

    /// 配对成功：服务端返回长期密钥。
    #[serde(rename = "pair_success")]
    PairSuccess { session_key: String },

    /// 配对失败：配对码错误。
    #[serde(rename = "pair_failed")]
    PairFailed { reason: String },

    /// 实例列表请求。
    #[serde(rename = "list_instances")]
    ListInstances,

    /// 实例列表响应。
    #[serde(rename = "instances")]
    Instances { instances: Vec<InstanceInfo> },

    /// 启动实例请求。
    #[serde(rename = "launch")]
    Launch { instance_id: String },

    /// 启动结果。
    #[serde(rename = "launch_result")]
    LaunchResult { success: bool, message: String },

    /// 下载模组请求。
    #[serde(rename = "install_mod")]
    InstallMod {
        instance_id: String,
        project_id: String,
    },

    /// 下载结果。
    #[serde(rename = "install_result")]
    InstallResult { success: bool, message: String },

    /// 心跳。
    #[serde(rename = "ping")]
    Ping,

    /// 心跳响应。
    #[serde(rename = "pong")]
    Pong,

    /// 断开连接。
    #[serde(rename = "disconnect")]
    Disconnect { reason: String },
}

/// 实例信息（复用已有结构）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceInfo {
    pub id: String,
    pub name: String,
    pub mc_version: String,
}

/// 生成配对码（6 位数字）。
pub fn generate_pair_code() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("{:06}", now % 1_000_000)
}

/// 验证配对码格式（6 位数字）。
pub fn validate_pair_code(code: &str) -> bool {
    code.len() == 6 && code.chars().all(|c| c.is_ascii_digit())
}

/// 序列化消息为 JSON。
pub fn serialize_message(msg: &RemoteMessage) -> Result<String, serde_json::Error> {
    serde_json::to_string(msg)
}

/// 从 JSON 反序列化为消息。
pub fn deserialize_message(json: &str) -> Result<RemoteMessage, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_code_is_six_digits() {
        let code = generate_pair_code();
        assert_eq!(code.len(), 6);
        assert!(validate_pair_code(&code));
    }

    #[test]
    fn invalid_pair_codes_rejected() {
        assert!(!validate_pair_code("12345")); // 5 位
        assert!(!validate_pair_code("1234567")); // 7 位
        assert!(!validate_pair_code("12345a")); // 含字母
    }

    #[test]
    fn round_trip_pair_request() {
        let msg = RemoteMessage::PairRequest {
            code: "123456".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::PairRequest { code } => assert_eq!(code, "123456"),
            _ => panic!("expected PairRequest"),
        }
    }

    #[test]
    fn round_trip_list_instances() {
        let msg = RemoteMessage::ListInstances;
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, RemoteMessage::ListInstances));
    }

    #[test]
    fn ping_pong_round_trip() {
        let msg = RemoteMessage::Ping;
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, RemoteMessage::Ping));

        let pong = RemoteMessage::Pong;
        let json = serialize_message(&pong).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, RemoteMessage::Pong));
    }
}

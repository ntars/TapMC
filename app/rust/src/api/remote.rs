//! 遥控协议 FFI（T-M6-01）。
//!
//! 覆盖手册 §4.7：WebSocket + JSON 消息协议定义。

use anyhow::Result;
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

    /// 服务端列表请求（清单二.3：手机端开服台 = 远控）。
    #[serde(rename = "list_servers")]
    ListServers,

    /// 服务端列表响应。
    #[serde(rename = "servers")]
    Servers { servers: Vec<ServerInfo> },

    /// 服务端启停请求。
    #[serde(rename = "server_control")]
    ServerControl { server_id: String, action: String },

    /// 服务端启停结果。
    #[serde(rename = "server_control_result")]
    ServerControlResult { success: bool, message: String },

    /// 控制台命令下发（清单二.3）。
    #[serde(rename = "console_command")]
    ConsoleCommand { server_id: String, command: String },

    /// 控制台输出推送。
    #[serde(rename = "console_output")]
    ConsoleOutput { lines: Vec<ConsoleLine> },

    /// 在线玩家列表请求。
    #[serde(rename = "player_list")]
    PlayerList { server_id: String },

    /// 在线玩家列表响应。
    #[serde(rename = "players")]
    Players { players: Vec<String> },
}

/// 服务端信息（遥控协议用，与 `tapmc-server` 的 ServerSummary 对齐）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub id: String,
    pub name: String,
    pub running: bool,
}

/// 控制台输出行。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleLine {
    pub text: String,
    pub timestamp: u64,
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

/// 初始化遥控服务器（T-M6-02）。返回服务器句柄 ID。
pub fn remote_init_server(bind_addr: String, pairing_expiry_secs: u64) -> Result<String> {
    // 占位：实际应创建 RemoteServer 实例并返回句柄 ID
    let _ = (bind_addr, pairing_expiry_secs);
    Ok("placeholder-server-handle".to_string())
}

/// 生成配对码（T-M6-03）。
pub fn remote_generate_pair_code(_server_handle: String) -> String {
    generate_pair_code()
}

/// 验证配对码格式（T-M6-03）。
pub fn remote_validate_pair_code(code: String) -> bool {
    validate_pair_code(&code)
}

/// 列出所有已配对的会话密钥（T-M6-04）。
pub fn remote_list_sessions(_server_handle: String) -> Result<Vec<String>> {
    // 占位：实际应通过服务器实例列出会话
    Ok(vec![])
}

/// 登出指定会话（T-M6-05）。
pub fn remote_logout(_server_handle: String, _session_key: String) -> Result<()> {
    // 占位：实际应通过服务器实例登出
    Ok(())
}

/// 清理过期的配对会话（T-M6-03）。
pub fn remote_cleanup(_server_handle: String) -> Result<()> {
    // 占位：实际应通过服务器实例清理过期会话
    Ok(())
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

    #[test]
    fn remote_init_server_returns_handle() {
        let handle = remote_init_server("127.0.0.1:0".to_string(), 300).expect("init");
        assert!(!handle.is_empty());
    }

    #[test]
    fn remote_list_sessions_returns_empty() {
        let handle = remote_init_server("127.0.0.1:0".to_string(), 300).expect("init");
        let sessions = remote_list_sessions(handle).expect("list");
        assert!(sessions.is_empty());
    }

    #[test]
    fn remote_generate_pair_code_returns_six_digits() {
        let code = remote_generate_pair_code("handle".to_string());
        assert_eq!(code.len(), 6);
    }

    #[test]
    fn remote_validate_pair_code_works() {
        assert!(remote_validate_pair_code("123456".to_string()));
        assert!(!remote_validate_pair_code("12345".to_string()));
    }

    #[test]
    fn remote_logout_no_panic() {
        let handle = remote_init_server("127.0.0.1:0".to_string(), 300).expect("init");
        remote_logout(handle, "test-key".to_string()).expect("logout");
    }

    #[test]
    fn remote_cleanup_no_panic() {
        let handle = remote_init_server("127.0.0.1:0".to_string(), 300).expect("init");
        remote_cleanup(handle).expect("cleanup");
    }

    #[test]
    fn round_trip_disconnect() {
        let msg = RemoteMessage::Disconnect {
            reason: "test".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::Disconnect { reason } => assert_eq!(reason, "test"),
            _ => panic!("expected Disconnect"),
        }
    }

    #[test]
    fn round_trip_launch() {
        let msg = RemoteMessage::Launch {
            instance_id: "test-instance".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::Launch { instance_id } => assert_eq!(instance_id, "test-instance"),
            _ => panic!("expected Launch"),
        }
    }

    #[test]
    fn round_trip_install_mod() {
        let msg = RemoteMessage::InstallMod {
            instance_id: "test-instance".to_string(),
            project_id: "sodium".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::InstallMod {
                instance_id,
                project_id,
            } => {
                assert_eq!(instance_id, "test-instance");
                assert_eq!(project_id, "sodium");
            }
            _ => panic!("expected InstallMod"),
        }
    }

    #[test]
    fn round_trip_instances() {
        let msg = RemoteMessage::Instances {
            instances: vec![InstanceInfo {
                id: "test".to_string(),
                name: "Test".to_string(),
                mc_version: "1.20.1".to_string(),
            }],
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::Instances { instances } => {
                assert_eq!(instances.len(), 1);
                assert_eq!(instances[0].id, "test");
            }
            _ => panic!("expected Instances"),
        }
    }

    #[test]
    fn round_trip_pair_success() {
        let msg = RemoteMessage::PairSuccess {
            session_key: "test-key".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::PairSuccess { session_key } => assert_eq!(session_key, "test-key"),
            _ => panic!("expected PairSuccess"),
        }
    }

    #[test]
    fn round_trip_pair_failed() {
        let msg = RemoteMessage::PairFailed {
            reason: "invalid code".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::PairFailed { reason } => assert_eq!(reason, "invalid code"),
            _ => panic!("expected PairFailed"),
        }
    }

    #[test]
    fn round_trip_launch_result() {
        let msg = RemoteMessage::LaunchResult {
            success: true,
            message: "launched".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::LaunchResult { success, message } => {
                assert!(success);
                assert_eq!(message, "launched");
            }
            _ => panic!("expected LaunchResult"),
        }
    }

    #[test]
    fn round_trip_install_result() {
        let msg = RemoteMessage::InstallResult {
            success: true,
            message: "installed".to_string(),
        };
        let json = serialize_message(&msg).expect("serialize");
        let decoded: RemoteMessage = deserialize_message(&json).expect("deserialize");
        match decoded {
            RemoteMessage::InstallResult { success, message } => {
                assert!(success);
                assert_eq!(message, "installed");
            }
            _ => panic!("expected InstallResult"),
        }
    }
}

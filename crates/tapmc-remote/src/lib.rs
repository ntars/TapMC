//! tapmc-remote — 遥控服务端（T-M6-02…07）+ 联机接入（清单七）。
//!
//! 覆盖手册 §4.7：WebSocket + JSON 消息协议。
//! `connection` 模块是玩家互相对局的接入参数面（LAN/P2P 打洞/自建中转），
//! 与遥控（手机操作自己的电脑）是两件事。

#![forbid(unsafe_code)]
#![expect(dead_code)]

pub mod connection;

use std::collections::HashMap;
use uuid::Uuid;

/// 会话信息。
#[derive(Debug, Clone)]
struct Session {
    /// 配对码（临时凭证，过期后作废）。
    code: String,
    /// 会话密钥（长期凭证）。
    session_key: String,
    /// 配对时间戳（秒）。
    paired_at: u64,
}

/// 会话管理器。
struct SessionManager {
    /// 配对码 → 会话映射（用于快速查找）。
    code_to_session: HashMap<String, Session>,
    /// 会话密钥 → 会话映射（用于鉴权）。
    key_to_session: HashMap<String, Session>,
}

impl SessionManager {
    fn new() -> Self {
        Self {
            code_to_session: HashMap::new(),
            key_to_session: HashMap::new(),
        }
    }

    /// 创建配对会话。返回配对码和会话密钥。
    fn create_pairing_session(&mut self) -> (String, String) {
        let code = generate_pair_code();
        let session_key = Uuid::new_v4().to_string();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let session = Session {
            code: code.clone(),
            session_key: session_key.clone(),
            paired_at: now,
        };

        self.code_to_session.insert(code.clone(), session.clone());
        self.key_to_session.insert(session_key.clone(), session);

        (code, session_key)
    }

    /// 验证会话密钥是否有效。
    fn validate_session(&self, session_key: &str) -> Option<Session> {
        self.key_to_session.get(session_key).cloned()
    }

    /// 移除配对会话（过期清理）。
    fn remove_pairing(&mut self, code: &str) {
        if let Some(session) = self.code_to_session.remove(code) {
            self.key_to_session.remove(&session.session_key);
        }
    }

    /// 移除会话（登出）。
    fn remove_session(&mut self, session_key: &str) {
        if let Some(session) = self.key_to_session.remove(session_key) {
            self.code_to_session.remove(&session.code);
        }
    }

    /// 列出所有会话密钥。
    fn list_session_keys(&self) -> Vec<String> {
        self.key_to_session
            .values()
            .map(|s| s.session_key.clone())
            .collect()
    }

    /// 清理过期的配对会话（T-M6-03）。
    fn cleanup_expired(&mut self, max_age_secs: u64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let expired_codes: Vec<String> = self
            .code_to_session
            .iter()
            .filter(|(_, s)| now - s.paired_at > max_age_secs)
            .map(|(code, _)| code.clone())
            .collect();

        for code in expired_codes {
            self.remove_pairing(&code);
        }
    }
}

/// 遥控服务器配置。
#[derive(Debug, Clone)]
pub struct RemoteServerConfig {
    /// 监听地址。
    pub bind_addr: String,
    /// 配对码过期时间（秒）。默认 300 秒（5 分钟）。
    pub pairing_expiry_secs: u64,
}

impl Default for RemoteServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:0".to_string(), // 0 = 系统分配端口
            pairing_expiry_secs: 300,
        }
    }
}

/// 遥控服务器。
pub struct RemoteServer {
    config: RemoteServerConfig,
    session_manager: SessionManager,
}

impl RemoteServer {
    /// 创建一个新的遥控服务器。
    pub fn new(config: RemoteServerConfig) -> Self {
        Self {
            config,
            session_manager: SessionManager::new(),
        }
    }

    /// 生成配对码。
    pub fn generate_pair_code(&self) -> String {
        generate_pair_code()
    }

    /// 验证配对码格式。
    pub fn validate_pair_code(&self, code: &str) -> bool {
        validate_pair_code(code)
    }

    /// 列出所有已配对的会话密钥。
    pub fn list_sessions(&self) -> Vec<String> {
        self.session_manager.list_session_keys()
    }

    /// 登出指定会话。
    pub fn logout(&mut self, session_key: &str) {
        self.session_manager.remove_session(session_key);
    }

    /// 清理过期的配对会话。
    pub fn cleanup(&mut self) {
        self.session_manager
            .cleanup_expired(self.config.pairing_expiry_secs);
    }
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

/// API 模块（复用 FFI 定义）。
pub mod api {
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

    /// 序列化消息为 JSON。
    pub fn serialize_message(msg: &RemoteMessage) -> Result<String, serde_json::Error> {
        serde_json::to_string(msg)
    }

    /// 从 JSON 反序列化为消息。
    pub fn deserialize_message(json: &str) -> Result<RemoteMessage, serde_json::Error> {
        serde_json::from_str(json)
    }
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
        let msg = api::RemoteMessage::PairRequest {
            code: "123456".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::PairRequest { code } => assert_eq!(code, "123456"),
            _ => panic!("expected PairRequest"),
        }
    }

    #[test]
    fn round_trip_list_instances() {
        let msg = api::RemoteMessage::ListInstances;
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, api::RemoteMessage::ListInstances));
    }

    #[test]
    fn ping_pong_round_trip() {
        let msg = api::RemoteMessage::Ping;
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, api::RemoteMessage::Ping));

        let pong = api::RemoteMessage::Pong;
        let json = api::serialize_message(&pong).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        assert!(matches!(decoded, api::RemoteMessage::Pong));
    }

    #[test]
    fn session_manager_creates_pairing_session() {
        let mut sm = SessionManager::new();
        let (code, session_key) = sm.create_pairing_session();

        assert_eq!(code.len(), 6);
        assert!(!session_key.is_empty());

        // 验证会话可以查找
        let found = sm.validate_session(&session_key);
        assert!(found.is_some());
        assert_eq!(found.unwrap().code, code);

        // 验证配对码可以查找
        assert!(sm.code_to_session.contains_key(&code));
    }

    #[test]
    fn session_manager_removes_session() {
        let mut sm = SessionManager::new();
        let (_code, session_key) = sm.create_pairing_session();

        // 验证存在
        assert!(sm.validate_session(&session_key).is_some());

        // 移除后不存在
        sm.remove_session(&session_key);
        assert!(!sm.key_to_session.contains_key(&session_key));
    }

    #[test]
    fn session_manager_cleanup_expired() {
        let mut sm = SessionManager::new();

        // 创建会话（paired_at 是当前时间）
        let (code, session_key) = sm.create_pairing_session();

        // 手动修改 paired_at 为过期时间
        let expired_time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            - 600; // 10 分钟前

        if let Some(session) = sm.code_to_session.get_mut(&code) {
            session.paired_at = expired_time;
        }

        // 清理 300 秒过期的会话
        sm.cleanup_expired(300);

        // 应该被清理
        assert!(!sm.code_to_session.contains_key(&code));
        assert!(!sm.key_to_session.contains_key(&session_key));
    }

    #[test]
    fn session_manager_list_sessions() {
        let mut sm = SessionManager::new();

        assert!(sm.list_session_keys().is_empty());

        let (_code1, key1) = sm.create_pairing_session();
        let (_code2, key2) = sm.create_pairing_session();

        let keys = sm.list_session_keys();
        assert_eq!(keys.len(), 2);
        assert!(keys.contains(&key1));
        assert!(keys.contains(&key2));
    }

    #[test]
    fn round_trip_disconnect() {
        let msg = api::RemoteMessage::Disconnect {
            reason: "test".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::Disconnect { reason } => assert_eq!(reason, "test"),
            _ => panic!("expected Disconnect"),
        }
    }

    #[test]
    fn round_trip_launch() {
        let msg = api::RemoteMessage::Launch {
            instance_id: "test-instance".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::Launch { instance_id } => assert_eq!(instance_id, "test-instance"),
            _ => panic!("expected Launch"),
        }
    }

    #[test]
    fn round_trip_install_mod() {
        let msg = api::RemoteMessage::InstallMod {
            instance_id: "test-instance".to_string(),
            project_id: "sodium".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::InstallMod {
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
        let msg = api::RemoteMessage::Instances {
            instances: vec![api::InstanceInfo {
                id: "test".to_string(),
                name: "Test".to_string(),
                mc_version: "1.20.1".to_string(),
            }],
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::Instances { instances } => {
                assert_eq!(instances.len(), 1);
                assert_eq!(instances[0].id, "test");
            }
            _ => panic!("expected Instances"),
        }
    }

    #[test]
    fn round_trip_pair_success() {
        let msg = api::RemoteMessage::PairSuccess {
            session_key: "test-key".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::PairSuccess { session_key } => assert_eq!(session_key, "test-key"),
            _ => panic!("expected PairSuccess"),
        }
    }

    #[test]
    fn round_trip_pair_failed() {
        let msg = api::RemoteMessage::PairFailed {
            reason: "invalid code".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::PairFailed { reason } => assert_eq!(reason, "invalid code"),
            _ => panic!("expected PairFailed"),
        }
    }

    #[test]
    fn round_trip_launch_result() {
        let msg = api::RemoteMessage::LaunchResult {
            success: true,
            message: "launched".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::LaunchResult { success, message } => {
                assert!(success);
                assert_eq!(message, "launched");
            }
            _ => panic!("expected LaunchResult"),
        }
    }

    #[test]
    fn round_trip_install_result() {
        let msg = api::RemoteMessage::InstallResult {
            success: true,
            message: "installed".to_string(),
        };
        let json = api::serialize_message(&msg).expect("serialize");
        let decoded: api::RemoteMessage = api::deserialize_message(&json).expect("deserialize");
        match decoded {
            api::RemoteMessage::InstallResult { success, message } => {
                assert!(success);
                assert_eq!(message, "installed");
            }
            _ => panic!("expected InstallResult"),
        }
    }

    #[test]
    fn remote_server_creates_pairing_session() {
        let mut server = RemoteServer::new(RemoteServerConfig::default());

        // 验证可以生成配对码
        let code = server.generate_pair_code();
        assert_eq!(code.len(), 6);

        // 验证可以列出会话（初始为空）
        assert!(server.list_sessions().is_empty());

        // 验证可以登出（不会 panic）
        server.logout("non-existent");
    }

    #[test]
    fn remote_server_validates_pair_code() {
        let server = RemoteServer::new(RemoteServerConfig::default());

        assert!(server.validate_pair_code("123456"));
        assert!(!server.validate_pair_code("12345"));
        assert!(!server.validate_pair_code("1234567"));
    }

    #[test]
    fn remote_server_cleanup() {
        let mut server = RemoteServer::new(RemoteServerConfig::default());

        // 清理不会 panic
        server.cleanup();
    }
}

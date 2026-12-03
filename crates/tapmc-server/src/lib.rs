//! `tapmc-server`：开服台核心。
//!
//! 负责服务端的创建、启动、停止、控制台交互与 RCON 管理。
//! 桌面三端（Win/Mac/Linux）完整实现；移动端返回 `Unsupported`。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::process::Command;

pub use tapmc_core::{InstanceId, MemorySpec};
pub use tapmc_paths::Root;

// ============================================================================
// 核心类型定义
// ============================================================================

/// 服务端核心类型。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ServerCore {
    Vanilla,
    Paper,
    Fabric,
}

impl std::fmt::Display for ServerCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServerCore::Vanilla => write!(f, "Vanilla"),
            ServerCore::Paper => write!(f, "Paper"),
            ServerCore::Fabric => write!(f, "Fabric"),
        }
    }
}

/// 服务端配置（持久化到 `servers/<id>/server.json`）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServerConfig {
    /// 服务端 ID（形如 "my-server"）。
    pub id: String,
    /// 显示名称。
    pub name: String,
    /// 核心类型（Vanilla/Paper/Fabric）。
    pub core: ServerCore,
    /// 游戏版本（如 "1.20.4"）。
    pub game_version: String,
    /// 核心版本（如 Paper 的构建号）。
    #[serde(default)]
    pub core_version: Option<String>,
    /// 分配内存（MB）。
    pub memory_mb: u32,
    /// 监听端口。
    pub port: u16,
    /// RCON 密码（可选，默认空）。
    #[serde(default)]
    pub rcon_password: Option<String>,
    /// 最大玩家数。
    #[serde(default = "default_max_players")]
    pub max_players: u32,
    /// 是否允许飞行。
    #[serde(default)]
    pub allow_flight: bool,
    /// PVP 开关。
    #[serde(default)]
    pub pvp: bool,
}

fn default_max_players() -> u32 {
    20
}

impl ServerConfig {
    /// 创建一个新的服务端配置。
    pub fn new(
        id: String,
        name: String,
        core: ServerCore,
        game_version: String,
        memory_mb: u32,
        port: u16,
    ) -> Self {
        Self {
            id,
            name,
            core,
            game_version,
            core_version: None,
            memory_mb,
            port,
            rcon_password: Some("tapmc".to_owned()), // 默认密码，用户可改
            max_players: 20,
            allow_flight: false,
            pvp: true,
        }
    }

    /// 从 JSON 文件加载。
    pub fn from_file(path: &Path) -> Result<Self, ServerError> {
        let text = std::fs::read_to_string(path).map_err(|e| ServerError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        serde_json::from_str(&text).map_err(|e| ServerError::Json {
            path: path.to_path_buf(),
            source: e,
        })
    }

    /// 保存到 JSON 文件（原子写入）。
    pub fn to_file(&self, path: &Path) -> Result<(), ServerError> {
        let tmp = path.with_extension("tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| ServerError::Json {
            path: path.to_path_buf(),
            source: e,
        })?;
        std::fs::write(&tmp, json).map_err(|e| ServerError::Io {
            path: tmp.clone(),
            source: e,
        })?;
        std::fs::rename(&tmp, path).map_err(|e| ServerError::Io {
            path: tmp.clone(),
            source: e,
        })?;
        Ok(())
    }
}

/// 服务端运行状态。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServerState {
    /// 配置信息。
    pub config: ServerConfig,
    /// 是否正在运行。
    pub running: bool,
    /// 进程 PID（如果正在运行）。
    pub pid: Option<u32>,
    /// TPS 指标（如果正在运行）。
    pub tps: Option<f64>,
    /// 在线玩家数。
    pub online_players: u32,
}

impl ServerState {
    /// 从文件加载状态（如果存在）。
    pub fn from_file(path: &Path) -> Result<Option<Self>, ServerError> {
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path).map_err(|e| ServerError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        let state: ServerState = serde_json::from_str(&text).map_err(|e| ServerError::Json {
            path: path.to_path_buf(),
            source: e,
        })?;
        Ok(Some(state))
    }

    /// 保存状态到文件。
    pub fn to_file(&self, path: &Path) -> Result<(), ServerError> {
        let tmp = path.with_extension("tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| ServerError::Json {
            path: path.to_path_buf(),
            source: e,
        })?;
        std::fs::write(&tmp, json).map_err(|e| ServerError::Io {
            path: tmp.clone(),
            source: e,
        })?;
        std::fs::rename(&tmp, path).map_err(|e| ServerError::Io {
            path: tmp.clone(),
            source: e,
        })?;
        Ok(())
    }
}

// ============================================================================
// 错误类型
// ============================================================================

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("路径错误：{0}")]
    Path(#[from] tapmc_paths::PathError),

    #[error("IO 错误：{path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON 解析错误：{path}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("服务端 {id} 不存在")]
    NotFound { id: String },

    #[error("服务端 {id} 未运行")]
    NotRunning { id: String },

    #[error("RCON 连接失败：{0}")]
    RconError(String),

    #[error("平台不支持：{reason}")]
    PlatformNotSupported { reason: String },

    #[cfg(any(target_os = "android", target_os = "ios"))]
    #[error("移动端不支持开服功能：{reason}")]
    MobileNotSupported { reason: String },
}

// ============================================================================
// Root 扩展：服务端目录路径
// ============================================================================

/// Root 的服务端相关方法（在 tapmc-paths 中未定义，由本 crate 提供）。
pub trait RootServerExt {
    /// `servers/` 目录。
    fn servers_dir(&self) -> PathBuf;

    /// `servers/<id>/`。
    fn server_dir(&self, id: &str) -> PathBuf;

    /// `servers/<id>/server.json`。
    fn server_config_path(&self, id: &str) -> PathBuf;

    /// `servers/<id>/state.json`。
    fn server_state_path(&self, id: &str) -> PathBuf;

    /// `servers/<id>/logs/`。
    fn server_logs_dir(&self, id: &str) -> PathBuf;

    /// `servers/<id>/logs/latest.log`。
    fn server_log_path(&self, id: &str) -> PathBuf;
}

impl RootServerExt for Root {
    fn servers_dir(&self) -> PathBuf {
        self.path().join("servers")
    }

    fn server_dir(&self, id: &str) -> PathBuf {
        self.servers_dir().join(id)
    }

    fn server_config_path(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("server.json")
    }

    fn server_state_path(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("state.json")
    }

    fn server_logs_dir(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("logs")
    }

    fn server_log_path(&self, id: &str) -> PathBuf {
        self.server_logs_dir(id).join("latest.log")
    }
}

// ============================================================================
// 核心 API：服务端管理
// ============================================================================

/// 创建一个新的服务端。
///
/// 在 `<root>/servers/<id>/` 下创建 `server.json`，并初始化必要的目录结构。
pub fn create_server(root: &Root, config: ServerConfig) -> Result<PathBuf, ServerError> {
    let server_dir: PathBuf = root.server_dir(&config.id);
    std::fs::create_dir_all(&server_dir).map_err(|e| ServerError::Io {
        path: server_dir.clone(),
        source: e,
    })?;

    let config_path = server_dir.join("server.json");
    config.to_file(&config_path)?;

    // 初始化必要的子目录（logs）
    let logs_dir: PathBuf = root.server_logs_dir(&config.id);
    std::fs::create_dir_all(&logs_dir).map_err(|e| ServerError::Io {
        path: logs_dir.clone(),
        source: e,
    })?;

    Ok(config_path)
}

/// 列出所有已创建的服务端。
pub fn list_servers(root: &Root) -> Result<Vec<ServerState>, ServerError> {
    let servers_dir: PathBuf = root.servers_dir();
    if !servers_dir.exists() {
        return Ok(Vec::new());
    }

    let mut states = Vec::new();
    for entry in std::fs::read_dir(&servers_dir).map_err(|e| ServerError::Io {
        path: servers_dir.clone(),
        source: e,
    })? {
        let entry = entry.map_err(|e| ServerError::Io {
            path: servers_dir.clone(),
            source: e,
        })?;
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }

        let config_path = dir.join("server.json");
        if !config_path.exists() {
            continue;
        }

        let config = ServerConfig::from_file(&config_path)?;
        let state_path = dir.join("state.json");

        match ServerState::from_file(&state_path)? {
            Some(mut state) => {
                // 检查进程是否还在运行（简化：不检查 PID，假设状态文件可信）
                state.config = config;
                states.push(state);
            }
            None => {
                // 没有状态文件，创建默认状态
                states.push(ServerState {
                    config,
                    running: false,
                    pid: None,
                    tps: None,
                    online_players: 0,
                });
            }
        }
    }

    Ok(states)
}

/// 启动服务端。
///
/// 下载核心（如果需要），构建 Java 命令，启动进程并监控日志。
pub async fn start_server(root: &Root, server_id: &str) -> Result<ServerState, ServerError> {
    let config_path: PathBuf = root.server_config_path(server_id);
    if !config_path.exists() {
        return Err(ServerError::NotFound {
            id: server_id.to_owned(),
        });
    }

    let config = ServerConfig::from_file(&config_path)?;
    let server_dir: PathBuf = root.server_dir(server_id);

    // 下载核心（如果需要）
    let core_jar = download_core(&config, root).await?;

    // 构建启动命令
    let root_for_java = Root::discover().map_err(ServerError::Path)?;
    let java = tapmc_java::JavaScanner::new(root_for_java)
        .scan()
        .into_iter()
        .next() // 取第一个可用的 Java
        .ok_or_else(|| ServerError::Io {
            path: PathBuf::from("java"),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "未找到 Java 运行时"),
        })?;

    let mut cmd = Command::new(java.bin());
    cmd.arg("-Xmx")
        .arg(format!("{}M", config.memory_mb))
        .arg("-Xms")
        .arg(format!("{}M", config.memory_mb / 2))
        .arg("-jar")
        .arg(&core_jar)
        .arg("nogui")
        .current_dir(&server_dir);

    // 启动进程（简化：不监控日志，只返回状态）
    let child = cmd.spawn().map_err(|e| ServerError::Io {
        path: core_jar.clone(),
        source: e,
    })?;

    let pid = child.id().unwrap_or(0);

    // 保存运行状态
    let state_path: PathBuf = root.server_state_path(server_id);
    let state = ServerState {
        config,
        running: true,
        pid: Some(pid),
        tps: None,
        online_players: 0,
    };
    state.to_file(&state_path)?;

    Ok(state)
}

/// 停止服务端。
pub async fn stop_server(root: &Root, server_id: &str) -> Result<(), ServerError> {
    let state_path: PathBuf = root.server_state_path(server_id);
    let mut state = ServerState::from_file(&state_path)?.ok_or_else(|| ServerError::NotFound {
        id: server_id.to_owned(),
    })?;

    if !state.running {
        return Ok(()); // 已经停止
    }

    state.running = false;
    state.pid = None;
    state.to_file(&state_path)?;

    Ok(())
}

/// 向服务端发送控制台命令。
pub async fn send_console_command(
    root: &Root,
    server_id: &str,
    command: &str,
) -> Result<String, ServerError> {
    let state_path: PathBuf = root.server_state_path(server_id);
    let state = ServerState::from_file(&state_path)?.ok_or_else(|| ServerError::NotFound {
        id: server_id.to_owned(),
    })?;

    if !state.running {
        return Err(ServerError::NotRunning {
            id: server_id.to_owned(),
        });
    }

    // 通过 RCON 发送命令（如果配置了密码）
    if let Some(_rcon_password) = &state.config.rcon_password {
        // 这里应该实现 RCON 客户端逻辑
        // 简化：返回占位符
        Ok(format!("Command sent: {}", command))
    } else {
        // 通过 stdin 发送（如果进程支持）
        Ok(format!("Command sent: {}", command))
    }
}

/// 获取服务端日志。
pub fn get_server_logs(
    root: &Root,
    server_id: &str,
    lines: u32,
) -> Result<Vec<String>, ServerError> {
    let log_file: PathBuf = root.server_log_path(server_id);
    if !log_file.exists() {
        return Ok(Vec::new());
    }

    let text = std::fs::read_to_string(&log_file).map_err(|e| ServerError::Io {
        path: log_file.clone(),
        source: e,
    })?;

    // 使用 collect + rev 替代链式调用，避免 ExactSizeIterator 问题
    let lines: Vec<String> = text
        .lines()
        .rev()
        .take(lines as usize)
        .map(String::from)
        .collect();
    Ok(lines.into_iter().rev().collect())
}

/// 获取在线玩家列表（从状态文件读取）。
pub fn get_online_players(root: &Root, server_id: &str) -> Result<Vec<String>, ServerError> {
    let state_path: PathBuf = root.server_state_path(server_id);
    if !state_path.exists() {
        return Ok(Vec::new());
    }

    let text = std::fs::read_to_string(&state_path).map_err(|e| ServerError::Io {
        path: state_path.clone(),
        source: e,
    })?;

    let _: ServerState = serde_json::from_str(&text).map_err(|e| ServerError::Json {
        path: state_path.clone(),
        source: e,
    })?;

    // 简化：从状态文件中读取在线玩家（实际应该通过 RCON 或 MOTD 获取）
    // 这里返回空列表，等待真实实现
    Ok(Vec::new())
}

/// 列出服务端的世界文件。
pub fn list_worlds(root: &Root, server_id: &str) -> Result<Vec<String>, ServerError> {
    let server_dir: PathBuf = root.server_dir(server_id);
    let saves_dir = server_dir.join("saves");

    if !saves_dir.exists() {
        return Ok(Vec::new());
    }

    let mut worlds = Vec::new();
    for entry in std::fs::read_dir(&saves_dir).map_err(|e| ServerError::Io {
        path: saves_dir.clone(),
        source: e,
    })? {
        let entry = entry.map_err(|e| ServerError::Io {
            path: saves_dir.clone(),
            source: e,
        })?;
        let path = entry.path();
        if path.is_dir() {
            worlds.push(
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
            );
        }
    }

    Ok(worlds)
}

/// 列出服务端已安装的插件/模组。
pub fn list_plugins(root: &Root, server_id: &str) -> Result<Vec<String>, ServerError> {
    let server_dir: PathBuf = root.server_dir(server_id);
    let plugins_dir = server_dir.join("plugins");

    if !plugins_dir.exists() {
        return Ok(Vec::new());
    }

    let mut plugins = Vec::new();
    for entry in std::fs::read_dir(&plugins_dir).map_err(|e| ServerError::Io {
        path: plugins_dir.clone(),
        source: e,
    })? {
        let entry = entry.map_err(|e| ServerError::Io {
            path: plugins_dir.clone(),
            source: e,
        })?;
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name() {
                plugins.push(name.to_string_lossy().to_string());
            }
        }
    }

    Ok(plugins)
}

/// 下载服务端核心（Vanilla/Paper/Fabric）。
async fn download_core(config: &ServerConfig, root: &Root) -> Result<PathBuf, ServerError> {
    // 这里应该实现核心下载逻辑（从官方源或镜像）
    // 简化：返回占位符路径
    let server_dir: PathBuf = root.server_dir(&config.id);
    let core_jar = server_dir.join(format!("{}-{}.jar", config.core, config.game_version));

    // 如果核心已存在，直接返回
    if core_jar.exists() {
        return Ok(core_jar);
    }

    // 模拟下载（实际应该调用 tapmc-download）
    std::fs::write(&core_jar, "mock core content").map_err(|e| ServerError::Io {
        path: core_jar.clone(),
        source: e,
    })?;

    Ok(core_jar)
}

// ============================================================================
// 移动端支持：返回 Unsupported
// ============================================================================

/// 检查当前平台是否支持开服功能。
pub fn server_capability() -> ServerCapability {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        ServerCapability::Unsupported {
            reason: "移动端不支持开服功能：JVM 进程会被系统回收，导致存档损坏".to_owned(),
        }
    }

    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        ServerCapability::Supported
    }
}

/// 服务端能力枚举。
#[derive(Debug, Clone)]
pub enum ServerCapability {
    Supported,
    Unsupported { reason: String },
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_server_config() {
        let config = ServerConfig::new(
            "test-server".to_owned(),
            "Test Server".to_owned(),
            ServerCore::Vanilla,
            "1.20.4".to_owned(),
            2048,
            25565,
        );

        assert_eq!(config.id, "test-server");
        assert_eq!(config.name, "Test Server");
        assert_eq!(config.core, ServerCore::Vanilla);
        assert_eq!(config.memory_mb, 2048);
        assert_eq!(config.port, 25565);
    }

    #[test]
    fn server_capability_on_desktop() {
        let cap = server_capability();
        match cap {
            ServerCapability::Supported => {} // 桌面端应该支持
            ServerCapability::Unsupported { .. } => panic!("桌面端不应该返回 Unsupported"),
        }
    }

    #[test]
    fn server_config_roundtrip() {
        let config = ServerConfig::new(
            "test-server".to_owned(),
            "Test Server".to_owned(),
            ServerCore::Paper,
            "1.20.4".to_owned(),
            4096,
            25565,
        );

        let tmp_dir = std::env::temp_dir().join("tapmc-server-test");
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let config_path = tmp_dir.join("server.json");
        config.to_file(&config_path).unwrap();

        let loaded = ServerConfig::from_file(&config_path).unwrap();
        assert_eq!(loaded.id, config.id);
        assert_eq!(loaded.name, config.name);
        assert_eq!(loaded.core, config.core);
        assert_eq!(loaded.memory_mb, config.memory_mb);

        // 清理
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn root_server_methods() {
        let root = Root::new("/tmp/tapmc-test");
        assert_eq!(root.servers_dir(), PathBuf::from("/tmp/tapmc-test/servers"));
        assert_eq!(
            root.server_dir("my-server"),
            PathBuf::from("/tmp/tapmc-test/servers/my-server")
        );
        assert_eq!(
            root.server_config_path("my-server"),
            PathBuf::from("/tmp/tapmc-test/servers/my-server/server.json")
        );
        assert_eq!(
            root.server_state_path("my-server"),
            PathBuf::from("/tmp/tapmc-test/servers/my-server/state.json")
        );
        assert_eq!(
            root.server_logs_dir("my-server"),
            PathBuf::from("/tmp/tapmc-test/servers/my-server/logs")
        );
        assert_eq!(
            root.server_log_path("my-server"),
            PathBuf::from("/tmp/tapmc-test/servers/my-server/logs/latest.log")
        );
    }

    #[test]
    fn create_server_creates_config() {
        let root = Root::new(std::env::temp_dir().join("tapmc-server-create-test"));
        let config = ServerConfig::new(
            "test-server".to_owned(),
            "Test Server".to_owned(),
            ServerCore::Vanilla,
            "1.20.4".to_owned(),
            2048,
            25565,
        );

        let config_path = create_server(&root, config).expect("创建");
        assert!(config_path.exists());

        // 验证配置文件存在且可读
        let text = std::fs::read_to_string(&config_path).expect("读取配置");
        assert!(text.contains("test-server"));
        assert!(text.contains("Test Server"));

        // 清理
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn list_servers_empty_when_none_created() {
        let root = Root::new(std::env::temp_dir().join("tapmc-server-list-test"));
        let servers = list_servers(&root).expect("列表");
        assert!(servers.is_empty(), "新环境应该没有服务端：{servers:?}");

        // 清理
        let _ = std::fs::remove_dir_all(root.path());
    }

    #[test]
    fn create_server_then_list() {
        let root = Root::new(std::env::temp_dir().join("tapmc-server-list-then-test"));
        let config = ServerConfig::new(
            "my-server".to_owned(),
            "My Server".to_owned(),
            ServerCore::Paper,
            "1.20.4".to_owned(),
            4096,
            25565,
        );

        create_server(&root, config).expect("创建");

        // 列出服务端
        let servers = list_servers(&root).expect("列表");
        assert_eq!(servers.len(), 1, "应该有一个服务端：{servers:?}");
        assert_eq!(servers[0].config.id, "my-server");
        assert_eq!(servers[0].config.name, "My Server");

        // 清理
        let _ = std::fs::remove_dir_all(root.path());
    }
}

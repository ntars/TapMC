//! 开服台 FFI 出口（T-M3-07 ~ T-M3-13）。
//!
//! 遵循 `instance.rs` 的约定：全部 owned 类型，无生命周期。

use anyhow::{Context, Result};
use tapmc_server::{ServerCapability, ServerConfig, ServerCore, ServerState};

/// 服务端列表项（首屏展示用）。
#[derive(Debug, Clone)]
pub struct ServerSummary {
    pub id: String,
    pub name: String,
    pub core: String,
    pub game_version: String,
    pub port: u16,
    pub running: bool,
}

impl From<ServerState> for ServerSummary {
    fn from(state: ServerState) -> Self {
        let core = match state.config.core {
            tapmc_server::ServerCore::Vanilla => "vanilla".to_owned(),
            tapmc_server::ServerCore::Paper => "paper".to_owned(),
            tapmc_server::ServerCore::Fabric => "fabric".to_owned(),
        };
        ServerSummary {
            id: state.config.id,
            name: state.config.name,
            core,
            game_version: state.config.game_version,
            port: state.config.port,
            running: state.running,
        }
    }
}

/// 创建服务端请求。
#[derive(Debug)]
pub struct CreateServerRequest {
    pub id: String,
    pub name: String,
    pub core: String, // "vanilla" / "paper" / "fabric"
    pub game_version: String,
    pub memory_mb: u32,
    pub port: u16,
}

/// 控制台命令请求。
#[derive(Debug)]
pub struct ConsoleCommandRequest {
    pub server_id: String,
    pub command: String,
}

/// 控制台日志行。
#[derive(Debug, Clone)]
pub struct LogLine {
    pub content: String,
}

/// 列出全部服务端。
pub fn list_servers() -> Result<Vec<ServerSummary>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    let states = tapmc_server::list_servers(&root)?;
    Ok(states.into_iter().map(ServerSummary::from).collect())
}

/// 创建服务端。
pub fn create_server(req: CreateServerRequest) -> Result<String> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;

    let core = match req.core.as_str() {
        "vanilla" => ServerCore::Vanilla,
        "paper" => ServerCore::Paper,
        "fabric" => ServerCore::Fabric,
        _ => anyhow::bail!("不支持的核心类型：{}", req.core),
    };

    let config = ServerConfig::new(
        req.id,
        req.name,
        core,
        req.game_version,
        req.memory_mb,
        req.port,
    );

    let config_path = tapmc_server::create_server(&root, config)?;
    Ok(config_path.to_string_lossy().into_owned())
}

/// 启动服务端。
pub async fn start_server(server_id: String) -> Result<ServerSummary> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    let state = tapmc_server::start_server(&root, &server_id).await?;
    Ok(ServerSummary::from(state))
}

/// 停止服务端。
pub async fn stop_server(server_id: String) -> Result<()> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_server::stop_server(&root, &server_id)
        .await
        .map_err(|e| anyhow::anyhow!(e))
}

/// 发送控制台命令。
pub async fn send_console_command(req: ConsoleCommandRequest) -> Result<String> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_server::send_console_command(&root, &req.server_id, &req.command)
        .await
        .map_err(|e| anyhow::anyhow!(e))
}

/// 获取服务端日志。
pub fn get_server_logs(server_id: String, lines: u32) -> Result<Vec<LogLine>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    let logs = tapmc_server::get_server_logs(&root, &server_id, lines)?;
    Ok(logs.into_iter().map(|l| LogLine { content: l }).collect())
}

/// 检查平台是否支持开服。
pub fn server_capability() -> String {
    match tapmc_server::server_capability() {
        ServerCapability::Supported => "supported".to_owned(),
        ServerCapability::Unsupported { reason } => format!("unsupported: {}", reason),
    }
}

/// 获取在线玩家列表（通过 RCON `list players` 命令）。
pub async fn get_online_players(server_id: String) -> Result<Vec<String>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_server::get_online_players(&root, &server_id)
        .await
        .map_err(|e| anyhow::anyhow!(e))
}

/// 列出服务端的世界文件。
pub fn list_worlds(server_id: String) -> Result<Vec<String>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_server::list_worlds(&root, &server_id).map_err(|e| anyhow::anyhow!(e))
}

/// 列出服务端已安装的插件/模组。
pub fn list_plugins(server_id: String) -> Result<Vec<String>> {
    let root = tapmc_paths::Root::discover().context("定位 TapMC 根目录失败")?;
    tapmc_server::list_plugins(&root, &server_id).map_err(|e| anyhow::anyhow!(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_temp_root() -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
        let guard = crate::api::env_lock();
        let dir = tempfile::tempdir().expect("临时目录");
        std::env::set_var("TAPMC_ROOT", dir.path());
        (dir, guard)
    }

    #[test]
    fn create_server_creates_config() {
        let (_root, _guard) = with_temp_root();

        let req = CreateServerRequest {
            id: "test-server".to_owned(),
            name: "Test Server".to_owned(),
            core: "vanilla".to_owned(),
            game_version: "1.20.4".to_owned(),
            memory_mb: 2048,
            port: 25565,
        };

        let config_path = create_server(req).expect("创建");
        assert!(config_path.contains("test-server"));

        // 验证配置文件存在且可读
        let text = std::fs::read_to_string(&config_path).expect("读取配置");
        assert!(text.contains("test-server"));
        assert!(text.contains("Test Server"));
    }

    #[test]
    fn list_servers_empty_when_none_created() {
        let (_root, _guard) = with_temp_root();

        let servers = list_servers().expect("列表");
        assert!(servers.is_empty(), "新环境应该没有服务端：{servers:?}");
    }

    #[test]
    fn server_capability_on_desktop() {
        let cap = server_capability();
        assert_eq!(cap, "supported", "桌面端应该返回 supported");
    }

    #[test]
    fn create_server_invalid_core_fails() {
        let (_root, _guard) = with_temp_root();

        let req = CreateServerRequest {
            id: "bad-server".to_owned(),
            name: "Bad Server".to_owned(),
            core: "invalid-core".to_owned(), // 不支持的核心类型
            game_version: "1.20.4".to_owned(),
            memory_mb: 1024,
            port: 25565,
        };

        let err = create_server(req).expect_err("无效核心类型应该报错");
        assert!(err.to_string().contains("不支持的核心类型"));
    }

    #[test]
    fn create_server_then_list() {
        let (_root, _guard) = with_temp_root();

        // 创建服务端
        create_server(CreateServerRequest {
            id: "my-server".to_owned(),
            name: "My Server".to_owned(),
            core: "paper".to_owned(),
            game_version: "1.20.4".to_owned(),
            memory_mb: 4096,
            port: 25565,
        })
        .expect("创建");

        // 列出服务端
        let servers = list_servers().expect("列表");
        assert_eq!(servers.len(), 1, "应该有一个服务端：{servers:?}");
        assert_eq!(servers[0].id, "my-server");
        assert_eq!(servers[0].name, "My Server");
        assert_eq!(servers[0].core, "paper");
    }
}

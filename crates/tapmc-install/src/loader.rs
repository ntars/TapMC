//! 加载器安装的公共契约。
//!
//! 八种加载器里，Fabric/Quilt/Legacy Fabric 走「meta 给 profile JSON、我们自己下库」，
//! Forge/NeoForge 走「跑官方 installer、读它写的版本 JSON」，OptiFine 只引导。
//! 三条路径的**产出形状一致**——一份合并好的 `versions/<id>/<id>.json`——所以启动层
//! 不必知道自己是哪种加载器启动的。

use std::path::PathBuf;
use std::sync::Arc;

use tapmc_download::Downloader;
use tapmc_java::JavaRuntime;
use tapmc_meta::VersionJson;
use tapmc_paths::Root;

use crate::InstallError;

/// 一次加载器安装的输入。
#[derive(Debug, Clone)]
pub struct InstallCtx {
    /// 目标游戏版本，例如 `1.20.1`。
    pub game_version: String,
    /// 加载器版本；`None` 表示取该游戏版本下最新的稳定版。
    pub loader_version: Option<String>,
    /// 数据根目录。
    pub root: Root,
    /// 跑 installer 用的 Java（Fabric 路线不跑 java，但 Forge 需要）。
    pub java: Option<JavaRuntime>,
    /// 下载器。
    pub downloader: Arc<Downloader>,
}

impl InstallCtx {
    /// 建一份上下文。
    #[must_use]
    pub fn new(game_version: impl Into<String>, root: Root, downloader: Arc<Downloader>) -> Self {
        Self {
            game_version: game_version.into(),
            loader_version: None,
            root,
            java: None,
            downloader,
        }
    }

    /// 指定加载器版本。
    #[must_use]
    pub fn with_loader_version(mut self, version: impl Into<String>) -> Self {
        self.loader_version = Some(version.into());
        self
    }

    /// 指定 Java。
    #[must_use]
    pub fn with_java(mut self, java: JavaRuntime) -> Self {
        self.java = Some(java);
        self
    }
}

/// 装完之后拿到的东西。
#[derive(Debug, Clone)]
pub struct InstalledLoader {
    /// 版本 id，同时也是 `versions/` 下的目录名。
    pub version_id: String,
    /// 合并后的版本 JSON（父版本 libraries 已并入）。
    pub version_json: VersionJson,
    /// 实际选用的加载器版本。
    pub loader_version: String,
    /// 下载的库文件数。
    pub libraries: usize,
    /// 下载字节数。
    pub bytes: u64,
    /// 产出文件路径。
    pub version_json_path: PathBuf,
}

/// 加载器安装器。
///
/// 用 RPITIT（Rust 1.75+）而不是 `async-trait` 宏：这里不需要 `dyn`，
/// 少一个依赖、少一层 Box。
#[allow(async_fn_in_trait)] // 只在 crate 内部用，不需要 dyn 与显式 Send 约束
pub trait LoaderInstaller {
    /// 装一份加载器。
    ///
    /// 用 `async fn`（RPITIT）而不是 `-> impl Future + Send`：后者会要求闭包参数
    /// 满足 HRTB，实测会撞上 `implementation of FnOnce is not general enough`。
    /// 调用方在主任务里 `await`，不需要 `Send`。
    async fn install(&self, ctx: InstallCtx) -> Result<InstalledLoader, InstallError>;
}

/// 读父版本 JSON。加载器安装必须建立在已装好的原版之上——
/// 没有父版本就没有 `assetIndex`、没有 `javaVersion`、没有 58 个基础库。
pub(crate) fn read_parent(root: &Root, game_version: &str) -> Result<VersionJson, InstallError> {
    let path = root.version_json(game_version)?;
    if !path.is_file() {
        return Err(InstallError::Loader {
            what: "父版本未安装",
            detail: format!(
                "{} 不存在，先运行 `tapmc-cli install --version {game_version} --instance <id>`",
                path.display()
            ),
        });
    }
    let text = std::fs::read_to_string(&path).map_err(|source| InstallError::Io {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| InstallError::Json {
        what: "父版本 JSON",
        source,
    })
}

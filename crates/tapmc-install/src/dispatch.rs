//! 「装一个新实例」的完整编排：原版 → 加载器 → 写 `instance.json`。
//!
//! 这段原本是 `tapmc-cli` 的 `cmd_install`。GUI 也要装实例，而抄一份到 FFI 层
//! 意味着两套分派会各自漂移（典型症状：CLI 装 Fabric 正常、界面里装完启动不了）。
//! 所以这里只留**纯编排**：进度走回调、人话文案回给调用方打印。
//!
//! 唯一的例外是 OptiFine：它没有可以被调用的 installer，必须让用户自己跑 jar。
//! 这条分支不阻塞，而是返回 [`InstallOutcome::NeedsUser`]，由界面/GUI 决定怎么提示。

use std::path::PathBuf;

use tapmc_core::{Instance, InstanceId, LoaderKind};
use tapmc_java::{pick, JavaScanner};
use tapmc_paths::Root;

use crate::fabric::{FabricInstaller, MetaFlavor};
use crate::forge::ForgeInstaller;
use crate::liteloader::LiteLoaderInstaller;
use crate::loader::LoaderInstaller;
use crate::optifine::{self, OptiFineGuide};
use crate::{InstallCtx, InstallError, InstallOptions, InstallProgress, Installer};

/// 一次安装请求。字段刻意全是字符串/布尔：GUI 的表单本来就是字符串。
#[derive(Debug, Clone)]
pub struct InstallRequest {
    /// 游戏版本，如 `1.20.1`。
    pub game_version: String,
    /// 实例 id（目录名），如 `fabric-1.20.1`。
    pub instance_id: String,
    /// 展示名；`None` 时按「1.20.1 原版」/「1.20.1 fabric」自动起。
    pub name: Option<String>,
    /// `vanilla` / `fabric` / `quilt` / `legacy-fabric` / `forge` / `neoforge` /
    /// `liteloader` / `optifine`。
    pub loader: String,
    /// 加载器版本；`None` 取最新。
    pub loader_version: Option<String>,
    /// 并发下载数。
    pub pool: usize,
    /// 跳过资源文件（离线装机、只要一个能启动的骨架时用）。
    pub skip_assets: bool,
}

impl InstallRequest {
    /// 最小请求：原版 + 默认并发。
    #[must_use]
    pub fn new(game_version: impl Into<String>, instance_id: impl Into<String>) -> Self {
        Self {
            game_version: game_version.into(),
            instance_id: instance_id.into(),
            name: None,
            loader: "vanilla".to_owned(),
            loader_version: None,
            pool: 8,
            skip_assets: false,
        }
    }
}

/// 安装结果。
#[derive(Debug)]
pub struct Installed {
    /// 实际启动的版本 id。
    pub version_id: String,
    /// 加载器。
    pub loader: LoaderKind,
    /// 加载器版本；原版为 `None`。
    pub loader_version: Option<String>,
    /// 写回磁盘的实例。
    pub instance: Instance,
    /// 原版 jar 数量。
    pub libraries: usize,
    /// 解压出的原生库数量。
    pub natives: usize,
    /// 资源对象数量。
    pub assets: usize,
    /// 下载字节数。
    pub bytes: u64,
    /// 这个版本要求的 Java 大版本。
    pub java_major: u32,
}

/// 安装结束的两种结局。
#[derive(Debug)]
pub enum InstallOutcome {
    /// 装好了，可以直接启动。
    Ready(Box<Installed>),
    /// OptiFine：jar 已下好，但必须用户自己跑一次 installer。
    ///
    /// `detected` 是磁盘上已经装好的 OptiFine 版本 id；非空时调用方应提示
    /// 「检测到了，重新点一次即可接管」。
    NeedsUser {
        /// 下载好的 OptiFine installer jar。
        jar: PathBuf,
        /// 给人看的安装说明（含 java 命令）。
        instructions: String,
        /// 已经装在磁盘上的 OptiFine 版本 id。
        detected: Vec<String>,
    },
}

/// 装一个新实例。
///
/// `on_progress` 会被高频调用（每个文件一次），节流由调用方做——CLI 用时间戳
/// 压到 200ms 一次，GUI 直接推给 StreamSink 让 Flutter 自己合并。
pub async fn install<P>(
    root: Root,
    request: InstallRequest,
    on_progress: P,
) -> Result<InstallOutcome, InstallError>
where
    P: Fn(InstallProgress) + Send + Sync + 'static,
{
    let instance_id = InstanceId::new(&request.instance_id)?;
    let installer = Installer::with_pool(root, request.pool)?;

    let mut options = InstallOptions::new(request.game_version.clone(), instance_id.clone());
    options.name = request.name.clone();
    options.skip_assets = request.skip_assets;

    let report = installer.install_vanilla(&options, on_progress).await?;

    if request.loader == "vanilla" {
        return Ok(InstallOutcome::Ready(Box::new(Installed {
            version_id: report.version_id.clone(),
            loader: LoaderKind::Vanilla,
            loader_version: None,
            instance: report.instance.clone(),
            libraries: report.libraries,
            natives: report.natives,
            assets: report.assets,
            bytes: report.bytes,
            java_major: report.java_major,
        })));
    }

    let mut ctx = InstallCtx::new(
        report.version_id.clone(),
        installer.root().clone(),
        installer.downloader(),
    );
    if let Some(value) = request.loader_version.clone() {
        ctx = ctx.with_loader_version(value);
    }

    // 加载器分两族：Fabric 系只取 profile JSON；Forge 系必须 fork installer。
    let (kind, loader_version, version_id, libraries, bytes) = match request.loader.as_str() {
        "fabric" | "quilt" | "legacy-fabric" | "legacy_fabric" => {
            let (flavor, kind) = match request.loader.as_str() {
                "fabric" => (MetaFlavor::Fabric, LoaderKind::Fabric),
                "quilt" => (MetaFlavor::Quilt, LoaderKind::Quilt),
                _ => (MetaFlavor::LegacyFabric, LoaderKind::LegacyFabric),
            };
            let installed = FabricInstaller::new(flavor).install(ctx).await?;
            (
                kind,
                installed.loader_version,
                installed.version_id,
                installed.libraries,
                installed.bytes,
            )
        }
        "forge" | "neoforge" => {
            let runtimes = JavaScanner::new(installer.root().clone()).scan();
            let java = pick(&runtimes, report.java_major).cloned().ok_or_else(|| {
                InstallError::Loader {
                    what: "安装加载器失败",
                    detail: format!(
                        "Forge installer 需要 Java {}，本机没找到。先跑 `tapmc-cli java install {}`",
                        report.java_major, report.java_major
                    ),
                }
            })?;
            let (forger, kind) = if request.loader == "neoforge" {
                (ForgeInstaller::neoforge(), LoaderKind::NeoForge)
            } else {
                (ForgeInstaller::new(), LoaderKind::Forge)
            };
            let installed = forger.install(ctx.with_java(java)).await?;
            (
                kind,
                installed.loader_version,
                installed.version_id,
                installed.libraries,
                installed.bytes,
            )
        }
        "liteloader" => {
            let installed = LiteLoaderInstaller::new().install(ctx).await?;
            (
                LoaderKind::LiteLoader,
                installed.loader_version,
                installed.version_id,
                installed.libraries,
                installed.bytes,
            )
        }
        // OptiFine 没有 CLI installer：下载 jar、把说明摆出来、扫用户装好的结果。
        "optifine" => {
            let guide = OptiFineGuide::new();
            let jar = guide
                .download(
                    installer.root(),
                    &report.version_id,
                    request.loader_version.as_deref(),
                )
                .await?;
            let runtimes = JavaScanner::new(installer.root().clone()).scan();
            let java = pick(&runtimes, report.java_major)
                .map(|runtime| runtime.path.join("bin").join("java").display().to_string())
                .unwrap_or_else(|| "java".to_owned());
            let instructions = optifine::instructions(&jar, installer.root().path(), &java);

            let found = optifine::scan(installer.root(), &report.version_id);
            let detected: Vec<String> = found.iter().map(|f| f.version_id.clone()).collect();
            let Some(picked) = found.last().cloned() else {
                return Ok(InstallOutcome::NeedsUser {
                    jar,
                    instructions,
                    detected,
                });
            };
            let installed = crate::InstalledLoader {
                version_id: picked.version_id.clone(),
                version_json: picked.version,
                loader_version: picked.of_version,
                libraries: 0,
                bytes: 0,
                version_json_path: picked.version_json,
            };
            (
                LoaderKind::OptiFine,
                installed.loader_version,
                installed.version_id,
                installed.libraries,
                installed.bytes,
            )
        }
        other => {
            return Err(InstallError::Loader {
                what: "不支持的加载器",
                detail: format!(
                    "`{other}`；目前：fabric / quilt / legacy-fabric / forge / neoforge / liteloader / optifine"
                ),
            });
        }
    };

    // 实例的 loader 字段要跟着走，否则下次启动还是按原版解析。
    let mut instance = report.instance.clone();
    instance.loader = kind;
    instance.loader_version = Some(loader_version.clone());
    instance.version_id = Some(version_id.clone());
    // 默认名「1.20.1 原版」装成加载器实例后就名不副实了。
    if request.name.is_none() {
        instance.name = format!("{} {}", instance.game_version, request.loader);
    }
    let path = installer.root().instance_json(&instance.id);
    let text = instance
        .to_json_pretty()
        .map_err(|source| InstallError::Json {
            what: "instance.json",
            source,
        })?;
    std::fs::write(&path, text).map_err(|source| InstallError::Io {
        path: path.clone(),
        source,
    })?;

    Ok(InstallOutcome::Ready(Box::new(Installed {
        version_id,
        loader: kind,
        loader_version: Some(loader_version),
        instance,
        libraries,
        natives: report.natives,
        assets: report.assets,
        bytes,
        java_major: report.java_major,
    })))
}

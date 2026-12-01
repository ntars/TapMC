//! 启动前的完整准备：选版本 → 选 java → 拼 spec → 解 natives → 查缺文件 → 拼 argv。
//!
//! 这一段原本长在 `tapmc-cli` 的 `cmd_launch` 里（约 60 行粘合代码）。移到 crate 是
//! 因为 GUI 也要走同一条路：抄一份到 FFI 层意味着「CLI 能启动、GUI 启动不了」这类
//! 只有用户才会发现的差异，而且两份都会随时间漂移。
//!
//! 这里不做任何打印、不碰 stdout——进度与日志由调用方（CLI 的 `writeln!`、
//! GUI 的 `StreamSink`）自己决定怎么呈现。

use std::path::PathBuf;

use tapmc_core::{Instance, LoaderKind};
use tapmc_install::vanilla::ensure_natives;
use tapmc_java::{pick, required_major, JavaRuntime, JavaScanner};
use tapmc_meta::{merge_versions, RuleContext, VersionJson};
use tapmc_paths::Root;

use crate::{already_merged, build_argv, missing_paths, LaunchError, LaunchIdentity, LaunchSpec};

/// 准备阶段的失败。
#[derive(Debug, thiserror::Error)]
pub enum PrepareError {
    /// 版本目录/路径解析失败。
    #[error("{0}")]
    Path(#[from] tapmc_paths::PathError),
    /// 读文件失败。
    #[error("读不到 {path}：{source}。先跑 `tapmc-cli install` 建好这个实例")]
    Io {
        /// 出问题的文件。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
    /// 版本 JSON 解析失败。
    #[error("解析版本 JSON 失败：{0}")]
    Json(#[from] serde_json::Error),
    /// 拼 spec 失败。
    #[error("{0}")]
    Launch(#[from] LaunchError),
    /// 解压原生库失败。
    #[error("解压原生库失败：{0}")]
    Natives(#[from] tapmc_install::InstallError),
    /// 找不到匹配的 java。
    #[error("这个版本需要 Java {0}，本机没找到。先跑：tapmc-cli java install {0}")]
    NoJava(u32),
    /// 启动前检查发现缺文件。
    #[error("启动前检查失败，缺这些路径：\n{}", .missing.iter().map(|p| format!("  {}", p.display())).collect::<Vec<_>>().join("\n"))]
    Missing {
        /// 缺失的路径。
        missing: Vec<PathBuf>,
        /// 该实例实际启动的版本 id（报错时告诉用户装哪个）。
        version_id: String,
    },
}

/// 一次启动所需的全部材料。
pub struct PreparedLaunch {
    /// 实际启动的版本 id（可能是 `1.20.1-forge-47.2.0` 这种）。
    pub version_id: String,
    /// 拼好的启动参数模型。
    pub spec: LaunchSpec,
    /// 选中的 java。
    pub java: JavaRuntime,
    /// 可直接交给 `GameProcess::spawn` 的 argv（`argv[0]` 是 java 可执行文件）。
    pub argv: Vec<String>,
}

/// 实例实际要启动的版本 id。
///
/// installer 自己写下的 `version_id` 优先——它写出来的目录名才是磁盘上的真话；
/// 只有在老实例没记这个字段时才按加载器约定推算。
#[must_use]
pub fn version_id_for(instance: &Instance) -> String {
    if let Some(version_id) = &instance.version_id {
        return version_id.clone();
    }
    match (instance.loader, instance.loader_version.as_deref()) {
        (LoaderKind::Vanilla, _) => instance.game_version.clone(),
        (LoaderKind::Fabric, Some(version)) => {
            format!("fabric-loader-{version}-{}", instance.game_version)
        }
        (LoaderKind::Quilt, Some(version)) => {
            format!("quilt-loader-{version}-{}", instance.game_version)
        }
        // Legacy Fabric 的 meta 用 Fabric 的 id 形状（`fabric-loader-<loader>-<game>`）。
        (LoaderKind::LegacyFabric, Some(version)) => {
            format!("fabric-loader-{version}-{}", instance.game_version)
        }
        // Forge 系由 installer 自己定 id：`1.20.1-forge-47.2.0`。
        (LoaderKind::Forge, Some(version)) => format!("{}-forge-{version}", instance.game_version),
        (LoaderKind::NeoForge, Some(version)) => {
            format!("{}-neoforge-{version}", instance.game_version)
        }
        (LoaderKind::LiteLoader, Some(version)) => {
            format!("{}-liteloader-{version}", instance.game_version)
        }
        (LoaderKind::OptiFine, Some(version)) => {
            format!("{}-OptiFine_{version}", instance.game_version)
        }
        // 加载器没记版本就退回原版：宁可少装一层也不要猜一个不存在的版本 id。
        (_, None) => instance.game_version.clone(),
    }
}

/// 读某个版本 id 的版本 JSON。
pub fn read_version_json(root: &Root, version_id: &str) -> Result<VersionJson, PrepareError> {
    let path = root.version_json(version_id)?;
    let text = std::fs::read_to_string(&path).map_err(|source| PrepareError::Io {
        path: path.clone(),
        source,
    })?;
    Ok(serde_json::from_str::<VersionJson>(&text)?)
}

/// 实例指定的 java 优先，否则按需要的 major 自动挑。
fn pick_java(runtimes: &[JavaRuntime], instance: &Instance, needed: u32) -> Option<JavaRuntime> {
    if let Some(overridden) = instance.java_override.as_ref() {
        if let Some(found) = runtimes
            .iter()
            .find(|r| r.path == *overridden || r.path.join("bin").join("java") == *overridden)
        {
            return Some(found.clone());
        }
        tracing::warn!(
            path = %overridden.display(),
            "实例指定的 java 不在扫描结果里，回退到自动匹配"
        );
    }
    pick(runtimes, needed).cloned()
}

/// 把加载器的增量版本 JSON 摊平到原版之上。
///
/// 已经摊平过（加载器安装器直接写了合并版）就原样返回——二次合并会让
/// `arguments.game` 里的 `--gameDir` 重复，Forge 的 joptsimple 会直接报错。
fn flatten_version(root: &Root, version: &VersionJson) -> VersionJson {
    let Some(parent_id) = version.inherits_from.as_deref() else {
        return version.clone();
    };
    let Ok(path) = root.version_json(parent_id) else {
        return version.clone();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return version.clone();
    };
    let Ok(parent) = serde_json::from_str::<VersionJson>(&text) else {
        return version.clone();
    };
    if already_merged(&parent, version) {
        return version.clone();
    }
    merge_versions(&parent, version)
}

/// 完整准备一次启动。
///
/// 调用方拿到 [`PreparedLaunch`] 后只剩两件事：`GameProcess::spawn(argv[1..])`、
/// 把日志行给用户看。
pub fn prepare(
    root: &Root,
    instance: &Instance,
    offline: bool,
    width: u32,
    height: u32,
) -> Result<PreparedLaunch, PrepareError> {
    let mut identity = LaunchIdentity::offline(&instance.name);
    if !offline {
        identity.user_type = "msa".to_owned();
    }
    prepare_with_identity(root, instance, &identity, width, height)
}

/// 带身份的完整准备。GUI 在登录之后走这条，身份来自账户层。
pub fn prepare_with_identity(
    root: &Root,
    instance: &Instance,
    identity: &LaunchIdentity,
    width: u32,
    height: u32,
) -> Result<PreparedLaunch, PrepareError> {
    let version_id = version_id_for(instance);
    let version = read_version_json(root, &version_id)?;

    let runtimes = JavaScanner::new(root.clone()).scan();
    let needed = required_major(&version);
    let Some(java) = pick_java(&runtimes, instance, needed) else {
        return Err(PrepareError::NoJava(needed));
    };

    let mut spec =
        LaunchSpec::assemble_with_identity(instance, &version, root, java.clone(), identity)?;
    // 0 表示「用 spec 里的默认值」：CLI 不传 --width 时不该把窗口改成 0 宽。
    if width > 0 {
        spec.width = width;
    }
    if height > 0 {
        spec.height = height;
    }

    // 手册 §6.9 第 4 步：解压 natives。原版实例在安装期已解过，但加载器实例
    // （Forge installer 只把 natives jar 放进 `libraries/`）必须在这里补一次。
    let resolved = flatten_version(root, &version);
    ensure_natives(&resolved, root, &RuleContext::current(), &spec.natives_dir)?;

    let missing = missing_paths(&spec, &java);
    if !missing.is_empty() {
        return Err(PrepareError::Missing {
            missing,
            version_id,
        });
    }
    let argv = build_argv(&spec, &java);

    Ok(PreparedLaunch {
        version_id,
        spec,
        java,
        argv,
    })
}

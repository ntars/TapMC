//! `tapmc-launch`：**唯一**能构造 Minecraft 启动命令行的 crate（R-TAP-09）。
//!
//! 外面只允许拿 [`LaunchSpec`] 和 [`build_argv`]，不许自己拼 `-cp` / `-Xmx`——
//! 启动失败的问题有一半出在参数拼接上，只有一个构造点才查得动。
//!
//! 加载器差异（Forge 的 `--launchTarget`、Fabric 的 `KnotClient`）也封在这里：
//! [`plan_from_version`] 按 `instance.loader` 调整主类与附加参数，调用方看不见。

#![forbid(unsafe_code)]

pub mod prepare;

pub mod args;
pub mod process;

use std::path::{Path, PathBuf};

use tapmc_core::Instance;
use tapmc_java::JavaRuntime;
use tapmc_meta::{merge_versions, rules_allow, RuleContext, VersionJson};
use tapmc_paths::{PathError, Root};

pub use tapmc_auth::{clean_username, offline_uuid};
use thiserror::Error;

pub use args::{expand, placeholders, substitute, ExpandedArgs};
pub use process::{kill_tree_by_pid, GameProcess, LogLevel, LogLine};

/// 默认窗口尺寸。
pub const DEFAULT_WIDTH: u32 = 1280;
/// 默认窗口高度。
pub const DEFAULT_HEIGHT: u32 = 720;
/// 探不到系统内存时的保守值。
pub const FALLBACK_SYSTEM_MB: u32 = 8192;

/// 启动错误。
#[derive(Debug, Error)]
pub enum LaunchError {
    /// 路径层错误。
    #[error("路径错误：{0}")]
    Path(#[from] PathError),
    /// 文件读写错误。
    #[error("读写 {path} 失败：{source}")]
    Io {
        /// 路径。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
    /// JSON 解析错误。
    #[error("解析 {what} 失败：{source}")]
    Json {
        /// 对象。
        what: &'static str,
        /// 底层错误。
        #[source]
        source: serde_json::Error,
    },
    /// 版本 JSON 里没有主类。
    #[error("版本 {version} 没有 mainClass")]
    NoMainClass {
        /// 版本 id。
        version: String,
    },
    /// 进程操作错误。
    #[error("{what} 失败：{source}")]
    Process {
        /// 动作。
        what: &'static str,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
}

/// 启动时用的身份：四项，正好是版本 JSON 参数模板要的四个变量。
///
/// 放在这里而不是直接把 `Account` 传进来，是为了让启动层不依赖账户层的存储与网络：
/// CLI 只想要「离线跑一下」时，不需要构造一个账户文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchIdentity {
    /// 游戏内名字。
    pub username: String,
    /// 无横线 UUID。
    pub uuid: String,
    /// 访问令牌；离线为 `"0"`。
    pub access_token: String,
    /// `msa` / `legacy`。
    pub user_type: String,
}

impl LaunchIdentity {
    /// 用实例名拼一个离线身份（UUID 由名字推出来）。
    #[must_use]
    pub fn offline(instance_name: &str) -> Self {
        let username = tapmc_auth::clean_username(instance_name);
        Self {
            uuid: tapmc_auth::uuid_undashed(&tapmc_auth::offline_uuid(&username)),
            username,
            access_token: "0".to_owned(),
            user_type: "legacy".to_owned(),
        }
    }

    /// 用已登录账户 + 有效令牌拼身份。
    #[must_use]
    pub fn from_account(account: &tapmc_auth::Account, tokens: &tapmc_auth::Tokens) -> Self {
        let token = tokens.access.trim();
        Self {
            username: account.name.clone(),
            uuid: tapmc_auth::uuid_undashed(&account.uuid),
            access_token: if token.is_empty() { "0" } else { token }.to_owned(),
            user_type: account.kind.user_type().to_owned(),
        }
    }
}

/// 一次启动需要的全部输入。
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    /// 实例 id（只用于日志与目录）。
    pub instance_id: String,
    /// 版本名，替换 `${version_name}`。
    pub version_name: String,
    /// `release` / `snapshot` / `old_beta`。
    pub version_type: String,
    /// classpath，顺序即优先级。
    pub classpath: Vec<PathBuf>,
    /// `libraries/` 根目录；Forge 1.17+ 的 `-DlibraryDirectory` 与 `${library_directory}` 用它。
    pub library_dir: PathBuf,
    /// 主类。
    pub main_class: String,
    /// 原生库目录。
    pub natives_dir: PathBuf,
    /// 游戏工作目录（`.minecraft`）。
    pub game_dir: PathBuf,
    /// 资源根目录。
    pub assets_dir: PathBuf,
    /// 资源索引 id。
    pub asset_index: String,
    /// 玩家名。
    pub username: String,
    /// 玩家 UUID（无横线）。
    pub uuid: String,
    /// 访问令牌；离线模式为 `"0"`。
    pub access_token: String,
    /// `msa` / `legacy` / `mojang`。
    pub user_type: String,
    /// 堆上限 MB。
    pub memory_mb: u32,
    /// 已展开的 JVM 参数（可能含 `-cp`）。
    pub jvm_args: Vec<String>,
    /// 已展开的游戏参数。
    pub game_args: Vec<String>,
    /// 窗口宽。
    pub width: u32,
    /// 窗口高。
    pub height: u32,
}

impl LaunchSpec {
    /// 从版本 JSON 与实例拼出一份完整 spec。
    ///
    /// `offline == true` 时令牌占位为 `"0"`、用户名取实例名——
    /// 离线模式下服务端只认名字，令牌随便给个非空值即可。
    pub fn assemble(
        instance: &Instance,
        version: &VersionJson,
        root: &Root,
        java: JavaRuntime,
        offline: bool,
    ) -> Result<Self, LaunchError> {
        // 没登录时用实例名当用户名；`offline == false` 只是把 user_type 写成 msa，
        // 并不代表真有令牌（M1 的遗留行为，CLI 依赖它）。
        let mut identity = LaunchIdentity::offline(&instance.name);
        if !offline {
            identity.user_type = "msa".to_owned();
        }
        Self::assemble_with_identity(instance, version, root, java, &identity)
    }

    /// 带账户身份的组装。GUI 走这条：用户名、UUID、令牌都由账户层给。
    pub fn assemble_with_identity(
        instance: &Instance,
        version: &VersionJson,
        root: &Root,
        java: JavaRuntime,
        identity: &LaunchIdentity,
    ) -> Result<Self, LaunchError> {
        // 加载器版本可以只写增量（`inheritsFrom` + 自己的库），也可以在安装期就摊平。
        // 两种情况都支持：这里遇到 `inheritsFrom` 就再合一次，classpath 去重保证幂等。
        let flattened;
        let version = match version.inherits_from.as_deref() {
            Some(parent_id) => {
                let path = root.version_json(parent_id)?;
                if path.is_file() {
                    let text =
                        std::fs::read_to_string(&path).map_err(|source| LaunchError::Io {
                            path: path.clone(),
                            source,
                        })?;
                    let parent: VersionJson =
                        serde_json::from_str(&text).map_err(|source| LaunchError::Json {
                            what: "父版本 JSON",
                            source,
                        })?;
                    if already_merged(&parent, version) {
                        tracing::debug!(
                            version = %version.id,
                            "版本 JSON 已摊平，跳过二次合并"
                        );
                        version
                    } else {
                        flattened = merge_versions(&parent, version);
                        &flattened
                    }
                } else {
                    tracing::warn!(parent = parent_id, "父版本 JSON 不存在，按增量版本直接启动");
                    version
                }
            }
            None => version,
        };

        let main_class = version.main_class.clone();
        if main_class.is_empty() {
            return Err(LaunchError::NoMainClass {
                version: version.id.clone(),
            });
        }

        let ctx = RuleContext::current().with_feature("has_custom_resolution", true);
        let mut classpath = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for library in &version.libraries {
            if !rules_allow(&library.rules, ctx_ref(&ctx)) {
                continue;
            }
            let Some(relative) = library.artifact_path() else {
                continue;
            };
            let path = root.libraries().join(relative);
            if path.exists() {
                if seen.insert(path.clone()) {
                    classpath.push(path);
                }
            } else {
                tracing::warn!(path = %path.display(), "classpath 里的库不存在，跳过");
            }
        }
        // 版本 jar 分三种情况：
        // 1. 自己有 jar（原版、以及 installer 生成过同名 jar 的加载器）→ 用它；
        // 2. Forge/NeoForge 1.17+ 走 BootstrapLauncher + 模块路径，原版 jar 一旦进
        //    classpath 就会被自动模块化成 `_1._20._1`，和 Forge 的 `minecraft` 模块
        //    抢同一个包（实测 `ResolutionException: Module minecraft contains package
        //    com.mojang.blaze3d.systems`）——所以这一支**不放**任何 jar；
        // 3. Fabric/Quilt 这类纯 jar 内加载器 → 用父版本 jar。
        let own_jar = root.version_jar(&version.id)?;
        if own_jar.is_file() {
            classpath.push(own_jar);
        } else if version.main_class.starts_with("cpw.mods.") {
            tracing::debug!(
                version = %version.id,
                "BootstrapLauncher 系加载器：classpath 不放原版 jar，避免模块冲突"
            );
        } else if let Some(parent) = version.inherits_from.as_deref() {
            classpath.push(root.version_jar(parent)?);
        } else {
            classpath.push(own_jar);
        }

        let username = identity.username.clone();
        let uuid = identity.uuid.clone();

        let mut spec = Self {
            instance_id: instance.id.as_str().to_owned(),
            version_name: version.id.clone(),
            version_type: version.version_type.clone(),
            classpath,
            library_dir: root.libraries(),
            main_class,
            natives_dir: root.natives(&instance.id),
            game_dir: root.minecraft_dir(&instance.id),
            assets_dir: root.assets(),
            asset_index: version
                .asset_index
                .as_ref()
                .map(|a| a.id.clone())
                .unwrap_or_else(|| "legacy".to_owned()),
            username,
            uuid,
            access_token: identity.access_token.clone(),
            user_type: identity.user_type.clone(),
            memory_mb: instance.memory_mb.resolve_mb(system_memory_mb()),
            jvm_args: Vec::new(),
            game_args: Vec::new(),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };

        let expanded = args::expand(version, &spec, &ctx);
        spec.jvm_args = expanded.jvm;
        spec.game_args = expanded.game;
        // 用户在实例里追加的参数排最后：优先级上「用户 > 版本默认」。
        spec.jvm_args.extend(instance.jvm_args.iter().cloned());
        spec.game_args.extend(instance.game_args.iter().cloned());
        spec.jvm_args.extend(java_extra_args(java.major));

        Ok(spec)
    }
}

fn ctx_ref(ctx: &RuleContext) -> &RuleContext {
    ctx
}

/// 按 Java 主版本补的 JVM 参数。
///
/// - Java 8 上 G1 有明显问题，退 ParallelGC；
/// - 9+ 用 G1（MC 的默认推荐），并关掉 `-XX:+UseCompressedOops` 的自动判断问题；
/// - `-Dlog4j2.formatMsgNoLookups=true` 是 log4shell 的保险丝，
///   1.17 以下的开发版仍可能带漏洞版 log4j，加上不亏。
fn java_extra_args(major: u32) -> Vec<String> {
    let mut args = vec!["-Dlog4j2.formatMsgNoLookups=true".to_owned()];
    if major >= 9 {
        args.push("-XX:+UseG1GC".to_owned());
        // 不要加 `-XX:G1NewSizePercent`：它是 experimental，没有
        // `-XX:+UnlockExperimentalVMOptions` 在前面会直接让 JVM 拒绝启动。
        // JVM 自己的默认值已经够用，调参留给用户。
        args.push("-XX:MaxGCPauseMillis=50".to_owned());
    } else {
        args.push("-XX:+UseParallelGC".to_owned());
    }
    args
}

/// 判断一份版本 JSON 是否已经把父版本摊平。
///
/// 加载器安装器可能直接写合并版（Forge 就是这样）；启动层如果无脑再合一次，
/// `arguments.game` 里的 `--gameDir` 就会重复两次，Forge 的 joptsimple 解析器报
/// `MultipleArgumentsForOptionException`。
#[must_use]
pub fn already_merged(parent: &VersionJson, child: &VersionJson) -> bool {
    if child.libraries.len() < parent.libraries.len() {
        return false;
    }
    let names: std::collections::HashSet<&str> =
        child.libraries.iter().map(|l| l.name.as_str()).collect();
    parent
        .libraries
        .iter()
        .all(|l| names.contains(l.name.as_str()))
}

/// 组装 argv。第一个元素是 java 可执行文件路径。
#[must_use]
pub fn build_argv(spec: &LaunchSpec, java: &JavaRuntime) -> Vec<String> {
    let mut argv = Vec::with_capacity(32 + spec.jvm_args.len() + spec.game_args.len());
    argv.push(java.bin().to_string_lossy().into_owned());

    argv.push(format!("-Xmx{}M", spec.memory_mb));
    // 初始堆给一半：太小会频繁扩容，太大拖慢启动。
    argv.push(format!("-Xms{}M", (spec.memory_mb / 2).max(512)));
    argv.push(format!(
        "-Djava.library.path={}",
        spec.natives_dir.to_string_lossy()
    ));
    argv.push("-Dminecraft.launcher.brand=TapMC".to_owned());
    argv.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));
    // macOS 上 LWJGL 3 必须在主线程建窗口。
    //
    // 只对 LWJGL 3（1.13+）补：1.13 及以后的版本 JSON 自己带 `osx` 规则，
    // 到这里多半已经有了；而 1.12.2 及以前的 LWJGL 2 恰恰相反——带上这条，
    // Forge 的 `SplashProgress` 会先把上下文弄成 GL 3.2 core profile，
    // 主线程随后建显示列表（`ModelBoat`）时 `glGenLists` 返回 0 直接崩。
    // 实测同版本原版不受影响，只有 FML 走到那条路径。
    if cfg!(target_os = "macos")
        && uses_lwjgl3(&spec.classpath)
        && !spec
            .jvm_args
            .iter()
            .any(|arg| arg == "-XstartOnFirstThread")
    {
        argv.push("-XstartOnFirstThread".to_owned());
    }

    argv.extend(spec.jvm_args.iter().cloned());

    // 版本 JSON 的 jvm 参数通常自带 `-cp ${classpath}`；没有才补，
    // 重复的 `-cp` 不会崩但会让人误判“到底用了哪个 classpath”。
    let has_classpath = spec
        .jvm_args
        .iter()
        .any(|arg| arg == "-cp" || arg == "-classpath" || arg.starts_with("-cp="));
    if !has_classpath {
        argv.push("-cp".to_owned());
        argv.push(args::join_paths(&spec.classpath));
    }

    argv.push(spec.main_class.clone());
    argv.extend(spec.game_args.iter().cloned());
    argv
}

/// classpath 里是不是 LWJGL 3。
///
/// 按路径段判断而不是按文件名：`org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar` 与
/// 2.x 的 `org/lwjgl/lwjgl/2.9.2-nightly-.../lwjgl-...jar` 目录结构一样，
/// 只能看版本目录的首字符。
#[must_use]
fn uses_lwjgl3(classpath: &[PathBuf]) -> bool {
    classpath.iter().any(|path| {
        let text = path.to_string_lossy();
        text.contains("org/lwjgl/lwjgl/3.") || text.contains("org\\lwjgl\\lwjgl\\3.")
    })
}

/// 读系统物理内存（MB）。探不到就给保守值，不让启动因为“不知道内存”失败。
#[must_use]
pub fn system_memory_mb() -> u32 {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
        {
            if let Ok(text) = String::from_utf8(output.stdout) {
                if let Ok(bytes) = text.trim().parse::<u64>() {
                    return (bytes / (1024 * 1024)) as u32;
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    let kb: u64 = rest
                        .trim()
                        .trim_end_matches(" kB")
                        .trim()
                        .parse()
                        .unwrap_or(0);
                    if kb > 0 {
                        return (kb / 1024) as u32;
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("wmic")
            .args(["ComputerSystem", "get", "TotalPhysicalMemory", "/value"])
            .output()
        {
            if let Ok(text) = String::from_utf8(output.stdout) {
                if let Some(rest) = text.split("TotalPhysicalMemory=").nth(1) {
                    if let Ok(bytes) = rest.trim().parse::<u64>() {
                        return (bytes / (1024 * 1024)) as u32;
                    }
                }
            }
        }
    }
    FALLBACK_SYSTEM_MB
}

/// 检查 spec 里引用的关键路径是否存在，返回缺失项。
///
/// 启动前跑一遍能把「装了但没装全」和「Java 找不到主类」分开，
/// 否则日志里只有一句 `ClassNotFoundException`，用户完全不知道缺什么。
#[must_use]
pub fn missing_paths(spec: &LaunchSpec, java: &JavaRuntime) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    if !java.bin().exists() {
        missing.push(java.bin());
    }
    if !spec.game_dir.exists() {
        missing.push(spec.game_dir.clone());
    }
    if !spec.natives_dir.exists() {
        missing.push(spec.natives_dir.clone());
    }
    for entry in &spec.classpath {
        if !entry.exists() {
            missing.push(entry.clone());
        }
    }
    missing
}

/// 把 spec 里所有路径变成可读文本，用于日志。
#[must_use]
pub fn describe(spec: &LaunchSpec) -> String {
    format!(
        "instance={} version={} main={} cp={} libs mem={}MB",
        spec.instance_id,
        spec.version_name,
        spec.main_class,
        spec.classpath.len(),
        spec.memory_mb
    )
}

fn _unused(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tapmc_core::{InstanceId, MemorySpec};
    use time::OffsetDateTime;

    fn java(major: u32) -> JavaRuntime {
        JavaRuntime {
            path: PathBuf::from("/java/21"),
            major,
            vendor: "temurin".to_owned(),
            arch: tapmc_java::Arch::Aarch64,
        }
    }

    fn spec() -> LaunchSpec {
        LaunchSpec {
            instance_id: "test".to_owned(),
            version_name: "1.20.1".to_owned(),
            version_type: "release".to_owned(),
            classpath: vec![PathBuf::from("/libs/a.jar")],
            library_dir: PathBuf::from("/root/libraries"),
            main_class: "net.minecraft.client.main.Main".to_owned(),
            natives_dir: PathBuf::from("/inst/natives"),
            game_dir: PathBuf::from("/inst/.minecraft"),
            assets_dir: PathBuf::from("/root/assets"),
            asset_index: "5".to_owned(),
            username: "Steve".to_owned(),
            uuid: offline_uuid("Steve"),
            access_token: "0".to_owned(),
            user_type: "legacy".to_owned(),
            memory_mb: 2048,
            jvm_args: Vec::new(),
            game_args: vec!["--username".to_owned(), "Steve".to_owned()],
            width: 1280,
            height: 720,
        }
    }

    #[test]
    fn argv_starts_with_java_and_has_memory_flags() {
        let argv = build_argv(&spec(), &java(21));
        assert!(argv[0].ends_with("java"), "{}", argv[0]);
        assert!(argv.contains(&"-Xmx2048M".to_owned()));
        assert!(argv.contains(&"-Xms1024M".to_owned()));
        assert!(argv.contains(&"-Dminecraft.launcher.brand=TapMC".to_owned()));
    }

    #[test]
    fn macos_launch_adds_first_thread_flag_only_for_lwjgl3() {
        // LWJGL 3（1.13+）必须主线程建窗口；LWJGL 2（1.12.2 及以前）反过来，
        // 带上这条会让 Forge 的 SplashProgress 抢成 core profile，
        // 主线程 `glGenLists` 返回 0 直接崩（实测 1.12.2 Forge 复现）。
        let mut modern = spec();
        modern.classpath = vec![PathBuf::from("/libs/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar")];
        let argv = build_argv(&modern, &java(21));
        let legacy = build_argv(&spec(), &java(8));

        if cfg!(target_os = "macos") {
            let flag = argv
                .iter()
                .position(|a| a == "-XstartOnFirstThread")
                .expect("LWJGL 3 的 argv 里必须有 -XstartOnFirstThread");
            let main = argv
                .iter()
                .position(|a| a == "net.minecraft.client.main.Main")
                .expect("主类");
            assert!(flag < main, "这个参数必须在主类之前，否则会被当游戏参数");
            assert!(
                !legacy.iter().any(|a| a == "-XstartOnFirstThread"),
                "LWJGL 2 不该带这个参数：{legacy:?}"
            );
        }
    }

    #[test]
    fn classpath_is_added_once_when_missing() {
        let argv = build_argv(&spec(), &java(21));
        assert_eq!(
            argv.iter().filter(|a| *a == "-cp").count(),
            1,
            "版本 JSON 没给 -cp 时必须自己补一个"
        );
        assert!(argv.contains(&"/libs/a.jar".to_owned()));
    }

    #[test]
    fn classpath_from_version_json_is_not_duplicated() {
        let mut spec = spec();
        spec.jvm_args = vec!["-cp".to_owned(), tapmc_launch_cp()];
        let argv = build_argv(&spec, &java(21));
        assert_eq!(argv.iter().filter(|a| *a == "-cp").count(), 1);
    }

    fn tapmc_launch_cp() -> String {
        args::join_paths(&[PathBuf::from("/libs/a.jar")])
    }

    #[test]
    fn main_class_sits_between_jvm_and_game_args() {
        let argv = build_argv(&spec(), &java(21));
        let main = argv
            .iter()
            .position(|a| a == "net.minecraft.client.main.Main")
            .expect("主类");
        let game = argv
            .iter()
            .position(|a| a == "--username")
            .expect("游戏参数");
        assert!(main < game);
    }

    #[test]
    fn java8_gets_parallel_gc_not_g1() {
        let flags = java_extra_args(8);
        assert!(flags.iter().any(|f| f == "-XX:+UseParallelGC"));
        assert!(!flags.iter().any(|f| f == "-XX:+UseG1GC"));
    }

    #[test]
    fn java21_gets_g1() {
        let flags = java_extra_args(21);
        assert!(flags.iter().any(|f| f == "-XX:+UseG1GC"));
    }

    #[test]
    fn offline_uuid_matches_mojang_algorithm() {
        // 已知值：md5("OfflinePlayer:Notch") = b50ad385829da141a2167e7d7539ba7f
        assert_eq!(
            offline_uuid("Notch"),
            format_uuid("b50ad385-829d-a141-a216-7e7d7539ba7f")
        );
        // 格式必须是带横线的 UUID，服务端按这个解析。
        assert_eq!(offline_uuid("Notch").len(), 36);
        assert_eq!(offline_uuid("Notch").matches('-').count(), 4);
    }

    fn format_uuid(raw: &str) -> String {
        raw.replace('-', "")
            .as_bytes()
            .chunks(2)
            .enumerate()
            .map(|(i, chunk)| {
                let hex = String::from_utf8(chunk.to_vec()).expect("hex");
                if i == 4 || i == 6 || i == 8 || i == 10 {
                    format!("-{hex}")
                } else {
                    hex
                }
            })
            .collect::<String>()
    }

    #[test]
    fn username_is_sanitized_for_chinese_instance_names() {
        assert_eq!(clean_username("1.20.1 原版"), "1_20_1___");
        assert_eq!(clean_username("ab"), "Player");
        assert_eq!(clean_username(&"x".repeat(30)).len(), 16);
    }

    #[test]
    fn missing_paths_reports_absent_entries() {
        let spec = spec();
        let missing = missing_paths(&spec, &java(21));
        assert!(missing.iter().any(|p| p.ends_with("java")));
        assert!(missing.iter().any(|p| p.ends_with("a.jar")));
    }

    #[test]
    fn assemble_uses_instance_memory_and_offline_identity() {
        let instance = Instance {
            id: InstanceId::new("test").expect("id"),
            name: "Steve".to_owned(),
            game_version: "1.20.1".to_owned(),
            loader: tapmc_core::LoaderKind::Vanilla,
            loader_version: None,
            version_id: None,
            isolation: tapmc_core::IsolationMode::Isolated,
            java_override: None,
            memory_mb: MemorySpec::Fixed(3072),
            jvm_args: vec!["-Dfoo=bar".to_owned()],
            game_args: Vec::new(),
            created_at: OffsetDateTime::now_utc(),
        };
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "assets": "5",
                "assetIndex": {
                    "id": "5",
                    "sha1": "0000000000000000000000000000000000000000",
                    "size": 0,
                    "totalSize": 0,
                    "url": "https://example.invalid/5.json"
                },
                "arguments": {
                    "jvm": ["-cp", "${classpath}"],
                    "game": ["--username", "${auth_player_name}"]
                }
            }"#,
        )
        .expect("解析");
        let root = Root::new("/tmp/tapmc-launch-test");
        let spec = LaunchSpec::assemble(&instance, &version, &root, java(21), true).expect("组装");
        assert_eq!(spec.memory_mb, 3072);
        assert_eq!(spec.user_type, "legacy");
        assert_eq!(spec.username, "Steve");
        assert!(
            spec.jvm_args.iter().any(|a| a == "-Dfoo=bar"),
            "实例参数要追加"
        );
        assert_eq!(spec.asset_index, "5");
    }

    /// 12 组参数的快照矩阵（README §R-TAP-09 的验收项）。
    ///
    /// 不追求逐字节快照（换 JDK 路径就全红），而是每组断言"必须成立的不变量"：
    /// 谁在谁前面、`-cp` 只有一个、内存值来自实例——这些错了就是启动不了的错。
    #[test]
    fn launch_argv_snapshot_matrix() {
        struct Case {
            name: &'static str,
            memory_mb: u32,
            major: u32,
            classpath: Vec<PathBuf>,
            jvm_args: Vec<String>,
            game_args: Vec<String>,
            expect_xmx: &'static str,
        }

        let cases = vec![
            Case {
                name: "vanilla-default",
                memory_mb: 2048,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "vanilla-java8",
                memory_mb: 2048,
                major: 8,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "with-version-cp",
                memory_mb: 4096,
                major: 17,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec!["-cp".into(), "/l/a.jar".into()],
                game_args: vec![],
                expect_xmx: "-Xmx4096M",
            },
            Case {
                name: "empty-classpath",
                memory_mb: 1024,
                major: 21,
                classpath: vec![],
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx1024M",
            },
            Case {
                name: "many-libs",
                memory_mb: 8192,
                major: 21,
                classpath: (0..5)
                    .map(|i| PathBuf::from(format!("/l/{i}.jar")))
                    .collect(),
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx8192M",
            },
            Case {
                name: "user-jvm-args",
                memory_mb: 2048,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec!["-Dfoo=bar".into()],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "user-game-args",
                memory_mb: 2048,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec!["--demo".into()],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "tiny-memory",
                memory_mb: 512,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx512M",
            },
            Case {
                name: "java-jdk9-boundary",
                memory_mb: 2048,
                major: 9,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "classpath-flag-short",
                memory_mb: 2048,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec!["-classpath".into(), "/l/a.jar".into()],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "classpath-flag-equals",
                memory_mb: 2048,
                major: 21,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec!["-cp=/l/a.jar".into()],
                game_args: vec![],
                expect_xmx: "-Xmx2048M",
            },
            Case {
                name: "old-beta",
                memory_mb: 1024,
                major: 8,
                classpath: vec![PathBuf::from("/l/a.jar")],
                jvm_args: vec![],
                game_args: vec!["--username".into(), "Steve".into()],
                expect_xmx: "-Xmx1024M",
            },
        ];
        assert_eq!(cases.len(), 12, "矩阵就是 12 组，少一组说明有人删了覆盖");

        for case in cases {
            let mut spec = spec();
            spec.memory_mb = case.memory_mb;
            spec.classpath = case.classpath;
            spec.jvm_args = case.jvm_args.clone();
            spec.game_args = case.game_args.clone();
            let argv = build_argv(&spec, &java(case.major));

            assert!(argv[0].ends_with("java"), "{}", case.name);
            assert!(
                argv.iter().any(|a| a == case.expect_xmx),
                "{} 缺 {}",
                case.name,
                case.expect_xmx
            );
            // 自带 `-cp` / `-classpath` 时总数是 1（就是我们不补的那个），
            // 自带 `-cp=` 时是 0（合写形式不算独立 token），都没有时是我们补的 1 个。
            let expected_cp_tokens = if case
                .jvm_args
                .iter()
                .any(|a| a == "-cp" || a == "-classpath")
            {
                1
            } else if case.jvm_args.iter().any(|a| a.starts_with("-cp=")) {
                0
            } else {
                1
            };
            assert_eq!(
                argv.iter()
                    .filter(|a| *a == "-cp" || *a == "-classpath")
                    .count(),
                expected_cp_tokens,
                "{} 的 classpath 参数个数不对",
                case.name
            );
            let main = argv
                .iter()
                .position(|a| a == &spec.main_class)
                .expect("主类");
            let cp = argv
                .iter()
                .position(|a| a == "-cp" || a == "-classpath" || a.starts_with("-cp="))
                .expect("classpath 参数");
            assert!(cp < main, "{} 的 classpath 必须在主类之前", case.name);
            assert_eq!(
                argv.iter().filter(|a| *a == &spec.main_class).count(),
                1,
                "{} 的主类只能出现一次",
                case.name
            );
            if case.game_args.is_empty() {
                assert_eq!(
                    argv.last().map(String::as_str),
                    Some(spec.main_class.as_str())
                );
            } else {
                assert_eq!(argv.last(), case.game_args.last());
            }
        }
    }
}

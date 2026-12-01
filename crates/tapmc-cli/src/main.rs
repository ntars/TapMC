//! `tapmc-cli`：TapMC 的命令行门面（T-M1-07）。
//!
//! 六个命令：`install` / `launch` / `verify` / `list` / `java` / `mods`。
//! GUI 有的能力这里都有——排查问题时用户手上只剩终端，CLI 不能是残废版。
//!
//! 参数解析手写而非 clap：只有六个命令、十几个开关，手写能精确控制
//! `--help` 的中文排版与退出码，也少一个依赖。

#![forbid(unsafe_code)]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tapmc_core::{Instance, InstanceId, LoaderKind};
use tapmc_download::Hash;
use tapmc_install::vanilla::{self};
use tapmc_install::InstallProgress;
use tapmc_java::{pick, required_major, JavaScanner};
use tapmc_launch::{self as launch, GameProcess, LogLevel, LogLine};
use tapmc_meta::{MetaClient, RuleContext, VersionJson};
use tapmc_paths::Root;

/// 进度打印的最小间隔：每秒 2 行足够，多了反而看不清。
const PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

/// 初始化 tracing。
///
/// 用户看到的进度、结果走 `writeln!`（要的是排版可控）；`tracing` 只用来
/// 输出诊断信息，默认不打扰，`RUST_LOG=tapmc_launch=debug` 这类开关一开就能看。
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_writer(std::io::stderr)
        .try_init();
}

fn main() -> ExitCode {
    init_tracing();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            let _ = writeln!(std::io::stderr(), "失败：无法初始化异步运行时：{err}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run(args))
}

async fn run(args: Vec<String>) -> ExitCode {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return ExitCode::SUCCESS;
    };
    let rest = &args[1..];

    match command {
        "-h" | "--help" | "help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "-V" | "--version" => {
            let _ = writeln!(std::io::stdout(), "tapmc-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "install" => report(cmd_install(rest).await),
        "launch" => report(cmd_launch(rest).await),
        "verify" => report(cmd_verify(rest).await),
        "list" => report(cmd_list(rest)),
        "java" => report(cmd_java(rest).await),
        "mods" => report(cmd_mods(rest).await),
        "ai" => report(cmd_ai(rest).await),
        other => {
            let _ = writeln!(
                std::io::stderr(),
                "未知命令：{other}（试 `tapmc-cli --help`）"
            );
            ExitCode::FAILURE
        }
    }
}

fn report(result: Result<(), CliError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Message(message)) => {
            let _ = writeln!(std::io::stderr(), "失败：{message}");
            ExitCode::FAILURE
        }
    }
}

/// CLI 自己的错误：业务错误都已在底层转成可读文本，这里只带一条消息。
///
/// 六个命令全部落地后 `NotImplemented` 变体已删除——留着它就是给「还没做」
/// 留一个出口，而手册要求未实现的东西不许伪装成命令。
enum CliError {
    Message(String),
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}

macro_rules! bail {
    ($($arg:tt)*) => {
        return Err(CliError::Message(format!($($arg)*)))
    };
}

fn print_help() {
    let help = r#"TapMC 命令行

用法：
  tapmc-cli <命令> [选项]

命令：
  install   装一个实例（默认原版）。--version <id> --instance <id> [--name <名>] [--skip-assets] [--pool <1-32>]
  launch    启动实例。--instance <id> [--offline] [--width <px>] [--height <px>]
  verify    校验实例文件完整性（SHA1）。--instance <id>
  list      列出所有实例
  java      管理 Java 运行时。scan | match --instance <id> | install <主版本>
  mods      管理模组。list|check|dir|add|remove|enable|disable --instance <id> [--file <jar|文件名>] [--force]\n            parse --dir <目录>（体检一批 jar 的解析成功率）
  ai        管理 AI 层。status | perms | grant <能力> | revoke <能力> | diag <日志路径>
            能力名：crash-analysis / write-datapack / write-script / write-full-mod / takeover / companion

全局：
  -h, --help       显示本帮助
  -V, --version    显示版本

环境变量：
  TAPMC_ROOT       覆盖数据根目录（默认按平台取）
  RUST_LOG         日志级别（error/warn/info/debug/trace）
"#;
    let _ = writeln!(std::io::stdout(), "{help}");
}

/// 极简 `--key value` / `--flag` 解析。
struct Flags {
    pairs: Vec<(String, String)>,
    switches: Vec<String>,
    /// 不带 `--` 的裸参数。只有 `mods add --from modrinth jei` 这类命令收。
    positionals: Vec<String>,
}

impl Flags {
    fn parse(args: &[String]) -> Result<Self, CliError> {
        let mut pairs = Vec::new();
        let mut switches = Vec::new();
        let positionals = Vec::new();
        let mut index = 0;
        while index < args.len() {
            let token = &args[index];
            if !token.starts_with("--") {
                bail!("无法识别的参数：{token}");
            }
            let key = token.trim_start_matches("--").to_owned();
            let is_switch = matches!(
                key.as_str(),
                "skip-assets" | "offline" | "help" | "force" | "json"
            );
            if is_switch {
                switches.push(key);
                index += 1;
                continue;
            }
            let Some(value) = args.get(index + 1) else {
                bail!("{token} 需要一个值");
            };
            pairs.push((key, value.clone()));
            index += 2;
        }
        Ok(Self {
            pairs,
            switches,
            positionals,
        })
    }

    /// 允许裸参数（`--from modrinth jei journeymap`）。
    ///
    /// 只有模组子命令用它：其它命令多出一个裸参数一律当错误，
    /// 免得 `--version 1.20.1 1.20.2` 这种手滑被静默忽略。
    fn parse_loose(args: &[String]) -> Result<Self, CliError> {
        let mut pairs = Vec::new();
        let mut switches = Vec::new();
        let mut positionals = Vec::new();
        let mut index = 0;
        while index < args.len() {
            let token = &args[index];
            if !token.starts_with("--") {
                positionals.push(token.clone());
                index += 1;
                continue;
            }
            let key = token.trim_start_matches("--").to_owned();
            let is_switch = matches!(
                key.as_str(),
                "skip-assets" | "offline" | "help" | "force" | "json"
            );
            if is_switch {
                switches.push(key);
                index += 1;
                continue;
            }
            let Some(value) = args.get(index + 1) else {
                bail!("{token} 需要一个值");
            };
            pairs.push((key, value.clone()));
            index += 2;
        }
        Ok(Self {
            pairs,
            switches,
            positionals,
        })
    }

    fn positional(&self) -> Vec<&str> {
        self.positionals.iter().map(String::as_str).collect()
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn require(&self, key: &str) -> Result<&str, CliError> {
        self.get(key)
            .ok_or_else(|| CliError::Message(format!("缺少 --{key}")))
    }

    /// 取同一个键的全部值（`--file a.jar --file b.jar` 要能都拿到）。
    fn all(&self, key: &str) -> Vec<&str> {
        self.pairs
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    fn has(&self, key: &str) -> bool {
        self.switches.iter().any(|s| s == key)
    }
}

fn root() -> Result<Root, CliError> {
    let root = Root::discover().map_err(|err| CliError::Message(err.to_string()))?;
    root.ensure()
        .map_err(|err| CliError::Message(err.to_string()))?;
    Ok(root)
}

/// 一个实例的版本 id：从 `instance.json` 读，没有就报错。
fn load_instance(root: &Root, id: &str) -> Result<Instance, CliError> {
    let id = InstanceId::new(id).map_err(|err| CliError::Message(err.to_string()))?;
    let path = root.instance_json(&id);
    let text = std::fs::read_to_string(&path)
        .map_err(|err| CliError::Message(format!("读 {} 失败：{err}", path.display())))?;
    Instance::from_json(&text).map_err(|err| CliError::Message(err.to_string()))
}

async fn cmd_install(args: &[String]) -> Result<(), CliError> {
    let flags = Flags::parse(args)?;
    let version_id = flags.require("version")?.to_owned();
    let instance_raw = flags.get("instance").unwrap_or(&version_id).to_owned();
    let pool = match flags.get("pool") {
        Some(value) => Some(
            value
                .parse::<usize>()
                .map_err(|_| CliError::Message(format!("--pool 必须是数字，收到 `{value}`")))?,
        ),
        None => None,
    };

    let mut request = tapmc_install::dispatch::InstallRequest::new(version_id, instance_raw);
    request.name = flags.get("name").map(str::to_owned);
    request.loader = flags.get("loader").unwrap_or("vanilla").to_owned();
    request.loader_version = flags.get("loader-version").map(str::to_owned);
    request.pool = pool.unwrap_or(8);
    request.skip_assets = flags.has("skip-assets");

    let started = Instant::now();
    // 回调要 `Fn`（可能被并发调用），节流状态只能放原子量。
    let last_at = Arc::new(AtomicU64::new(0));
    let last_stage = Arc::new(AtomicU8::new(u8::MAX));
    let progress = move |update: InstallProgress| {
        let now = started.elapsed().as_millis() as u64;
        let stage_byte = update.stage as u8;
        let changed = last_stage.swap(stage_byte, Ordering::Relaxed) != stage_byte;
        let elapsed_since = now.saturating_sub(last_at.load(Ordering::Relaxed));
        if !changed && elapsed_since < PROGRESS_INTERVAL.as_millis() as u64 {
            return;
        }
        last_at.store(now, Ordering::Relaxed);
        emit_progress(&update, started);
    };

    let root = root()?;
    let outcome = tapmc_install::dispatch::install(root, request, progress)
        .await
        .map_err(|err| CliError::Message(err.to_string()))?;

    let mut out = std::io::stdout().lock();
    match outcome {
        tapmc_install::dispatch::InstallOutcome::NeedsUser {
            jar,
            instructions,
            detected,
        } => {
            // OptiFine 没有可调用的 installer：把命令摆出来，用户跑完再执行同一条命令。
            let _ = writeln!(out, "optifine_jar={}", jar.display());
            let _ = write!(out, "{instructions}");
            if detected.is_empty() {
                let _ = writeln!(
                    out,
                    "还没有检测到 OptiFine 安装；装完再执行同一条命令即可自动识别。"
                );
            } else {
                let _ = writeln!(out, "已检测到：{}", detected.join("、"));
            }
        }
        tapmc_install::dispatch::InstallOutcome::Ready(installed) => {
            let _ = writeln!(
                out,
                "libraries={} natives={} assets={} bytes={} java={}",
                installed.libraries,
                installed.natives,
                installed.assets,
                installed.bytes,
                installed.java_major
            );
            let _ = writeln!(
                out,
                "installed {} to instances/{}",
                installed.version_id, installed.instance.id
            );
            if installed.loader != LoaderKind::Vanilla {
                let _ = writeln!(
                    out,
                    "loader={} loader_version={} version_id={} libraries={} bytes={}",
                    installed.instance.loader.as_str(),
                    installed.loader_version.unwrap_or_default(),
                    installed.version_id,
                    installed.libraries,
                    installed.bytes
                );
            }
        }
    }
    Ok(())
}

fn emit_progress(update: &InstallProgress, started: Instant) {
    let mut out = std::io::stdout().lock();
    match update.percent() {
        Some(percent) => {
            let _ = writeln!(
                out,
                "[{:>5.1}s] {:<12} {}/{} ({percent:.0}%)",
                started.elapsed().as_secs_f64(),
                update.stage.label(),
                update.done,
                update.total
            );
        }
        None => {
            let _ = writeln!(
                out,
                "[{:>5.1}s] {}",
                started.elapsed().as_secs_f64(),
                update.stage.label()
            );
        }
    }
}

async fn cmd_launch(args: &[String]) -> Result<(), CliError> {
    let flags = Flags::parse(args)?;
    let instance_id = flags.require("instance")?;
    let offline = flags.has("offline");
    let width = match flags.get("width") {
        Some(raw) => raw
            .parse::<u32>()
            .map_err(|_| CliError::Message(format!("--width 要数字，收到 {raw}")))?,
        None => launch::DEFAULT_WIDTH,
    };
    let height = match flags.get("height") {
        Some(raw) => raw
            .parse::<u32>()
            .map_err(|_| CliError::Message(format!("--height 要数字，收到 {raw}")))?,
        None => launch::DEFAULT_HEIGHT,
    };

    let root = root()?;
    let instance = load_instance(&root, instance_id)?;

    // 选版本 → 选 java → 拼 spec → 解 natives → 查缺文件 → 拼 argv 全在 crate 里，
    // 与 GUI 走同一条路（`tapmc_launch::prepare`）。CLI 只负责把结果打给人看。
    let prepared = tapmc_launch::prepare::prepare(&root, &instance, offline, width, height)
        .map_err(|err| CliError::Message(err.to_string()))?;
    let _ = writeln!(
        std::io::stdout().lock(),
        "启动 {}（{}）：java={} 内存={}MB 参数={} 项",
        instance.name,
        launch::describe(&prepared.spec),
        prepared.java.label(),
        prepared.spec.memory_mb,
        prepared.argv.len()
    );

    let started = Instant::now();
    let sink = |line: LogLine| {
        // JVM 自己的报错行（`Error: Could not create the JVM`）没有 MC 的
        // `[thread/LEVEL]` 前缀，按原文打出来并标成 `----`，
        // 否则最关键的启动失败信息会被当成普通 INFO 淹没。
        let level = match line.level {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN ",
            LogLevel::Unknown => "----",
            _ => "INFO ",
        };
        let _ = writeln!(std::io::stdout().lock(), "[{level}] {}", line.message);
    };
    let mut process = GameProcess::spawn(&prepared.java.bin(), &prepared.argv[1..], sink)
        .map_err(|err| CliError::Message(err.to_string()))?;
    let _ = writeln!(
        std::io::stdout().lock(),
        "pid={} 已启动，按 Ctrl+C 结束进程树",
        process.pid()
    );

    // Ctrl+C 也要杀进程树，否则用户以为关了、java 还在跑。
    let pid = process.pid();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            tapmc_launch::kill_tree_by_pid(pid);
            std::process::exit(130);
        }
    });

    let status = process
        .wait()
        .await
        .map_err(|err| CliError::Message(format!("等待进程失败：{err}")))?;
    let code = status.code().unwrap_or(-1);
    let _ = writeln!(
        std::io::stdout().lock(),
        "退出码 {code}，运行 {}s",
        started.elapsed().as_secs()
    );
    if code != 0 {
        return Err(CliError::Message(format!("游戏以 {code} 退出")));
    }
    Ok(())
}

/// 实例实际要启动的版本 id。
///
/// 原版就是 `game_version`；装了加载器则是指向它注入的那份版本 JSON
/// （`fabric-loader-0.15.11-1.20.1` 之类）——目录名与 `instance.json` 里的
/// `loader_version` 必须一致，否则启动会退化成原版而且看不出原因。
fn version_id_for(instance: &Instance) -> String {
    // installer 自己定的 id 优先：它写出来的目录名才是真话。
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
        (LoaderKind::Forge, Some(version)) => {
            format!("{}-forge-{version}", instance.game_version)
        }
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

fn read_version_json(root: &tapmc_paths::Root, version_id: &str) -> Result<VersionJson, CliError> {
    let path = root
        .version_json(version_id)
        .map_err(|err| CliError::Message(err.to_string()))?;
    let text = std::fs::read_to_string(&path).map_err(|err| {
        CliError::Message(format!(
            "读不到 {}：{err}。先跑 tapmc-cli install --version {version_id}",
            path.display()
        ))
    })?;
    serde_json::from_str::<VersionJson>(&text)
        .map_err(|err| CliError::Message(format!("解析版本 JSON 失败：{err}")))
}

async fn cmd_verify(args: &[String]) -> Result<(), CliError> {
    let flags = Flags::parse(args)?;
    let instance_id = flags.require("instance")?;
    let instance = load_instance(&root()?, instance_id)?;
    let root = root()?;

    // 装了加载器时校验的应是**摊平后的**版本：加载器的库、主类都在子 JSON 里，
    // 只按 `game_version` 校验会把 10 个加载器库整个漏掉（实测 Legacy Fabric
    // 装了 10 个库，verify 却只数 756 个原版文件）。
    let version_id = version_id_for(&instance);
    let mut version = read_version_json(&root, &version_id)?;
    if let Some(parent_id) = version.inherits_from.clone() {
        let parent = read_version_json(&root, &parent_id)?;
        version = tapmc_meta::merge_versions(&parent, &version);
        // 摊平后 `downloads.client` 来自父版本，client.jar 也躺在父版本目录里
        // （`versions/1.20.1/1.20.1.jar`），不在 `versions/1.20.1-forge-47.2.0/`。
        // `plan` 用 `version.id` 拼 jar 路径，所以这里把 id 还原成父的，
        // 否则每个加载器实例都会稳定报「缺 1 个文件」。
        version.id = parent_id;
    }
    let meta = MetaClient::new(&root);
    let asset_index = match version.asset_index.as_ref() {
        Some(reference) => Some(
            meta.asset_index_with(reference)
                .await
                .map_err(|err| CliError::Message(err.to_string()))?,
        ),
        None => None,
    };
    let plan = vanilla::plan(
        &version,
        asset_index.as_ref(),
        &root,
        &RuleContext::current(),
        true,
    )
    .map_err(|err| CliError::Message(err.to_string()))?;

    let mut items: Vec<(PathBuf, Option<Hash>)> = Vec::new();
    if let Some(client) = &plan.client {
        items.push((client.dest.clone(), client.hash.clone()));
    }
    for task in plan.library_tasks.iter().chain(plan.asset_tasks.iter()) {
        items.push((task.dest.clone(), task.hash.clone()));
    }

    let mut checked = 0usize;
    let mut missing = 0usize;
    let mut broken = 0usize;
    for (dest, hash) in &items {
        checked += 1;
        if !dest.exists() {
            missing += 1;
            let _ = writeln!(std::io::stderr(), "缺失：{}", dest.display());
            continue;
        }
        let Some(hash) = hash else {
            continue;
        };
        match hash.verify_file(dest).await {
            Ok(true) => {}
            Ok(false) => {
                broken += 1;
                let _ = writeln!(std::io::stderr(), "损坏：{}", dest.display());
            }
            Err(err) => {
                broken += 1;
                let _ = writeln!(std::io::stderr(), "读不了：{}（{err}）", dest.display());
            }
        }
    }

    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "verified instance={} version={} checked={checked} missing={missing} broken={broken}",
        instance.id, instance.game_version
    );
    if missing + broken > 0 {
        return Err(CliError::Message(format!(
            "{missing} 个文件缺失、{broken} 个文件损坏"
        )));
    }
    Ok(())
}

fn cmd_list(_args: &[String]) -> Result<(), CliError> {
    let root = root()?;
    let mut instances = Vec::new();
    let entries = std::fs::read_dir(root.instances())
        .map_err(|err| CliError::Message(format!("读 instances 失败：{err}")))?;
    for entry in entries.flatten() {
        let path = entry.path().join("instance.json");
        if !path.is_file() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        match Instance::from_json(&text) {
            Ok(instance) => instances.push(instance),
            Err(err) => {
                let _ = writeln!(std::io::stderr(), "跳过 {}：{err}", path.display());
            }
        }
    }
    instances.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));

    let mut out = std::io::stdout().lock();
    if instances.is_empty() {
        let _ = writeln!(
            out,
            "没有实例。用 `tapmc-cli install --version 1.20.1` 建一个。"
        );
        return Ok(());
    }
    let _ = writeln!(out, "{:<28} {:<12} {:<10} 名称", "ID", "版本", "加载器");
    for instance in &instances {
        let _ = writeln!(
            out,
            "{:<28} {:<12} {:<10} {}",
            instance.id.as_str(),
            instance.game_version,
            instance.loader.as_str(),
            instance.name
        );
    }
    let _ = writeln!(out, "合计 {} 个实例", instances.len());
    Ok(())
}

async fn cmd_java(args: &[String]) -> Result<(), CliError> {
    let Some(sub) = args.first().map(String::as_str) else {
        bail!("用法：tapmc-cli java <scan|match|install>");
    };
    let rest = &args[1..];
    let root = root()?;
    let scanner = JavaScanner::new(root.clone());

    match sub {
        "scan" => {
            let runtimes = scanner.scan();
            let mut out = std::io::stdout().lock();
            for runtime in &runtimes {
                let _ = writeln!(out, "{runtime}");
            }
            let _ = writeln!(out, "共 {} 个运行时", runtimes.len());
            Ok(())
        }
        "match" => {
            let flags = Flags::parse(rest)?;
            let instance = load_instance(&root, flags.require("instance")?)?;
            let meta = MetaClient::new(&root);
            let version = meta
                .version(&instance.game_version)
                .await
                .map_err(|err| CliError::Message(err.to_string()))?;
            let needed = required_major(&version);
            let runtimes = scanner.scan();
            let mut out = std::io::stdout().lock();
            match pick(&runtimes, needed) {
                Some(runtime) => {
                    let _ = writeln!(
                        out,
                        "matched instance={} version={} needs_java={} -> {}",
                        instance.id, instance.game_version, needed, runtime
                    );
                    Ok(())
                }
                None => {
                    let _ = writeln!(
                        out,
                        "matched instance={} version={} needs_java={} -> NONE（先跑 tapmc-cli java install {needed}）",
                        instance.id, instance.game_version, needed
                    );
                    Err(CliError::Message(format!("缺 Java {needed}")))
                }
            }
        }
        "install" => {
            let Some(major) = rest.first() else {
                bail!("用法：tapmc-cli java install <主版本>");
            };
            let major: u32 = major
                .parse()
                .map_err(|_| CliError::Message(format!("主版本必须是数字：{major}")))?;
            let runtime = scanner
                .download(major, tapmc_java::Arch::current())
                .await
                .map_err(|err| CliError::Message(err.to_string()))?;
            let _ = writeln!(std::io::stdout(), "installed java {runtime}");
            Ok(())
        }
        other => Err(CliError::Message(format!(
            "未知子命令 java {other}（可用：scan / match / install）"
        ))),
    }
}

/// 模组目录：隔离实例走自己的 `.minecraft/mods`，共享实例走 `<root>/shared/mods`。
fn mods_dir(root: &Root, instance: &Instance) -> PathBuf {
    match instance.isolation {
        tapmc_core::IsolationMode::Shared => root.shared_mods(),
        tapmc_core::IsolationMode::Isolated => root.mods_dir(&instance.id),
    }
}

/// `ai` 子命令（手册 §6.10）。
///
/// 六个子命令刻意做成「能看见状态、能改授权、能跑诊断」三件事：
/// `status` / `perms` 是看见，`grant` / `revoke` 是改，`diag` 是跑。
/// **没有 `enable`**——总闸只能从 UI 开，因为开总闸这件事需要用户
/// 在完整上下文里读一遍六项说明，命令行一行敲下去太轻了。
async fn cmd_ai(args: &[String]) -> Result<(), CliError> {
    let Some(sub) = args.first().map(String::as_str) else {
        bail!("用法：tapmc-cli ai <status|perms|grant|revoke|diag>");
    };
    let rest = &args[1..];

    match sub {
        "status" => {
            // CLI 每次都是新进程，读不到 UI 的内存状态。
            // 这里读的是落盘的门禁快照（`<root>/.tapmc/ai-gate.json`），
            // 没有这个文件就说明用户从没配过，全关。
            let root = root()?;
            let path = root.path().join(".tapmc").join("ai-gate.json");
            let gate = load_gate(&path)?;

            let _ = writeln!(
                std::io::stdout(),
                "AI 总闸：{}",
                if gate.is_enabled() {
                    "已开启"
                } else {
                    "关闭"
                }
            );
            let _ = writeln!(std::io::stdout());
            let _ = writeln!(std::io::stdout(), "六项能力：");
            for f in tapmc_ai::AiFeature::ALL {
                let mark = if gate.allows(f) {
                    "已授权"
                } else {
                    "关闭"
                };
                let extra = if f.writes_disk() {
                    "（写磁盘）"
                } else {
                    ""
                };
                let _ = writeln!(std::io::stdout(), "  {:<12} {}{}", f.label(), mark, extra);
            }
            Ok(())
        }

        "perms" => {
            let _ = writeln!(std::io::stdout(), "工具注册表（AI 只能调用这些）：");
            let _ = writeln!(std::io::stdout());
            let _ = writeln!(std::io::stdout(), "  {:<18} {:<16} 危险级", "工具", "权限");
            for tool in tapmc_ai::tools::default_registry().describe() {
                let danger = match tool.danger {
                    tapmc_ai::Danger::Safe => "Safe",
                    tapmc_ai::Danger::Confirm => "Confirm（需用户确认）",
                    tapmc_ai::Danger::Forbidden => "Forbidden（不进模型可见列表）",
                };
                let _ = writeln!(
                    std::io::stdout(),
                    "  {:<18} {:<16} {}",
                    tool.name,
                    tool.perm_name,
                    danger
                );
            }
            Ok(())
        }

        "grant" => {
            let Some(name) = rest.first() else {
                bail!("用法：tapmc-cli ai grant <能力名>");
            };
            let feature = parse_feature(name)?;
            let root = root()?;
            let path = root.path().join(".tapmc").join("ai-gate.json");
            let mut gate = load_gate(&path)?;
            gate.grant(feature);
            save_gate(&path, &gate)?;
            let _ = writeln!(std::io::stdout(), "已授权：{}", feature.label());
            if !gate.is_enabled() {
                let _ = writeln!(
                    std::io::stdout(),
                    "注意：总闸仍关闭。授权不等于启用，请在应用内打开总闸。"
                );
            }
            Ok(())
        }

        "revoke" => {
            let Some(name) = rest.first() else {
                bail!("用法：tapmc-cli ai revoke <能力名|all>");
            };
            let root = root()?;
            let path = root.path().join(".tapmc").join("ai-gate.json");
            let mut gate = load_gate(&path)?;
            if name == "all" {
                gate.revoke_all();
                save_gate(&path, &gate)?;
                let _ = writeln!(std::io::stdout(), "已撤销全部授权");
            } else {
                let feature = parse_feature(name)?;
                gate.revoke(feature);
                save_gate(&path, &gate)?;
                let _ = writeln!(std::io::stdout(), "已撤销：{}", feature.label());
            }
            Ok(())
        }

        "diag" => {
            let Some(log_path) = rest.first() else {
                bail!("用法：tapmc-cli ai diag <日志路径>");
            };
            let log = std::fs::read_to_string(log_path)
                .map_err(|e| CliError::Message(format!("读不了 {log_path}：{e}")))?;

            // 关键：诊断先走本地规则库。规则命中就不需要模型，
            // 关掉 AI + 断网时这条路径必须照常可用（R-TAP-07c）。
            let hits = tapmc_ai::diagnose(&log);
            if hits.is_empty() {
                let _ = writeln!(
                    std::io::stdout(),
                    "本地规则库没有命中。\n\
                     此时可以开启 AI 让模型分析（需先配置端点），\n\
                     也可以把日志尾部贴到 issue 里请人看。"
                );
                return Ok(());
            }

            let _ = writeln!(std::io::stdout(), "命中 {} 条：", hits.len());
            for (i, hit) in hits.iter().enumerate() {
                let _ = writeln!(std::io::stdout());
                let _ = writeln!(std::io::stdout(), "[{}] {}", i + 1, hit.rule.title);
                let _ = writeln!(std::io::stdout(), "    原因：{}", hit.rule.detail);
                let _ = writeln!(std::io::stdout(), "    修法：{}", hit.rule.fix);
                if !hit.evidence.is_empty() {
                    let _ = writeln!(std::io::stdout(), "    证据：");
                    for line in &hit.evidence {
                        let trimmed: String = line.chars().take(160).collect();
                        let _ = writeln!(std::io::stdout(), "      | {trimmed}");
                    }
                }
            }
            Ok(())
        }

        other => bail!("未知子命令：ai {other}"),
    }
}

/// 把命令行给的能力名解析成枚举。接受 kebab-case 与 camelCase 两种写法，
/// 因为用户在 README 里看到的是 kebab，在 JSON 里看到的是 snake。
fn parse_feature(name: &str) -> Result<tapmc_ai::AiFeature, CliError> {
    use tapmc_ai::AiFeature;
    let normalized = name.to_ascii_lowercase().replace(['_', ' '], "-");
    let feature = match normalized.as_str() {
        "crash-analysis" | "crash" | "崩溃分析" => AiFeature::CrashAnalysis,
        "write-datapack" | "datapack" | "写数据包" => AiFeature::WriteDatapack,
        "write-script" | "script" | "写脚本" => AiFeature::WriteScript,
        "write-full-mod" | "mod" | "写完整模组" => AiFeature::WriteFullMod,
        "takeover" | "接管操作" => AiFeature::Takeover,
        "companion" | "陪玩" => AiFeature::Companion,
        other => bail!(
            "未知能力名：{other}\n\
             可用：crash-analysis / write-datapack / write-script / write-full-mod / takeover / companion"
        ),
    };
    Ok(feature)
}

/// 读门禁快照。文件不存在 = 全关（不是错误）。
fn load_gate(path: &Path) -> Result<tapmc_ai::AiGate, CliError> {
    let mut gate = tapmc_ai::AiGate::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(gate);
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        // 文件坏了就当作全关，不静默恢复成「上次的授权」——
        // 隐私路径上，坏数据只能往安全侧退。
        return Ok(gate);
    };

    gate.set_enabled(
        value
            .get("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    );
    if let Some(list) = value.get("granted").and_then(|v| v.as_array()) {
        for item in list {
            if let Some(name) = item.as_str() {
                if let Ok(feature) = parse_feature(name) {
                    gate.grant(feature);
                }
            }
        }
    }
    Ok(gate)
}

/// 写门禁快照。目录不存在就建。
fn save_gate(path: &Path, gate: &tapmc_ai::AiGate) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| CliError::Message(format!("建目录失败：{e}")))?;
    }
    // 用 kebab 名落盘，便于人手改。
    let names: Vec<String> = gate
        .granted()
        .iter()
        .map(|f| match f {
            tapmc_ai::AiFeature::CrashAnalysis => "crash-analysis".to_owned(),
            tapmc_ai::AiFeature::WriteDatapack => "write-datapack".to_owned(),
            tapmc_ai::AiFeature::WriteScript => "write-script".to_owned(),
            tapmc_ai::AiFeature::WriteFullMod => "write-full-mod".to_owned(),
            tapmc_ai::AiFeature::Takeover => "takeover".to_owned(),
            tapmc_ai::AiFeature::Companion => "companion".to_owned(),
        })
        .collect();
    let body = serde_json::json!({
        "enabled": gate.is_enabled(),
        "granted": names,
    });
    std::fs::write(
        path,
        serde_json::to_string_pretty(&body).unwrap_or_default(),
    )
    .map_err(|e| CliError::Message(format!("写 {path:?} 失败：{e}")))
}

async fn cmd_mods(args: &[String]) -> Result<(), CliError> {
    let Some(sub) = args.first().map(String::as_str) else {
        bail!("用法：tapmc-cli mods <list|check|dir|add|remove|enable|disable> --instance <id>");
    };
    let flags = Flags::parse_loose(&args[1..])?;
    // `parse` 是对任意目录做体检，不需要实例，所以放在加载实例之前。
    if sub == "parse" {
        return mods_parse(&flags);
    }
    let root = root()?;
    let instance = load_instance(&root, flags.require("instance")?)?;
    let dir = mods_dir(&root, &instance);

    match sub {
        "search" => return mods_search(&flags, &instance).await,
        "dir" => {
            let _ = writeln!(std::io::stdout(), "{}", dir.display());
            Ok(())
        }
        "list" => mods_list(&dir),
        "check" => mods_check(&dir),
        "add" => mods_add(&dir, &flags, &instance).await,
        "remove" => mods_remove(&dir, &flags),
        "enable" => mods_toggle(&dir, &flags, true),
        "disable" => mods_toggle(&dir, &flags, false),
        other => bail!(
            "未知子命令 mods {other}（可用：list / check / dir / parse / search / add / remove / enable / disable）"
        ),
    }
}

/// 解析任意目录（不进实例）：M2 验收「100 个真实模组 jar 解析成功率 ≥95%」用的就是它。
fn mods_parse(flags: &Flags) -> Result<(), CliError> {
    let dir = PathBuf::from(flags.require("dir")?);
    if !dir.is_dir() {
        bail!("{} 不是目录", dir.display());
    }
    let report = tapmc_mods::scan_dir(&dir);
    let mut out = std::io::stdout().lock();
    for item in report.mods.iter().chain(report.disabled.iter()) {
        let _ = writeln!(
            out,
            "ok      {:<40} id={:<24} version={:<16} format={}",
            item.file_name(),
            item.id,
            item.version,
            item.format.label()
        );
    }
    for failure in &report.failed {
        let _ = writeln!(out, "failed  {}", failure.path.display());
        let _ = writeln!(out, "        原因：{}", failure.error);
    }
    let _ = writeln!(
        out,
        "attempted={} ok={} failed={} success_rate={:.1}%",
        report.attempted(),
        report.mods.len() + report.disabled.len(),
        report.failed.len(),
        report.success_rate() * 100.0
    );
    Ok(())
}

fn mods_list(dir: &Path) -> Result<(), CliError> {
    let report = tapmc_mods::scan_dir(dir);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "目录 {}", dir.display());
    if report.attempted() == 0 {
        let _ = writeln!(out, "（空：没有 jar）");
    } else {
        let _ = writeln!(
            out,
            "{:<28} {:<12} {:<10} {:<6} 文件",
            "ID", "版本", "加载器", "状态"
        );
        for (item, state) in report
            .mods
            .iter()
            .map(|item| (item, "启用"))
            .chain(report.disabled.iter().map(|item| (item, "禁用")))
        {
            let _ = writeln!(
                out,
                "{:<28} {:<12} {:<10} {:<6} {}",
                item.id,
                item.version,
                item.loader.as_str(),
                state,
                item.file_name()
            );
        }
    }
    for failure in &report.failed {
        let _ = writeln!(
            out,
            "解析失败 {}：{}",
            failure
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| failure.path.display().to_string()),
            failure.error
        );
    }
    let _ = writeln!(
        out,
        "合计 {} 个模组（启用 {} / 禁用 {}），解析失败 {}，忽略非 jar {}，成功率 {:.1}%",
        report.mods.len() + report.disabled.len(),
        report.mods.len(),
        report.disabled.len(),
        report.failed.len(),
        report.ignored,
        report.success_rate() * 100.0
    );
    Ok(())
}

fn mods_check(dir: &Path) -> Result<(), CliError> {
    let report = tapmc_mods::scan_dir(dir);
    // 只看启用态：禁用等于没装，加载器不会看见它。
    let deps = tapmc_mods::analyze(&report.mods);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", deps.summary());
    for item in &deps.missing {
        let _ = writeln!(out, "缺前置：{}", item.line());
    }
    for (target, requesters) in deps.missing_by_target() {
        let _ = writeln!(
            out,
            "汇总：需要安装 {}，被 {} 个模组依赖（{}）",
            target,
            requesters.len(),
            requesters.join("、")
        );
        if let Some(found) = report
            .disabled
            .iter()
            .find(|item| item.all_ids.iter().any(|id| id == &target))
        {
            let enabled_name = tapmc_mods::enabled_path(&found.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| found.file_name());
            let _ = writeln!(
                out,
                "提示：{} 已装但被禁用（{}），`tapmc-cli mods enable --instance <id> --file {}` 即可满足",
                target,
                found.file_name(),
                enabled_name
            );
        }
    }
    for conflict in &deps.conflicts {
        let _ = writeln!(
            out,
            "冲突[{}]：{}",
            conflict.reason.label(),
            conflict.line()
        );
    }
    if deps.is_ok() {
        let _ = writeln!(out, "依赖检查通过（{} 个模组）", deps.checked);
        return Ok(());
    }
    Err(CliError::Message(format!(
        "依赖检查未通过：缺 {} 个前置、{} 个冲突",
        deps.missing.len(),
        deps.conflicts.len()
    )))
}

async fn mods_add(dir: &Path, flags: &Flags, instance: &Instance) -> Result<(), CliError> {
    // `--from modrinth jei journeymap` 走网络；`--file a.jar` 走本地文件。两种可以混着给。
    let mut from_source = false;
    let mut source = None;
    if let Some(from) = flags.get("from") {
        match from {
            "modrinth" | "curseforge" => {
                from_source = true;
                source = Some(from.to_owned());
            }
            other => bail!("不支持的模组源 `{other}`（目前：modrinth / curseforge）"),
        }
    }
    let slugs = flags.positional();
    if from_source && slugs.is_empty() {
        bail!("`mods add --from modrinth` 需要至少一个项目 slug（如 jei）");
    }
    if from_source {
        match source.as_deref() {
            Some("curseforge") => mods_add_from_curseforge(dir, instance, &slugs, flags).await?,
            _ => mods_add_from_modrinth(instance, &slugs, flags).await?,
        }
    }

    let mut files = flags.all("file");
    files.extend(flags.all("files"));
    if files.is_empty() {
        if from_source {
            return Ok(());
        }
        bail!("缺少 --file <jar>（可重复），或用 `--from modrinth <slug>` 从模组源装");
    }
    std::fs::create_dir_all(dir)
        .map_err(|err| CliError::Message(format!("建目录 {} 失败：{err}", dir.display())))?;

    let mut out = std::io::stdout().lock();
    let mut added = 0_usize;
    for raw in files {
        let source = PathBuf::from(raw);
        // 先解析再落盘：加载器认不出的 jar 装进去只会让启动失败，还不如当場拒绝。
        let parsed = tapmc_mods::read_mod(&source)
            .map_err(|err| CliError::Message(format!("{raw}：{err}")))?;
        let name = source
            .file_name()
            .map(|n| n.to_owned())
            .ok_or_else(|| CliError::Message(format!("{raw} 不是文件路径")))?;
        let dest = dir.join(&name);
        if dest.exists() && !flags.has("force") {
            bail!("{} 已存在（加 --force 覆盖）", dest.display());
        }
        std::fs::copy(&source, &dest)
            .map_err(|err| CliError::Message(format!("复制到 {} 失败：{err}", dest.display())))?;
        let _ = writeln!(
            out,
            "added {} id={} name={} version={} loader={}",
            name.to_string_lossy(),
            parsed.id,
            parsed.name,
            parsed.version,
            parsed.loader.as_str()
        );
        added += 1;
    }
    let _ = writeln!(out, "合计 {} 个模组已装到 {}", added, dir.display());
    Ok(())
}

/// `mods add --from modrinth <slug>...`：查源 → 挑版本 → 下载 → 解析 → 落盘。
///
/// 下载走 `tapmc-download`（带重试/续传/校验），本函数只负责挑文件和落盘，
/// 落盘前一定先解析——源上挂着但本加载器读不了的 jar 不该进 mods 目录。
/// `mods add --from modrinth <slug>...`：查源 → 挑版本 → 下载 → 解析 → 落盘。
///
/// 具体流程在 `tapmc_mods::install_from_modrinth`——GUI 的下载页走同一条路，
/// CLI 这里只负责把结果打成命令行能看的一行。
async fn mods_add_from_modrinth(
    instance: &Instance,
    slugs: &[&str],
    flags: &Flags,
) -> Result<(), CliError> {
    let root = root()?;
    let force = flags.has("force");
    let mut out = std::io::stdout().lock();
    for slug in slugs {
        let installed = tapmc_mods::install_from_modrinth(
            &root,
            instance,
            slug,
            tapmc_mods::ContentKind::Mod,
            force,
            |_stage| {},
        )
        .await
        .map_err(|err| CliError::Message(format!("{slug}：{err}")))?;
        let _ = writeln!(
            out,
            "added {} id={} name={} version={} loader={}（源版本 {}）",
            installed.filename,
            installed.id,
            installed.name,
            installed.version,
            instance.loader.as_str(),
            installed.source_version
        );
    }
    Ok(())
}

/// `mods add --from curseforge <mod id>`：要用户自己的 Key。
///
/// CurseForge 的 files 接口**只给 `downloadUrl`、不给 sha1**，且作者可以关掉第三方
/// 分发（此时 `downloadUrl` 是 null）。所以这里能装就装，装不了就把网页地址给出来，
/// 让用户手动下载后走 `--file`——这条兜底路径不依赖 Key，永远可用。
async fn mods_add_from_curseforge(
    dir: &Path,
    instance: &Instance,
    ids: &[&str],
    flags: &Flags,
) -> Result<(), CliError> {
    let curseforge =
        tapmc_mods::CurseForge::from_env().map_err(|err| CliError::Message(err.to_string()))?;
    std::fs::create_dir_all(dir)
        .map_err(|err| CliError::Message(format!("建目录 {} 失败：{err}", dir.display())))?;
    let root = root()?;
    let downloader = std::sync::Arc::new(tapmc_download::Downloader::new());
    let cache = root.cache().join("mods");

    let mut out = std::io::stdout().lock();
    for id in ids {
        let versions = curseforge
            .files(id)
            .await
            .map_err(|err| CliError::Message(format!("{id}：{err}")))?;
        let Some(version) = versions.iter().find(|v| {
            v.game_versions.is_empty()
                || v.game_versions.iter().any(|g| g == &instance.game_version)
        }) else {
            bail!(
                "{id} 没有适配 {} 的文件；去 https://www.curseforge.com/minecraft/mc-mods/{id}/files 手动挑一个，再用 `mods add --file <jar>`",
                instance.game_version
            );
        };
        let file = &version.files[0];
        let staged = cache.join(&file.filename);
        let mut task = tapmc_download::DownloadTask::new(file.url.clone(), staged.clone());
        if file.size > 0 {
            task = task.with_size(file.size);
        }
        downloader
            .fetch(&task)
            .await
            .map_err(|err| CliError::Message(format!("下载 {} 失败：{err}", file.filename)))?;

        let parsed = tapmc_mods::read_mod(&staged)
            .map_err(|err| CliError::Message(format!("{}：{err}", file.filename)))?;
        let dest = dir.join(&file.filename);
        if dest.exists() && !flags.has("force") {
            bail!("{} 已存在（加 --force 覆盖）", dest.display());
        }
        std::fs::copy(&staged, &dest)
            .map_err(|err| CliError::Message(format!("复制到 {} 失败：{err}", dest.display())))?;
        let _ = writeln!(
            out,
            "added {} id={} name={} version={} loader={}（源版本 {}）",
            file.filename,
            parsed.id,
            parsed.name,
            parsed.version,
            parsed.loader.as_str(),
            version.version
        );
    }
    Ok(())
}

/// `mods search --from modrinth <关键词>`：只列元数据，不下载。
async fn mods_search(flags: &Flags, instance: &Instance) -> Result<(), CliError> {
    let Some(source) = flags.get("from") else {
        bail!("缺少 --from（目前：modrinth / curseforge）");
    };
    let query = flags.positional().join(" ");
    if query.trim().is_empty() {
        bail!("缺少搜索关键词");
    }
    let limit = flags
        .get("limit")
        .and_then(|raw| raw.parse::<usize>().ok())
        .unwrap_or(10);
    let modrinth = tapmc_mods::Modrinth::new();
    let hits = match source {
        "modrinth" => {
            modrinth
                .search(
                    &query,
                    Some(instance.loader),
                    Some(&instance.game_version),
                    limit,
                )
                .await
        }
        // CurseForge 要用户自己的 Key（它的条款不允许启动器内置 Key），
        // 没有 Key 时把「怎么申请 / 怎么绕过」原样抛给用户，而不是一句不支持。
        "curseforge" => match tapmc_mods::CurseForge::from_env() {
            Ok(curseforge) => {
                curseforge
                    .search(&query, Some(&instance.game_version), limit)
                    .await
            }
            Err(err) => bail!("{err}"),
        },
        other => bail!("不支持的模组源 `{other}`（目前：modrinth / curseforge）"),
    }
    .map_err(|err| CliError::Message(err.to_string()))?;

    let mut out = std::io::stdout().lock();
    if hits.is_empty() {
        let _ = writeln!(
            out,
            "没有匹配 `{query}` 的模组（{} / {}）",
            instance.loader.as_str(),
            instance.game_version
        );
        return Ok(());
    }
    let _ = writeln!(out, "{:<34} {:<26} {:>12}  简介", "slug", "名称", "下载量");
    for hit in &hits {
        let _ = writeln!(
            out,
            "{:<34} {:<26} {:>12}  {}",
            hit.slug,
            truncate(&hit.title, 26),
            hit.downloads,
            truncate(&hit.description, 60)
        );
    }
    Ok(())
}

fn truncate(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let short: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{short}…")
}

/// 只接受纯文件名：拒绝 `/`、`\`、`..`，否则 `--file ../../instance.json` 就能删掉实例元数据。
fn safe_file_name(raw: &str) -> Result<String, CliError> {
    let name = raw.rsplit(['/', '\\']).next().unwrap_or(raw).to_owned();
    if name.is_empty() || name == "." || name == ".." || name.contains("..") {
        bail!("不安全的文件名：{raw}");
    }
    if name != raw {
        bail!("--file 只接受文件名，不要带目录：{raw}");
    }
    Ok(name)
}

/// 在目录里找这个文件名对应的真实路径：用户可能给的是 `x.jar`，实际文件是 `x.jar.disabled`。
fn locate(dir: &Path, name: &str) -> Option<PathBuf> {
    let plain = dir.join(name);
    if plain.is_file() {
        return Some(plain);
    }
    let with_suffix = dir.join(format!("{name}{}", ".disabled"));
    if with_suffix.is_file() {
        return Some(with_suffix);
    }
    None
}

fn mods_remove(dir: &Path, flags: &Flags) -> Result<(), CliError> {
    let mut names = flags.all("file");
    names.extend(flags.all("files"));
    if names.is_empty() {
        bail!("缺少 --file <文件名>");
    }
    let mut out = std::io::stdout().lock();
    for raw in names {
        let name = safe_file_name(raw)?;
        let path = locate(dir, &name)
            .ok_or_else(|| CliError::Message(format!("{} 下没有 {name}", dir.display())))?;
        std::fs::remove_file(&path)
            .map_err(|err| CliError::Message(format!("删 {} 失败：{err}", path.display())))?;
        let _ = writeln!(out, "removed {}", path.display());
    }
    Ok(())
}

fn mods_toggle(dir: &Path, flags: &Flags, enable: bool) -> Result<(), CliError> {
    let mut names = flags.all("file");
    names.extend(flags.all("files"));
    if names.is_empty() {
        bail!("缺少 --file <文件名>");
    }
    let mut out = std::io::stdout().lock();
    for raw in names {
        let name = safe_file_name(raw)?;
        let path = locate(dir, &name)
            .ok_or_else(|| CliError::Message(format!("{} 下没有 {name}", dir.display())))?;
        let target = if enable {
            tapmc_mods::enabled_path(&path)
        } else {
            tapmc_mods::disabled_path(&path)
        };
        if target != path {
            std::fs::rename(&path, &target).map_err(|err| {
                CliError::Message(format!(
                    "{} → {} 失败：{err}",
                    path.display(),
                    target.display()
                ))
            })?;
        }
        let state = if enable { "enabled" } else { "disabled" };
        let _ = writeln!(out, "{state} {}", target.display());
    }
    Ok(())
}

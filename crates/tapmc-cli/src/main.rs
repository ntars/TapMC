//! `tapmc-cli`：TapMC 的命令行门面（T-M1-07）。
//!
//! 六个命令：`install` / `launch` / `verify` / `list` / `java` / `mods`。
//! GUI 有的能力这里都有——排查问题时用户手上只剩终端，CLI 不能是残废版。
//!
//! 参数解析手写而非 clap：只有六个命令、十几个开关，手写能精确控制
//! `--help` 的中文排版与退出码，也少一个依赖。

#![forbid(unsafe_code)]

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tapmc_core::{Instance, InstanceId};
use tapmc_download::Hash;
use tapmc_install::vanilla::{self};
use tapmc_install::{InstallOptions, InstallProgress, InstallStage, Installer};
use tapmc_java::{pick, required_major, JavaRuntime, JavaScanner};
use tapmc_launch::{self as launch, GameProcess, LaunchSpec, LogLevel, LogLine};
use tapmc_meta::{MetaClient, RuleContext, VersionJson};
use tapmc_paths::Root;

/// 进度打印的最小间隔：每秒 2 行足够，多了反而看不清。
const PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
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
        "mods" => report(cmd_mods(rest)),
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
        Err(CliError::NotImplemented(what)) => {
            let _ = writeln!(std::io::stderr(), "未实现：{what}");
            ExitCode::from(2)
        }
    }
}

/// CLI 自己的错误：业务错误都已在底层转成可读文本，这里只带一条消息。
enum CliError {
    Message(String),
    NotImplemented(&'static str),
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
  mods      管理模组。list --instance <id> | add --instance <id> --file <jar>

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
}

impl Flags {
    fn parse(args: &[String]) -> Result<Self, CliError> {
        let mut pairs = Vec::new();
        let mut switches = Vec::new();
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
        Ok(Self { pairs, switches })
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
    let instance_id =
        InstanceId::new(&instance_raw).map_err(|err| CliError::Message(err.to_string()))?;

    let pool = match flags.get("pool") {
        Some(value) => Some(
            value
                .parse::<usize>()
                .map_err(|_| CliError::Message(format!("--pool 必须是数字，收到 `{value}`")))?,
        ),
        None => None,
    };

    let root = root()?;
    let installer = Installer::with_pool(root, pool.unwrap_or(8))
        .map_err(|err| CliError::Message(err.to_string()))?;

    let mut options = InstallOptions::new(version_id.clone(), instance_id);
    options.name = flags.get("name").map(str::to_owned);
    options.skip_assets = flags.has("skip-assets");

    let started = Instant::now();
    // `install_vanilla` 要 `Fn`（可能被并发调用），所以节流状态只能放原子量，
    // 不能用闭包捕获的 `mut` 变量。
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

    let report = installer
        .install_vanilla(&options, progress)
        .await
        .map_err(|err| CliError::Message(err.to_string()))?;

    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "libraries={} natives={} assets={} bytes={} java={}",
        report.libraries, report.natives, report.assets, report.bytes, report.java_major
    );
    let _ = writeln!(
        out,
        "installed {} to instances/{}",
        report.version_id, report.instance.id
    );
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
    let version = read_version_json(&root, &instance.game_version)?;

    let scanner = JavaScanner::new(root.clone());
    let runtimes = scanner.scan();
    let needed = required_major(&version);
    let Some(java) = pick_java(&runtimes, &instance, needed) else {
        return Err(CliError::Message(format!(
            "这个版本需要 Java {needed}，本机没找到。先跑：tapmc-cli java install {needed}"
        )));
    };

    let mut spec = LaunchSpec::assemble(&instance, &version, &root, java.clone(), offline)
        .map_err(|err| CliError::Message(err.to_string()))?;
    spec.width = width;
    spec.height = height;

    let missing = launch::missing_paths(&spec, &java);
    if !missing.is_empty() {
        let list = missing
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n  ");
        return Err(CliError::Message(format!(
            "启动前检查失败，缺这些路径：\n  {list}\n先跑 tapmc-cli install --version {} --instance {}",
            instance.game_version, instance.id
        )));
    }

    let argv = launch::build_argv(&spec, &java);
    let _ = writeln!(
        std::io::stdout().lock(),
        "启动 {}（{}）：java={} 内存={}MB 参数={} 项",
        instance.name,
        launch::describe(&spec),
        java.label(),
        spec.memory_mb,
        argv.len()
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
    let mut process = GameProcess::spawn(&java.bin(), &argv[1..], sink)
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
            kill_tree_by_pid(pid);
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

/// 按 Ctrl+C 时杀整棵进程树。与 `GameProcess::kill_tree` 同一套逻辑，
/// 但这里只有裸 pid（进程已经移交给等待逻辑），所以单独留一个入口。
fn kill_tree_by_pid(pid: u32) {
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &format!("-{pid}")])
            .status();
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .status();
    }
}

/// 挑 Java：实例指定了路径就优先用它（手册 §6.7「实例可指定 Java 路径覆盖自动匹配」）。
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

    let meta = MetaClient::new(&root);
    let version = meta
        .version(&instance.game_version)
        .await
        .map_err(|err| CliError::Message(err.to_string()))?;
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

fn cmd_mods(_args: &[String]) -> Result<(), CliError> {
    Err(CliError::NotImplemented("mods（M2 落地）"))
}

#[allow(dead_code)]
fn _unused(_: InstallStage, _: &Instance) {}

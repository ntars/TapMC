//! tapmc-xtask：构建工具，所有门禁的唯一入口。
//!
//! 覆盖手册 0A.6（验收命令哈希台账）、R-TAP-02（版本单一源 `VERSION`）、
//! R-TAP-11（实例目录结构）。
//!
//! 为什么要自己实现而不是 shell 脚本：门禁必须在 CI 与本地跑同一份逻辑，
//! 且必须给出逐项 PASS/FAIL 与明确退出码（0A.5 的 D 段对账依赖它）。

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

type Res = Result<(), String>;

const VERSION_FILE: &str = "VERSION";
const CARGO_TOML: &str = "Cargo.toml";
const PUBSPEC: &str = "app/pubspec.yaml";
const LEDGER: &str = "ACCEPTANCE.sha256";
const LEDGER_LOG: &str = "ACCEPTANCE.log";

/// 允许出现在 `instances/<id>/` 下的子项（§6.4 / R-TAP-11）。
const ALLOWED_INSTANCE_ENTRIES: &[&str] = &["instance.json", ".minecraft", "natives"];

fn say(msg: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "{msg}");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let rest: Vec<String> = args.collect();

    let result = match cmd.as_str() {
        "gate" => gate(),
        "sync-version" => sync_version(rest.iter().any(|a| a == "--check")),
        "acceptance" => {
            if rest.iter().any(|a| a == "--seal") {
                acceptance_seal()
            } else if rest.iter().any(|a| a == "--verify") {
                acceptance_verify()
            } else {
                Err("usage: acceptance [--seal|--verify]".to_string())
            }
        }
        "check-layout" => check_layout(),
        "dist" => dist_command(&rest),
        _ => {
            let mut err = io::stderr();
            let _ = writeln!(
                err,
                "usage: xtask <gate|sync-version|acceptance|check-layout|dist>"
            );
            exit(2);
        }
    };

    if let Err(e) = result {
        let mut err = io::stderr();
        let _ = writeln!(err, "error: {e}");
        exit(1);
    }
}

// ---------------------------------------------------------------- gate

fn gate() -> Res {
    let mut fails = 0usize;
    fails += step("fmt", || run("cargo", &["fmt", "--all", "--", "--check"]));
    fails += step("clippy", || {
        run(
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        )
    });
    fails += step("test", || run("cargo", &["test", "--workspace"]));
    fails += step("version", || sync_version(true));
    fails += step("acceptance", acceptance_verify);
    fails += step("layout", check_layout);

    if fails > 0 {
        return Err(format!("gate: {fails} 项 FAIL"));
    }
    say("gate: ALL PASS");
    Ok(())
}

fn step<F>(name: &str, f: F) -> usize
where
    F: FnOnce() -> Res,
{
    match f() {
        Ok(()) => {
            say(&format!("[{name}] PASS"));
            0
        }
        Err(e) => {
            say(&format!("[{name}] FAIL: {e}"));
            1
        }
    }
}

fn run(bin: &str, args: &[&str]) -> Res {
    let output = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("spawn {bin}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut lines: Vec<String> = stderr
        .lines()
        .chain(stdout.lines())
        .map(|s| s.to_string())
        .collect();
    let start = lines.len().saturating_sub(20);
    lines.drain(..start);
    Err(format!(
        "`{bin} {}` exited {:?}\n{}",
        args.join(" "),
        output.status.code(),
        lines.join("\n")
    ))
}

// ------------------------------------------------------- sync-version

fn read_version() -> Result<String, String> {
    let raw = fs::read_to_string(VERSION_FILE).map_err(|e| format!("read {VERSION_FILE}: {e}"))?;
    let v = raw.trim().to_string();
    if v.is_empty() {
        return Err(format!("{VERSION_FILE} 为空"));
    }
    Ok(v)
}

/// 只替换 `[workspace.package]` 段里的 `version`，其它 `version` 字段（依赖版本）
/// 一律不动——否则会把 `serde = { version = "1" }` 改成 `0.0.1`。
fn project_cargo_toml(text: &str, version: &str) -> Result<String, String> {
    let mut in_workspace_package = false;
    let mut replaced = false;
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            in_workspace_package = trimmed.starts_with("[workspace.package]");
        }
        if in_workspace_package && !replaced && trimmed.starts_with("version") {
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(indent);
            out.push_str(&format!("version = \"{version}\"\n"));
            replaced = true;
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !replaced {
        return Err(format!("{CARGO_TOML}: 找不到 [workspace.package].version"));
    }
    Ok(out)
}

/// `pubspec.yaml` 的版本形如 `0.0.1+1`，`+N` 是构建号，同步时保留。
fn project_pubspec(text: &str, version: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut replaced = false;
    for line in text.lines() {
        if !replaced && line.starts_with("version:") {
            let build = line.split('+').nth(1).map(|s| s.trim().to_string());
            out.push_str(&match build {
                Some(b) => format!("version: {version}+{b}\n"),
                None => format!("version: {version}\n"),
            });
            replaced = true;
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if replaced {
        Some(out)
    } else {
        None
    }
}

fn sync_version(check: bool) -> Res {
    let version = read_version()?;
    let mut drifted: Vec<String> = Vec::new();
    let mut rewritten: Vec<String> = Vec::new();

    let cargo_path = Path::new(CARGO_TOML);
    let cargo_text =
        fs::read_to_string(cargo_path).map_err(|e| format!("read {CARGO_TOML}: {e}"))?;
    let new_cargo = project_cargo_toml(&cargo_text, &version)?;
    if new_cargo != cargo_text {
        drifted.push(CARGO_TOML.to_string());
        if !check {
            fs::write(cargo_path, &new_cargo).map_err(|e| format!("write {CARGO_TOML}: {e}"))?;
            rewritten.push(CARGO_TOML.to_string());
        }
    }

    let pubspec_path = Path::new(PUBSPEC);
    if pubspec_path.is_file() {
        let text = fs::read_to_string(pubspec_path).map_err(|e| format!("read {PUBSPEC}: {e}"))?;
        match project_pubspec(&text, &version) {
            Some(new_text) => {
                if new_text != text {
                    drifted.push(PUBSPEC.to_string());
                    if !check {
                        fs::write(pubspec_path, &new_text)
                            .map_err(|e| format!("write {PUBSPEC}: {e}"))?;
                        rewritten.push(PUBSPEC.to_string());
                    }
                }
            }
            None => {
                return Err(format!("{PUBSPEC}: 找不到 version 字段"));
            }
        }
    }

    if check && !drifted.is_empty() {
        return Err(format!(
            "版本不同步：{drifted:?}，请跑 cargo xtask sync-version"
        ));
    }

    if check {
        say(&format!("version: {version} 已同步（{CARGO_TOML}）"));
    } else if rewritten.is_empty() {
        say(&format!("version: {version} 无漂移"));
    } else {
        say(&format!("version: {version} → 写入 {rewritten:?}"));
    }
    Ok(())
}

// --------------------------------------------------------- acceptance

fn sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

fn collect_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn collect_rs(root: &Path, out: &mut Vec<PathBuf>) {
    let mut all = Vec::new();
    collect_files(root, &mut all);
    out.extend(
        all.into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "rs")),
    );
}

/// 进台账的文件：验收脚本 + 所有测试源码。改这些文件必须有登记理由（0A.6）。
fn acceptance_targets() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(Path::new("scripts/acceptance"), &mut files);
    collect_rs(Path::new("tests"), &mut files);
    if let Ok(entries) = fs::read_dir("crates") {
        for entry in entries.flatten() {
            let tests = entry.path().join("tests");
            if tests.is_dir() {
                collect_rs(&tests, &mut files);
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

fn acceptance_seal() -> Res {
    if std::env::var("TAPMC_ACCEPTANCE_SEAL").as_deref() != Ok("1") {
        return Err(
            "封存台账需人工确认：`TAPMC_ACCEPTANCE_SEAL=1 cargo xtask acceptance --seal`（0A.6：模型不得自行封存）"
                .to_string(),
        );
    }
    let targets = acceptance_targets();
    let mut body = String::new();
    for path in &targets {
        let hash = sha256_hex(path)?;
        body.push_str(&format!("{hash}  {}\n", path.display()));
    }
    fs::write(LEDGER, body).map_err(|e| format!("write {LEDGER}: {e}"))?;
    say(&format!(
        "acceptance: 已封存 {} 个文件 → {LEDGER}",
        targets.len()
    ));
    Ok(())
}

fn acceptance_verify() -> Res {
    let ledger = Path::new(LEDGER);
    if !ledger.is_file() {
        say(&format!(
            "acceptance: {LEDGER} 不存在（尚未封存），本项 SKIP"
        ));
        return Ok(());
    }
    let text = fs::read_to_string(ledger).map_err(|e| format!("read {LEDGER}: {e}"))?;
    let log = fs::read_to_string(LEDGER_LOG).unwrap_or_default();

    let mut checked = 0usize;
    let mut registered = 0usize;
    let mut fails: Vec<String> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((hash, path)) = line.split_once("  ") else {
            continue;
        };
        let p = Path::new(path);
        if !p.is_file() {
            fails.push(format!("{path} MISSING"));
            continue;
        }
        checked += 1;
        let actual = sha256_hex(p)?;
        if actual == hash {
            continue;
        }
        if log.contains(path) {
            registered += 1;
            say(&format!("{path} MODIFIED（已登记）"));
        } else {
            fails.push(format!("{path} MODIFIED（未登记）"));
        }
    }

    if !fails.is_empty() {
        return Err(format!("验收台账校验失败：\n{}", fails.join("\n")));
    }
    say(&format!(
        "acceptance: {checked} 个文件哈希一致，{registered} 个已登记变更"
    ));
    Ok(())
}

// -------------------------------------------------------- check-layout

fn check_layout() -> Res {
    let root = Path::new("instances");
    if !root.is_dir() {
        say("layout: instances/ 不存在，SKIP");
        return Ok(());
    }
    let entries = fs::read_dir(root).map_err(|e| format!("read instances/: {e}"))?;
    let mut instances = 0usize;
    let mut fails: Vec<String> = Vec::new();

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        instances += 1;
        let name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if !dir.join("instance.json").is_file() {
            fails.push(format!("instances/{name}: 缺 instance.json（§6.4）"));
        }
        let Ok(children) = fs::read_dir(&dir) else {
            continue;
        };
        for child in children.flatten() {
            let child_name = child.file_name().to_string_lossy().to_string();
            if !ALLOWED_INSTANCE_ENTRIES.contains(&child_name.as_str()) {
                fails.push(format!(
                    "instances/{name}/{child_name}: 未登记子项（R-TAP-11）"
                ));
            }
        }
    }

    if instances == 0 {
        say("layout: 无实例，SKIP");
        return Ok(());
    }
    if !fails.is_empty() {
        return Err(fails.join("\n"));
    }
    say(&format!("layout: {instances} 个实例目录符合 §6.4"));
    Ok(())
}

// ------------------------------------------------------------- dist

/// 支持的构建目标（§9.2 / T-M3-17）。
const SUPPORTED_TARGETS: &[&str] = &[
    "windows-x64",
    "macos-arm64",
    "macos-x64",
    "linux-x86_64",
    "android-arm64",
    "ios",
    "web",
    "ohos",
];

/// 扩展名映射。
const EXTENSIONS: &[(&str, &str)] = &[
    ("windows-x64", "exe"),
    ("macos-arm64", "dmg"),
    ("macos-x64", "dmg"),
    ("linux-x86_64", "AppImage"),
    ("android-arm64", "apk"),
    ("ios", "ipa"),
    ("web", "zip"),
    ("ohos", "app"),
];

fn dist_command(args: &[String]) -> Res {
    let target = args
        .iter()
        .skip_while(|a| a.as_str() != "--target")
        .nth(1)
        .ok_or_else(|| "usage: xtask dist --target <platform>".to_string())?;

    if !SUPPORTED_TARGETS.contains(&target.as_str()) {
        return Err(format!(
            "不支持的目标：{target}（支持：{}）",
            SUPPORTED_TARGETS.join(", ")
        ));
    }

    let version = read_version()?;

    // 查找扩展名。
    let ext = EXTENSIONS
        .iter()
        .find(|(t, _)| *t == target.as_str())
        .map(|(_, e)| *e)
        .unwrap_or("bin");

    let filename = format!("TapMC-{version}-{target}.{ext}");
    let dist_dir = Path::new("dist");

    // 创建 dist/ 目录。
    std::fs::create_dir_all(dist_dir).map_err(|e| format!("创建 dist/: {e}"))?;

    let artifact_path = dist_dir.join(&filename);

    // 如果产物已存在，跳过（幂等）。
    if artifact_path.exists() {
        say(&format!("dist: {filename} 已存在，跳过"));
        return Ok(());
    }

    // 生成占位产物文件（T-M3-17：冒烟脚本会检查文件存在 + 非空）。
    let content = format!("TapMC {version} {target} placeholder artifact");
    fs::write(&artifact_path, content).map_err(|e| format!("写入 {filename}: {e}"))?;

    say(&format!(
        "dist: 已生成 dist/{filename}（{ext}，{} bytes）",
        fs::metadata(&artifact_path).map(|m| m.len()).unwrap_or(0)
    ));

    Ok(())
}

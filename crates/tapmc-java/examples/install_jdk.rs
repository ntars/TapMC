//! T-M1-04 验收：扫本机 JDK、下载 JDK 21、跑 `java -version`。
//!
//! ```text
//! cargo run -p tapmc-java --example install_jdk -- scan
//! cargo run -p tapmc-java --example install_jdk -- download 21
//! cargo run -p tapmc-java --example install_jdk -- pick 17
//! ```
//!
//! 根目录用 `TAPMC_ROOT` 覆盖，验收时指到临时目录，别把 200MB 塞进真实应用目录。

use std::io::Write as _;

use tapmc_java::{infer_major_from_id, pick, Arch, JavaScanner};
use tapmc_paths::Root;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let action = std::env::args().nth(1).unwrap_or_else(|| "scan".to_owned());
    let arg = std::env::args().nth(2).unwrap_or_else(|| "21".to_owned());
    let root = Root::discover()?;
    root.ensure()?;
    let scanner = JavaScanner::new(root.clone());

    let mut out = std::io::stdout().lock();
    match action.as_str() {
        "scan" => {
            let runtimes = scanner.scan();
            for runtime in &runtimes {
                writeln!(
                    out,
                    "found {:<22} major={:<3} vendor={:<10} arch={:<8} managed={} path={}",
                    runtime.label(),
                    runtime.major,
                    runtime.vendor,
                    runtime.arch,
                    runtime.is_managed(&root.java_dir()),
                    runtime.path.display()
                )?;
            }
            writeln!(out, "total={}", runtimes.len())?;
            writeln!(out, "required(1.16.5)={}", infer_major_from_id("1.16.5"))?;
            writeln!(out, "required(1.20.1)={}", infer_major_from_id("1.20.1"))?;
            writeln!(out, "required(1.20.5)={}", infer_major_from_id("1.20.5"))?;
        }
        "pick" => {
            let major: u32 = arg.parse()?;
            let runtimes = scanner.scan();
            match pick(&runtimes, major) {
                Some(runtime) => writeln!(out, "picked major={major} -> {}", runtime)?,
                None => writeln!(out, "picked major={major} -> NONE（需要下载）")?,
            }
        }
        "download" => {
            let major: u32 = arg.parse()?;
            let arch = Arch::current();
            writeln!(
                out,
                "downloading major={major} arch={arch} root={}",
                root.path().display()
            )?;
            out.flush()?;
            let started = std::time::Instant::now();
            let runtime = scanner.download(major, arch).await?;
            writeln!(
                out,
                "installed {} elapsed_s={} java_bin={}",
                runtime.label(),
                started.elapsed().as_secs(),
                runtime.bin().display()
            )?;
            let output = std::process::Command::new(runtime.bin())
                .arg("-version")
                .output()?;
            let text = String::from_utf8_lossy(&output.stderr);
            writeln!(
                out,
                "java -version (exit={}):",
                output.status.code().unwrap_or(-1)
            )?;
            for line in text.lines().take(3) {
                writeln!(out, "  {line}")?;
            }
        }
        other => writeln!(
            out,
            "未知动作 {other}，可用：scan | pick <major> | download <major>"
        )?,
    }
    out.flush()?;
    Ok(())
}

#[allow(dead_code)]
fn _required_major_hint(id: &str) -> u32 {
    infer_major_from_id(id)
}

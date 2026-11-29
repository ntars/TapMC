//! T-M1-02 的现场验证工具：拉一次版本清单，证明缓存生效。
//!
//! ```text
//! cargo run -p tapmc-meta --example fetch_manifest          # 联网：官方 → 镜像
//! cargo run -p tapmc-meta --example fetch_manifest -- offline # 断网：只用缓存
//! ```
//!
//! 第二次运行（无论联网还是断网）都应打印 `cache_hit=true` 且耗时远小于首次。

use std::io::Write as _;
use std::time::Instant;

use tapmc_meta::MetaClient;
use tapmc_paths::Root;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let offline = std::env::args().any(|arg| arg == "offline");
    let root = Root::discover()?;
    root.ensure()?;

    let client = if offline {
        MetaClient::with_sources(&root, Vec::new())
    } else {
        MetaClient::new(&root)
    };

    let cache = client.cache();
    let manifest_path = cache.manifest_path();
    let before_age = cache.age_secs(&manifest_path);
    let before_is_fresh = cache.is_fresh(&manifest_path, tapmc_meta::MANIFEST_TTL_SECS);

    let started = Instant::now();
    let manifest = client.manifest().await?;
    let elapsed = started.elapsed();

    let after_age = cache.age_secs(&manifest_path);
    let hit = before_is_fresh && after_age.is_some();
    // R-TAP-17：门禁扫描裸 stdout 宏，示例也走 writeln。
    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "offline={offline} versions={} latest_release={} latest_snapshot={} elapsed_ms={} cache_hit={hit} age_before={before_age:?}s age_after={after_age:?}s",
        manifest.versions.len(),
        manifest.latest.release,
        manifest.latest.snapshot,
        elapsed.as_millis(),
    )?;
    Ok(())
}

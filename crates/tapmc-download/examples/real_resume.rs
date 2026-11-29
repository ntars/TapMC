//! T-M1-03 现场验证：真下载 1.20.1 的 client.jar，中途 `kill -9`，再跑一次证明续传。
//!
//! ```text
//! cargo build -p tapmc-download --example real_resume
//! ./target/debug/examples/real_resume /tmp/tapmc-resume &
//! sleep 0.4; kill -9 $!          # 故意杀进程
//! ls -l /tmp/tapmc-resume/*.part # 应看到半截 part + 边车
//! ./target/debug/examples/real_resume /tmp/tapmc-resume
//! ```
//!
//! 第二次运行应从 part 的长度继续，输出里的 `part_before` 不为 0。
//! 之所以用真文件而不是本地假服务器：假服务器无法证明“真实 CDN 支持 Range”。

use std::io::Write as _;

use tapmc_download::{DownloadTask, Downloader, Hash};
use tapmc_meta::MetaClient;
use tapmc_paths::Root;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).map_or_else(
        || std::env::temp_dir().join("tapmc-resume"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&dir)?;

    let root = Root::discover()?;
    root.ensure()?;
    let client = MetaClient::new(&root);
    let version = client.version("1.20.1").await?;
    let artifact = version
        .downloads
        .client
        .ok_or("1.20.1 的版本 JSON 里没有 client 下载项")?;

    let dest = dir.join("1.20.1-client.jar");
    let part = tapmc_download::task::append_suffix(&dest, ".part");
    let part_before = tokio::fs::metadata(&part).await.map_or(0, |m| m.len());
    let dest_before = tokio::fs::metadata(&dest).await.map_or(0, |m| m.len());

    let task = DownloadTask::new(artifact.url.clone(), &dest)
        .with_size(artifact.size)
        .with_hash(Hash::sha1(&artifact.sha1)?);

    let started = std::time::Instant::now();
    let downloader = Downloader::with_pool(8)?;
    let written = downloader.fetch(&task).await?;

    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "url={} size={} part_before={part_before} dest_before={dest_before} written={written} elapsed_ms={} resumed={}",
        artifact.url,
        artifact.size,
        started.elapsed().as_millis(),
        part_before > 0
    )?;
    Ok(())
}

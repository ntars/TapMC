//! tapmc-download — 并发下载、续传、校验、镜像降级（T-M1-03）。
//!
//! 只做一件事：把一组 URL 变成一组**校验过的本地文件**。
//! 它不决定“该下什么”，也不碰版本目录结构——那是 `tapmc-install` 的事。

#![forbid(unsafe_code)]

pub mod downloader;
pub mod hash;
pub mod task;

pub use downloader::{
    BatchProgress, BatchReport, DownloadError, Downloader, DEFAULT_MIRROR_SWITCH_AFTER,
    DEFAULT_POOL, MAX_POOL, MIN_ATTEMPTS, MIN_POOL,
};
pub use hash::{Hash, HashAlgo, HashError};
pub use task::DownloadTask;

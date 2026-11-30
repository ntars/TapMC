//! 下载引擎：并发、断点续传、校验、镜像降级（T-M1-03）。
//!
//! 三条行为规定来自 R-TAP-03 / R-TAP-12，写死在代码里而不是配置里：
//!
//! 1. **并发默认 8，范围 1–32**。手册 §15 实测：8 是甜点，32 反而更慢
//!    （Mojang CDN 对小文件会有连接竞争，并发越高重传越多）。
//! 2. **先写 `.part`，校验通过才 rename**。任何时刻 `dest` 要么不存在，
//!    要么是完整文件——游戏不会读到半个 jar。
//! 3. **同一文件最多重下 3 次，仍失败则整个批次停下**。继续下别的文件只是
//!    把“一个文件坏了”变成“一堆文件坏了”，用户还得重来一次。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures::StreamExt as _;
use reqwest::header::RANGE;
use reqwest::StatusCode;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::hash::Hasher;
use crate::task::{DownloadTask, PartMeta};

/// 默认并发。
pub const DEFAULT_POOL: usize = 8;
/// 并发下限。
pub const MIN_POOL: usize = 1;
/// 并发上限。
pub const MAX_POOL: usize = 32;
/// 单文件保底尝试次数。
pub const MIN_ATTEMPTS: u32 = 3;
/// 主源连续失败几次后换镜像。
pub const DEFAULT_MIRROR_SWITCH_AFTER: u32 = 2;
/// 进度回调最小间隔，避免每 8KB 就惊动一次 UI。
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
/// 默认停摆超时：连续这么久一个字节都没收到，就判定连接已死。
///
/// 实测（2026-11-30，maven.fabricmc.net 下 `intermediary-1.20.1.jar`）：
/// 服务器把 573365 字节里的 546769 发完后既不发 FIN 也不发剩余字节，
/// `bytes_stream()` 永远等不到下一个 chunk——没有这个超时，整批下载就卡死，
/// R-TAP-03 的「3 次重试」根本没机会触发。
pub const DEFAULT_STALL_TIMEOUT: Duration = Duration::from_secs(30);
/// 单个文件的重试轮数硬上限（防御「每轮只给几字节」的服务器）。
pub const MAX_TOTAL_ATTEMPTS: u32 = 500;

/// 下载错误。
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// 并发数越界。
    #[error("并发数必须在 {min}..={max}，实际 {actual}")]
    PoolOutOfRange {
        /// 下限。
        min: usize,
        /// 上限。
        max: usize,
        /// 实际传入。
        actual: usize,
    },
    /// 本地读写失败。
    #[error("`{path}` 读写失败：{source}")]
    Io {
        /// 出错路径。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
    /// 网络错误。
    #[error("请求 `{url}` 失败：{source}")]
    Http {
        /// 地址。
        url: String,
        /// 底层错误。
        #[source]
        source: reqwest::Error,
    },
    /// 非 2xx。
    #[error("请求 `{url}` 返回 HTTP {status}")]
    Status {
        /// 地址。
        url: String,
        /// 状态码。
        status: u16,
    },
    /// 大小与元数据不符。
    #[error("`{path}` 大小不符：期望 {expected} 字节，实际 {actual} 字节")]
    SizeMismatch {
        /// 文件。
        path: PathBuf,
        /// 期望。
        expected: u64,
        /// 实际。
        actual: u64,
    },
    /// 摘要不符。
    #[error("`{path}` 校验失败：期望 {expected}，实际 {actual}")]
    HashMismatch {
        /// 文件。
        path: PathBuf,
        /// 期望摘要。
        expected: String,
        /// 实际摘要。
        actual: String,
    },
    /// 连接停摆：超过停摆超时没收到任何字节。
    #[error("`{url}` 停摆：{waited:?} 内没有收到新数据（已收 {received} 字节），按可续传中断处理")]
    Stalled {
        /// 地址。
        url: String,
        /// 等了多久。
        waited: Duration,
        /// 本次已收字节。
        received: u64,
    },
    /// 服务器声明的长度没发满就断了。
    #[error("`{url}` 传输中断：声明 {declared} 字节，实际只收到 {received} 字节")]
    Truncated {
        /// 地址。
        url: String,
        /// 声明长度。
        declared: u64,
        /// 实际收到。
        received: u64,
    },
    /// 尝试次数用尽。
    #[error("`{url}` 连续 {attempts} 次失败，已放弃（最后一次：{last}）")]
    Exhausted {
        /// 主地址。
        url: String,
        /// 尝试次数。
        attempts: u32,
        /// 最后一次错误的简述。
        last: String,
    },
}

/// 批次进度快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchProgress {
    /// 文件总数。
    pub total_files: usize,
    /// 已完成（含跳过）。
    pub done_files: usize,
    /// 其中本来就在的。
    pub skipped_files: usize,
    /// 已知总字节（未知大小的文件不计入）。
    pub total_bytes: u64,
    /// 已下载字节（跨重试累计，只增不减，避免进度条回退）。
    pub downloaded_bytes: u64,
}

impl BatchProgress {
    /// 完成比例；总字节未知时按文件数算；都没有则 `None`（UI 显示不确定态）。
    #[must_use]
    pub fn fraction(&self) -> Option<f64> {
        if self.total_bytes > 0 {
            let ratio = self.downloaded_bytes as f64 / self.total_bytes as f64;
            return Some(ratio.clamp(0.0, 1.0));
        }
        if self.total_files > 0 {
            let ratio = self.done_files as f64 / self.total_files as f64;
            return Some(ratio.clamp(0.0, 1.0));
        }
        None
    }
}

/// 批次结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchReport {
    /// 处理的文件数。
    pub files: usize,
    /// 本来就在、被跳过的文件数。
    pub skipped: usize,
    /// 本次实际写入网络的字节数。
    pub bytes: u64,
    /// 耗时。
    pub elapsed: Duration,
}

/// 下载器。
#[derive(Debug, Clone)]
pub struct Downloader {
    pool: usize,
    http: reqwest::Client,
    attempts: u32,
    mirror_switch_after: u32,
    stall_timeout: Duration,
}

impl Default for Downloader {
    fn default() -> Self {
        Self::new()
    }
}

impl Downloader {
    /// 默认并发 8。
    #[must_use]
    pub fn new() -> Self {
        Self {
            pool: DEFAULT_POOL,
            http: Self::build_http(DEFAULT_POOL),
            attempts: MIN_ATTEMPTS,
            mirror_switch_after: DEFAULT_MIRROR_SWITCH_AFTER,
            stall_timeout: DEFAULT_STALL_TIMEOUT,
        }
    }

    /// 指定并发。
    ///
    /// # Errors
    /// 并发不在 1–32 之间。
    pub fn with_pool(pool: usize) -> Result<Self, DownloadError> {
        if !(MIN_POOL..=MAX_POOL).contains(&pool) {
            return Err(DownloadError::PoolOutOfRange {
                min: MIN_POOL,
                max: MAX_POOL,
                actual: pool,
            });
        }
        Ok(Self {
            pool,
            http: Self::build_http(pool),
            attempts: MIN_ATTEMPTS,
            mirror_switch_after: DEFAULT_MIRROR_SWITCH_AFTER,
            stall_timeout: DEFAULT_STALL_TIMEOUT,
        })
    }

    /// 并发数。
    #[must_use]
    pub fn pool(&self) -> usize {
        self.pool
    }

    /// 调整单文件保底尝试次数（实际预算还会加上镜像数）。
    #[must_use]
    pub fn with_attempts(mut self, attempts: u32) -> Self {
        self.attempts = attempts.max(1);
        self
    }

    /// 调整“主源失败几次后换镜像”。
    #[must_use]
    pub fn with_mirror_switch_after(mut self, after: u32) -> Self {
        self.mirror_switch_after = after;
        self
    }

    /// 调整停摆超时（连续无数据的判定阈值）。
    #[must_use]
    pub fn with_stall_timeout(mut self, timeout: Duration) -> Self {
        self.stall_timeout = timeout.max(Duration::from_millis(1));
        self
    }

    /// 当前停摆超时。
    #[must_use]
    pub fn stall_timeout(&self) -> Duration {
        self.stall_timeout
    }

    fn build_http(pool: usize) -> reqwest::Client {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .pool_max_idle_per_host(pool)
            .user_agent(concat!("TapMC/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default()
    }

    /// 单文件下载（无进度回调）。
    ///
    /// # Errors
    /// 见 [`DownloadError`]。
    pub async fn fetch(&self, task: &DownloadTask) -> Result<u64, DownloadError> {
        let state = Arc::new(SharedState::new(1, task.size.unwrap_or(0), |_| {}));
        self.download_one(task, &state).await?;
        Ok(state.downloaded.load(Ordering::Relaxed))
    }

    /// 批量下载。
    ///
    /// # Errors
    /// 任一文件用尽尝试次数、或本地 I/O 失败。返回时整个批次已停止，
    /// 已完成的文件保留（下次调用会跳过它们）。
    pub async fn fetch_batch<F>(
        &self,
        tasks: Vec<DownloadTask>,
        progress: F,
    ) -> Result<BatchReport, DownloadError>
    where
        F: Fn(BatchProgress) + Send + Sync + 'static,
    {
        let started = Instant::now();
        let total_bytes: u64 = tasks.iter().filter_map(|t| t.size).sum();
        let state = Arc::new(SharedState::new(tasks.len(), total_bytes, progress));

        let mut stream = futures::stream::iter(tasks.iter().map(|task| {
            let state = Arc::clone(&state);
            async move { self.download_one(task, &state).await }
        }))
        .buffer_unordered(self.pool);

        while let Some(result) = stream.next().await {
            result?;
        }

        state.tick(true);
        Ok(BatchReport {
            files: tasks.len(),
            skipped: state.skipped.load(Ordering::Relaxed),
            bytes: state.downloaded.load(Ordering::Relaxed),
            elapsed: started.elapsed(),
        })
    }

    /// 下载并落地一个文件。返回是否命中“本来就在”。
    async fn download_one(
        &self,
        task: &DownloadTask,
        state: &SharedState,
    ) -> Result<bool, DownloadError> {
        if self.already_valid(task).await? {
            state.skipped.fetch_add(1, Ordering::Relaxed);
            state.done.fetch_add(1, Ordering::Relaxed);
            state.tick(true);
            tracing::debug!(dest = %task.dest.display(), "文件已存在且校验通过，跳过");
            return Ok(true);
        }

        // 「失败次数」的判定标准是**没有进展**，而不是「连不上」：
        // 停摆中断时 part 还在、下一次 Range 从断点续，只要这轮多收到字节就不算白费。
        // 实测（2026-11-30，maven.minecraftforge.net 的 forge installer）：
        // 每轮稳定推进约 136 KB 就停摆，按「3 次即放弃」永远下不完 2.5 MB，
        // 按「无进展才计数」则 19 轮左右自然走完。
        let budget = self.attempts.max(MIN_ATTEMPTS) + task.mirrors.len() as u32;
        let mut last_error: Option<DownloadError> = None;
        let mut stall_rounds = 0_u32;
        let mut attempt = 0_u32;
        let mut last_len = self.resume_offset(task).await?;

        loop {
            if stall_rounds >= budget {
                break;
            }
            attempt += 1;
            // 硬上限：每轮至少推进 1 字节，理论上受文件大小约束；这里再兜一层，
            // 防止服务器每轮只给几个字节把重试变成无限循环。
            if attempt > MAX_TOTAL_ATTEMPTS {
                break;
            }
            let offset = self.resume_offset(task).await?;
            let url = self.pick_url(task, attempt).to_owned();
            if attempt > 1 {
                tracing::warn!(
                    dest = %task.dest.display(),
                    attempt,
                    url = %url,
                    offset,
                    stall_rounds,
                    "下载重试"
                );
            }
            match self.transfer(task, &url, offset, state).await {
                Ok(()) => {
                    state.done.fetch_add(1, Ordering::Relaxed);
                    state.tick(true);
                    return Ok(false);
                }
                Err(err) => {
                    tracing::warn!(url = %url, attempt, error = %err, "本次尝试失败");
                    last_error = Some(err);
                    let progress = self.resume_offset(task).await?.max(offset);
                    if progress > last_len {
                        tracing::debug!(progress, "本轮有进展，失败计数归零");
                        last_len = progress;
                        stall_rounds = 0;
                    } else {
                        stall_rounds += 1;
                    }
                }
            }
        }

        Err(DownloadError::Exhausted {
            url: task.url.clone(),
            attempts: attempt,
            last: last_error.map_or_else(|| "未知".to_owned(), |e| e.to_string()),
        })
    }

    /// `dest` 是否已经是完整文件。
    async fn already_valid(&self, task: &DownloadTask) -> Result<bool, DownloadError> {
        let meta = match tokio::fs::metadata(&task.dest).await {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(source) => {
                return Err(DownloadError::Io {
                    path: task.dest.clone(),
                    source,
                });
            }
        };
        if !meta.is_file() {
            return Ok(false);
        }
        if let Some(size) = task.size {
            if meta.len() != size {
                return Ok(false);
            }
        }
        if let Some(hash) = &task.hash {
            return hash
                .verify_file(&task.dest)
                .await
                .map_err(|source| DownloadError::Io {
                    path: task.dest.clone(),
                    source,
                });
        }
        Ok(true)
    }

    /// 可续传的偏移量。part 归属无法确认时丢弃它。
    async fn resume_offset(&self, task: &DownloadTask) -> Result<u64, DownloadError> {
        let part = task.part_path();
        let len = match tokio::fs::metadata(&part).await {
            Ok(meta) if meta.is_file() => meta.len(),
            _ => return Ok(0),
        };
        if len == 0 {
            return Ok(0);
        }
        let meta: Option<PartMeta> = tokio::fs::read(task.sidecar_path())
            .await
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok());
        let expected_hash = task.hash.as_ref().map(ToString::to_string);
        let owned = meta.is_some_and(|m| {
            // 按“大小 + 摘要”认领，而不是按 URL：主源断了换镜像续传时 URL 必然不同，
            // 但字节是同一个文件，靠摘要证明归属。
            m.expected_size == task.size
                && m.expected_hash == expected_hash
                && m.expected_size.map_or(true, |size| len <= size)
        });
        if owned {
            tracing::debug!(part = %part.display(), len, "续传已有 part");
            Ok(len)
        } else {
            tracing::debug!(part = %part.display(), "part 归属不明，丢弃重下");
            let _ = tokio::fs::remove_file(&part).await;
            let _ = tokio::fs::remove_file(task.sidecar_path()).await;
            Ok(0)
        }
    }

    /// 第 `attempt` 次尝试用哪个地址。
    fn pick_url<'a>(&self, task: &'a DownloadTask, attempt: u32) -> &'a str {
        if attempt <= self.mirror_switch_after || task.mirrors.is_empty() {
            return &task.url;
        }
        let index = ((attempt - self.mirror_switch_after - 1) as usize) % task.mirrors.len();
        &task.mirrors[index]
    }

    /// 真正搬字节：可选 Range 续传 → 写 part → 校验 → rename。
    async fn transfer(
        &self,
        task: &DownloadTask,
        url: &str,
        offset: u64,
        state: &SharedState,
    ) -> Result<(), DownloadError> {
        let part = task.part_path();
        let mut request = self.http.get(url);
        if offset > 0 {
            request = request.header(RANGE, format!("bytes={offset}-"));
        }
        let response = request.send().await.map_err(|source| DownloadError::Http {
            url: url.to_owned(),
            source,
        })?;
        let status = response.status();
        if status != StatusCode::OK && status != StatusCode::PARTIAL_CONTENT {
            return Err(DownloadError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }

        // 服务器声明的本次响应长度（续传时是剩余字节数），用于发现「发一半就断」。
        let declared = response.content_length();
        let append = offset > 0 && status == StatusCode::PARTIAL_CONTENT;
        if offset > 0 && !append {
            tracing::warn!(url, "服务器忽略 Range，从头下载");
        }

        if let Some(parent) = part.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| DownloadError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }
        let mut file = if append {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .await
                .map_err(|source| DownloadError::Io {
                    path: part.clone(),
                    source,
                })?
        } else {
            tokio::fs::File::create(&part)
                .await
                .map_err(|source| DownloadError::Io {
                    path: part.clone(),
                    source,
                })?
        };

        if !append {
            self.write_sidecar(task).await?;
        }

        let mut hasher = task.hash.as_ref().map(|hash| Hasher::new(hash.algo()));
        if append {
            if let Some(inner) = hasher.as_mut() {
                feed_hasher(inner, &part, offset).await?;
            }
        }

        let mut stream = response.bytes_stream();
        let mut received: u64 = 0;
        loop {
            let next = match tokio::time::timeout(self.stall_timeout, stream.next()).await {
                Ok(next) => next,
                Err(_elapsed) => {
                    // 停摆：part 留着，下一次尝试用 Range 从断点续。
                    file.flush().await.ok();
                    return Err(DownloadError::Stalled {
                        url: url.to_owned(),
                        waited: self.stall_timeout,
                        received,
                    });
                }
            };
            let Some(chunk) = next else {
                break;
            };
            let chunk = chunk.map_err(|source| DownloadError::Http {
                url: url.to_owned(),
                source,
            })?;
            received += chunk.len() as u64;
            if let Some(inner) = hasher.as_mut() {
                inner.update(&chunk);
            }
            file.write_all(&chunk)
                .await
                .map_err(|source| DownloadError::Io {
                    path: part.clone(),
                    source,
                })?;
            state
                .downloaded
                .fetch_add(chunk.len() as u64, Ordering::Relaxed);
            state.tick(false);
        }
        file.flush().await.map_err(|source| DownloadError::Io {
            path: part.clone(),
            source,
        })?;
        drop(file);

        let actual_len = tokio::fs::metadata(&part)
            .await
            .map_err(|source| DownloadError::Io {
                path: part.clone(),
                source,
            })?
            .len();

        // 没有 SHA1/大小元数据的下载（Fabric maven、profile JSON 等）只能靠声明长度兜底：
        // 声明 N 字节却只收到 N-k 字节，等于拿到半个 jar，绝对不能用。
        if task.size.is_none() {
            if let Some(declared) = declared {
                if received < declared {
                    return Err(DownloadError::Truncated {
                        url: url.to_owned(),
                        declared,
                        received,
                    });
                }
            }
        }

        if let Some(expected) = task.size {
            if actual_len != expected {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(DownloadError::SizeMismatch {
                    path: part,
                    expected,
                    actual: actual_len,
                });
            }
        }

        if let (Some(hash), Some(inner)) = (&task.hash, hasher) {
            let actual = inner.finish();
            if actual != hash.hex() {
                let _ = tokio::fs::remove_file(&part).await;
                let _ = tokio::fs::remove_file(task.sidecar_path()).await;
                return Err(DownloadError::HashMismatch {
                    path: part,
                    expected: hash.to_string(),
                    actual,
                });
            }
        }

        tokio::fs::rename(&part, &task.dest)
            .await
            .map_err(|source| DownloadError::Io {
                path: task.dest.clone(),
                source,
            })?;
        let _ = tokio::fs::remove_file(task.sidecar_path()).await;
        Ok(())
    }

    async fn write_sidecar(&self, task: &DownloadTask) -> Result<(), DownloadError> {
        let sidecar = task.sidecar_path();
        let meta = PartMeta {
            url: task.url.clone(),
            expected_size: task.size,
            expected_hash: task.hash.as_ref().map(ToString::to_string),
            created_unix: now_unix(),
        };
        if let Some(parent) = sidecar.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| DownloadError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }
        let raw = serde_json::to_vec(&meta).map_err(|source| DownloadError::Io {
            path: sidecar.clone(),
            source: std::io::Error::other(source),
        })?;
        tokio::fs::write(&sidecar, raw)
            .await
            .map_err(|source| DownloadError::Io {
                path: sidecar,
                source,
            })
    }
}

/// 把已存在的 part 内容喂给摘要器（续传时不能只算新字节）。
async fn feed_hasher(hasher: &mut Hasher, part: &Path, upto: u64) -> Result<(), DownloadError> {
    let mut file = tokio::fs::File::open(part)
        .await
        .map_err(|source| DownloadError::Io {
            path: part.to_path_buf(),
            source,
        })?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut consumed = 0u64;
    while consumed < upto {
        let read = file
            .read(&mut buf)
            .await
            .map_err(|source| DownloadError::Io {
                path: part.to_path_buf(),
                source,
            })?;
        if read == 0 {
            break;
        }
        let take = usize::try_from(upto - consumed)
            .unwrap_or(usize::MAX)
            .min(read);
        hasher.update(&buf[..take]);
        consumed += take as u64;
    }
    Ok(())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 批次共享状态。
struct SharedState {
    total_files: usize,
    done: AtomicUsize,
    skipped: AtomicUsize,
    total_bytes: AtomicU64,
    downloaded: AtomicU64,
    emit: Box<dyn Fn(BatchProgress) + Send + Sync>,
    last_emit: Mutex<Instant>,
}

impl SharedState {
    fn new<F>(total_files: usize, total_bytes: u64, emit: F) -> Self
    where
        F: Fn(BatchProgress) + Send + Sync + 'static,
    {
        Self {
            total_files,
            done: AtomicUsize::new(0),
            skipped: AtomicUsize::new(0),
            total_bytes: AtomicU64::new(total_bytes),
            downloaded: AtomicU64::new(0),
            emit: Box::new(emit),
            last_emit: Mutex::new(Instant::now() - EMIT_INTERVAL),
        }
    }

    fn snapshot(&self) -> BatchProgress {
        BatchProgress {
            total_files: self.total_files,
            done_files: self.done.load(Ordering::Relaxed),
            skipped_files: self.skipped.load(Ordering::Relaxed),
            total_bytes: self.total_bytes.load(Ordering::Relaxed),
            downloaded_bytes: self.downloaded.load(Ordering::Relaxed),
        }
    }

    /// 进度节流：`force` 用于文件完成这种必须立刻可见的时刻。
    fn tick(&self, force: bool) {
        let mut last = match self.last_emit.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !force && last.elapsed() < EMIT_INTERVAL {
            return;
        }
        *last = Instant::now();
        drop(last);
        (self.emit)(self.snapshot());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_is_validated() {
        assert!(Downloader::with_pool(0).is_err());
        assert!(Downloader::with_pool(33).is_err());
        assert_eq!(Downloader::with_pool(8).expect("合法").pool(), 8);
        assert_eq!(Downloader::new().pool(), DEFAULT_POOL);
    }

    #[test]
    fn progress_fraction_falls_back_to_file_count() {
        let bytes = BatchProgress {
            total_files: 4,
            done_files: 2,
            skipped_files: 0,
            total_bytes: 1000,
            downloaded_bytes: 500,
        };
        assert_eq!(bytes.fraction(), Some(0.5));
        let files = BatchProgress {
            total_bytes: 0,
            ..bytes
        };
        assert_eq!(files.fraction(), Some(0.5));
        let unknown = BatchProgress {
            total_files: 0,
            done_files: 0,
            skipped_files: 0,
            total_bytes: 0,
            downloaded_bytes: 0,
        };
        assert_eq!(unknown.fraction(), None, "未知时返回 None 而不是 0%");
    }

    #[test]
    fn mirror_switch_respects_attempt_budget() {
        let downloader = Downloader::new().with_mirror_switch_after(2);
        let task = DownloadTask::new("https://primary/x", "/tmp/x")
            .with_mirrors(vec!["https://m1/x".into(), "https://m2/x".into()]);
        assert_eq!(downloader.pick_url(&task, 1), "https://primary/x");
        assert_eq!(downloader.pick_url(&task, 2), "https://primary/x");
        assert_eq!(downloader.pick_url(&task, 3), "https://m1/x");
        assert_eq!(downloader.pick_url(&task, 4), "https://m2/x");
        assert_eq!(
            downloader.pick_url(&task, 5),
            "https://m1/x",
            "镜像用完应回绕，不能越界 panic"
        );
    }
}

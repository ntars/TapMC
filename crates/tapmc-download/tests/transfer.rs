//! 真下载测试：本地起一个极简 HTTP/1.1 服务器，验证续传、校验、镜像降级。
//!
//! 不 mock 传输层——mock 能证明代码“按我以为的方式调用”，
//! 起真服务器才能证明“字节真的落到了盘上、Range 真的发出去了”。
//! 服务器只有 200/206/404/500 四种响应，够用且没有依赖。

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tapmc_download::{DownloadError, DownloadTask, Downloader, Hash};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// 一条路由的行为。
#[derive(Clone)]
struct Route {
    body: Vec<u8>,
    honor_range: bool,
    status: u16,
    /// 无 Range 的首次请求：发完这个比例的字节就先晾着（模拟「发了大半就没下文」）。
    stall_after: Option<f32>,
    /// 只发这个比例的字节然后关连接，但 Content-Length 仍声明全长（模拟截断）。
    truncate_after: Option<f32>,
    /// 还要停摆几次（每次停摆后减一，减到 0 就正常发完）。
    stall_times: Option<Arc<AtomicUsize>>,
}

impl Route {
    fn ok(body: &[u8]) -> Self {
        Self {
            body: body.to_vec(),
            honor_range: true,
            status: 200,
            stall_after: None,
            truncate_after: None,
            stall_times: None,
        }
    }

    fn without_range(body: &[u8]) -> Self {
        Self {
            body: body.to_vec(),
            honor_range: false,
            status: 200,
            stall_after: None,
            truncate_after: None,
            stall_times: None,
        }
    }

    fn failing(status: u16) -> Self {
        Self {
            body: Vec::new(),
            honor_range: false,
            status,
            stall_after: None,
            truncate_after: None,
            stall_times: None,
        }
    }

    /// 首次（无 Range）请求发 `ratio` 比例的字节后不关闭也不继续——连接停摆。
    fn stalling(body: &[u8], ratio: f32) -> Self {
        Self {
            stall_after: Some(ratio),
            ..Self::ok(body)
        }
    }

    /// 前 `times` 次请求都停摆，之后正常发完（模拟「每轮推进一点就断」）。
    fn stalling_times(body: &[u8], ratio: f32, times: usize) -> Self {
        Self {
            stall_after: Some(ratio),
            stall_times: Some(Arc::new(AtomicUsize::new(times))),
            ..Self::ok(body)
        }
    }

    /// 只发 `ratio` 比例的字节就关连接，但 Content-Length 声明全长。
    fn truncating(body: &[u8], ratio: f32) -> Self {
        Self {
            truncate_after: Some(ratio),
            honor_range: false,
            ..Self::ok(body)
        }
    }
}

/// 一次请求记录。
#[derive(Debug, Clone)]
struct Hit {
    path: String,
    range: Option<String>,
}

struct TestServer {
    addr: SocketAddr,
    hits: Arc<Mutex<Vec<Hit>>>,
    handle: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn start(routes: HashMap<String, Route>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("绑定端口");
        let addr = listener.local_addr().expect("取地址");
        let hits = Arc::new(Mutex::new(Vec::new()));
        let routes = Arc::new(routes);
        let hits_for_task = Arc::clone(&hits);

        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let routes = Arc::clone(&routes);
                let hits = Arc::clone(&hits_for_task);
                tokio::spawn(async move {
                    let mut raw = Vec::new();
                    let mut chunk = [0u8; 2048];
                    loop {
                        match socket.read(&mut chunk).await {
                            Ok(0) => break,
                            Ok(n) => {
                                raw.extend_from_slice(&chunk[..n]);
                                if raw.windows(4).any(|w| w == b"\r\n\r\n") {
                                    break;
                                }
                            }
                            Err(_) => return,
                        }
                    }
                    let text = String::from_utf8_lossy(&raw);
                    let mut lines = text.lines();
                    let request_line = lines.next().unwrap_or_default();
                    let path = request_line
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("/")
                        .to_owned();
                    let range = lines.find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower.strip_prefix("range: ").map(|v| v.trim().to_owned())
                    });
                    hits.lock()
                        .map(|mut guard| {
                            guard.push(Hit {
                                path: path.clone(),
                                range: range.clone(),
                            });
                        })
                        .ok();

                    let route = routes.get(&path).cloned().unwrap_or(Route::failing(404));
                    let _ = respond(&mut socket, &route, range.as_deref()).await;
                });
            }
        });

        Self { addr, hits, handle }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn hits(&self) -> Vec<Hit> {
        self.hits.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn count(&self) -> usize {
        self.hits().len()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

async fn respond(
    socket: &mut tokio::net::TcpStream,
    route: &Route,
    range: Option<&str>,
) -> std::io::Result<()> {
    if route.status != 200 {
        let head = format!(
            "HTTP/1.1 {} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            route.status
        );
        socket.write_all(head.as_bytes()).await?;
        return socket.flush().await;
    }

    let total = route.body.len();

    if let Some(ratio) = route.truncate_after {
        let keep = ((total as f32 * ratio) as usize).min(total);
        let head =
            format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n");
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(&route.body[..keep]).await?;
        return socket.flush().await;
    }

    // `stall_after` 单独使用时只拦第一次整文件请求（续传请求要能成功，否则没法收敛）；
    // 带 `stall_times` 时任何请求都可能停摆——这才是「每轮推进一点就断」的真实形状。
    let stall_applies = match (&route.stall_after, &route.stall_times) {
        (Some(_), Some(_)) => true,
        (Some(_), None) => range.is_none(),
        (None, _) => false,
    };
    if let (true, Some(ratio)) = (stall_applies, route.stall_after) {
        // `stall_times` 允许「只停摆前 N 次」，用来验证「有进展就不算失败」。
        let stall_now = match &route.stall_times {
            None => true,
            Some(counter) => {
                let remaining = counter.load(Ordering::Relaxed);
                if remaining == 0 {
                    false
                } else {
                    counter.store(remaining - 1, Ordering::Relaxed);
                    true
                }
            }
        };
        if !stall_now {
            return respond_plain(socket, route, range).await;
        }
        // 停摆也必须按 Range 语义回 206：否则客户端会以为服务器不支持续传，
        // 把已有 part 截断重来，这里就永远测不出「有进展」。
        let start = match (route.honor_range, range) {
            (true, Some(spec)) => spec
                .strip_prefix("bytes=")
                .and_then(|v| v.split('-').next())
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0)
                .min(total),
            _ => 0,
        };
        let remaining = total - start;
        let keep = ((remaining as f32 * ratio) as usize).min(remaining);
        let head = if start > 0 {
            format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {remaining}\r\nContent-Range: bytes {start}-{}/{total}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                total.saturating_sub(1)
            )
        } else {
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
            )
        };
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(&route.body[start..start + keep]).await?;
        socket.flush().await?;
        // 不关连接、不发剩余字节：真实世界里 maven.fabricmc.net 就是这么挂的。
        tokio::time::sleep(Duration::from_secs(30)).await;
        return Ok(());
    }

    if let (true, Some(spec)) = (route.honor_range, range) {
        // 只支持 `bytes=<start>-` 这一种形式：够覆盖续传。
        if let Some(start) = spec
            .strip_prefix("bytes=")
            .and_then(|v| v.split('-').next())
            .and_then(|v| v.parse::<usize>().ok())
        {
            let start = start.min(total);
            let slice = &route.body[start..];
            let head = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                slice.len(),
                start,
                total.saturating_sub(1),
                total
            );
            socket.write_all(head.as_bytes()).await?;
            socket.write_all(slice).await?;
            return socket.flush().await;
        }
    }

    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&route.body).await?;
    socket.flush().await
}

/// 正常发完（`stall_times` 用完之后走这里）。
async fn respond_plain(
    socket: &mut tokio::net::TcpStream,
    route: &Route,
    range: Option<&str>,
) -> std::io::Result<()> {
    let total = route.body.len();
    if let (true, Some(spec)) = (route.honor_range, range) {
        if let Some(start) = spec
            .strip_prefix("bytes=")
            .and_then(|v| v.split('-').next())
            .and_then(|v| v.parse::<usize>().ok())
        {
            let start = start.min(total);
            let slice = &route.body[start..];
            let head = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                slice.len(),
                start,
                total.saturating_sub(1),
                total
            );
            socket.write_all(head.as_bytes()).await?;
            socket.write_all(slice).await?;
            return socket.flush().await;
        }
    }
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&route.body).await?;
    socket.flush().await
}

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("tapmc-dl-test-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("建临时目录");
    dir
}

fn payload() -> Vec<u8> {
    // 故意做成“不像文本”的字节，避免任何文本处理假象。
    (0..8192u32).map(|i| (i % 251) as u8).collect()
}

#[tokio::test]
async fn downloads_and_verifies_then_leaves_no_part_files() {
    let dir = temp_dir("basic");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/a.jar".to_owned(), Route::ok(&body));
    let server = TestServer::start(routes).await;

    let downloader = Downloader::with_pool(4).expect("并发合法");
    let dest = dir.join("a.jar");
    let task = DownloadTask::new(server.url("/a.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));

    let written = downloader.fetch(&task).await.expect("下载成功");
    assert_eq!(written as usize, body.len());
    assert_eq!(std::fs::read(&dest).expect("读回"), body);
    assert!(!dest.with_extension("jar.part").exists());
    assert!(!dir.join("a.jar.part").exists(), "part 必须被 rename 走");
    assert!(!dir.join("a.jar.part.json").exists(), "边车必须清理");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn resumes_from_existing_part_with_range_header() {
    let dir = temp_dir("resume");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/b.jar".to_owned(), Route::ok(&body));
    let server = TestServer::start(routes).await;

    // 预置前 3000 字节的 part + 边车，模拟“上次下到一半被杀”。
    let dest = dir.join("b.jar");
    let split = 3000;
    std::fs::write(dir.join("b.jar.part"), &body[..split]).expect("写 part");
    let sidecar = serde_json::json!({
        "url": "http://127.0.0.1:1/whatever",
        "expected_size": body.len(),
        "expected_hash": format!("sha1:{}", sha1_hex(&body)),
        "created_unix": 0
    });
    std::fs::write(
        dir.join("b.jar.part.json"),
        serde_json::to_vec(&sidecar).expect("序列化"),
    )
    .expect("写边车");

    let downloader = Downloader::new();
    let task = DownloadTask::new(server.url("/b.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));
    downloader.fetch(&task).await.expect("续传成功");

    assert_eq!(std::fs::read(&dest).expect("读回"), body);
    let hits = server.hits();
    assert_eq!(hits.len(), 1, "只该发一次请求");
    assert_eq!(
        hits[0].range.as_deref(),
        Some(format!("bytes={split}-").as_str()),
        "必须带 Range 从断点续"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn server_without_range_support_restarts_from_zero() {
    let dir = temp_dir("norange");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/c.jar".to_owned(), Route::without_range(&body));
    let server = TestServer::start(routes).await;

    let dest = dir.join("c.jar");
    std::fs::write(dir.join("c.jar.part"), &body[..1000]).expect("写 part");
    std::fs::write(
        dir.join("c.jar.part.json"),
        serde_json::to_vec(&serde_json::json!({
            "url": "x",
            "expected_size": body.len(),
            "expected_hash": format!("sha1:{}", sha1_hex(&body)),
            "created_unix": 0
        }))
        .expect("序列化"),
    )
    .expect("写边车");

    let task = DownloadTask::new(server.url("/c.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));
    Downloader::new().fetch(&task).await.expect("下载成功");

    assert_eq!(
        std::fs::read(&dest).expect("读回"),
        body,
        "服务器忽略 Range 时必须从头重写，不能拼接出 1000 字节的重复前缀"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn hash_mismatch_exhausts_retries_and_leaves_no_dest() {
    let dir = temp_dir("badhash");
    let body = payload();
    let mut wrong = body.clone();
    wrong[0] ^= 0xff;
    let mut routes = HashMap::new();
    routes.insert("/d.jar".to_owned(), Route::ok(&wrong));
    let server = TestServer::start(routes).await;

    let dest = dir.join("d.jar");
    let task = DownloadTask::new(server.url("/d.jar"), &dest)
        .with_size(wrong.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));
    let err = Downloader::new()
        .with_attempts(3)
        .fetch(&task)
        .await
        .expect_err("内容错误必须失败");

    assert!(
        matches!(err, DownloadError::Exhausted { attempts: 3, .. }),
        "应为用尽 3 次尝试，实际 {err}"
    );
    assert!(!dest.exists(), "校验不过的文件不能以正式名字出现");
    assert_eq!(server.count(), 3, "重下次数必须等于尝试次数");
    assert!(!dir.join("d.jar.part").exists(), "失败后 part 也要清掉");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn primary_failure_falls_back_to_mirror() {
    let dir = temp_dir("mirror");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/primary.jar".to_owned(), Route::failing(500));
    routes.insert("/mirror.jar".to_owned(), Route::ok(&body));
    let server = TestServer::start(routes).await;

    let dest = dir.join("e.jar");
    let task = DownloadTask::new(server.url("/primary.jar"), &dest)
        .with_mirrors(vec![server.url("/mirror.jar")])
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));

    Downloader::new()
        .with_mirror_switch_after(2)
        .with_attempts(3)
        .fetch(&task)
        .await
        .expect("镜像应救回来");
    assert_eq!(std::fs::read(&dest).expect("读回"), body);

    let hits = server.hits();
    assert_eq!(hits.len(), 3, "主源 2 次 + 镜像 1 次");
    assert_eq!(hits[0].path, "/primary.jar");
    assert_eq!(hits[1].path, "/primary.jar");
    assert_eq!(hits[2].path, "/mirror.jar", "第 3 次必须换镜像");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn existing_valid_file_is_skipped_without_network() {
    let dir = temp_dir("skip");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/f.jar".to_owned(), Route::ok(&body));
    let server = TestServer::start(routes).await;

    let dest = dir.join("f.jar");
    std::fs::write(&dest, &body).expect("预置文件");
    let task = DownloadTask::new(server.url("/f.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));

    let written = Downloader::new().fetch(&task).await.expect("跳过");
    assert_eq!(written, 0);
    assert_eq!(server.count(), 0, "已存在且校验通过时不该发请求");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn batch_reports_progress_and_counts_skips() {
    let dir = temp_dir("batch");
    let a = payload();
    let mut b = payload();
    b.reverse();
    let mut routes = HashMap::new();
    routes.insert("/a.jar".to_owned(), Route::ok(&a));
    routes.insert("/b.jar".to_owned(), Route::ok(&b));
    let server = TestServer::start(routes).await;

    let dest_a = dir.join("a.jar");
    let dest_b = dir.join("b.jar");
    std::fs::write(&dest_a, &a).expect("预置 a");

    let tasks = vec![
        DownloadTask::new(server.url("/a.jar"), &dest_a)
            .with_size(a.len() as u64)
            .with_hash(Hash::sha1(sha1_hex(&a)).expect("摘要")),
        DownloadTask::new(server.url("/b.jar"), &dest_b)
            .with_size(b.len() as u64)
            .with_hash(Hash::sha1(sha1_hex(&b)).expect("摘要")),
    ];

    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_for_cb = Arc::clone(&seen);
    let report = Downloader::with_pool(2)
        .expect("合法")
        .fetch_batch(tasks, move |progress| {
            seen_for_cb.lock().map(|mut g| g.push(progress)).ok();
        })
        .await
        .expect("批次成功");

    assert_eq!(report.files, 2);
    assert_eq!(report.skipped, 1);
    assert_eq!(report.bytes as usize, b.len());
    assert_eq!(std::fs::read(&dest_b).expect("读回"), b);

    let snapshots = seen.lock().map(|g| g.clone()).unwrap_or_default();
    assert!(!snapshots.is_empty(), "进度回调至少要触发一次");
    let last = snapshots.last().expect("有快照");
    assert_eq!(last.total_files, 2);
    assert_eq!(last.done_files, 2, "结束时必须两份都算完成");
    assert_eq!(
        last.downloaded_bytes as usize,
        b.len(),
        "跳过的文件不计入下载字节"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn server_error_without_mirror_surfaces_status() {
    let dir = temp_dir("status");
    let mut routes = HashMap::new();
    routes.insert("/g.jar".to_owned(), Route::failing(500));
    let server = TestServer::start(routes).await;

    let dest = dir.join("g.jar");
    let task = DownloadTask::new(server.url("/g.jar"), &dest);
    let err = Downloader::new()
        .with_attempts(1)
        .fetch(&task)
        .await
        .expect_err("必须失败");
    assert!(
        matches!(err, DownloadError::Exhausted { .. }),
        "应聚合为 Exhausted，实际 {err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn slow_server_does_not_hang_forever() {
    // 只验证一次正常下载的耗时上限，避免将来把 connect_timeout 调成“无限”。
    let dir = temp_dir("timing");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/h.jar".to_owned(), Route::ok(&body));
    let server = TestServer::start(routes).await;

    let dest = dir.join("h.jar");
    let task = DownloadTask::new(server.url("/h.jar"), &dest).with_size(body.len() as u64);
    let started = std::time::Instant::now();
    Downloader::new().fetch(&task).await.expect("下载");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "本地下载 8KB 不该超过 10 秒"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn sha1_hex(data: &[u8]) -> String {
    use sha1::Digest as _;
    let mut hasher = sha1::Sha1::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// 复现 2026-11-30 的真实故障：服务器发完大半字节后既不继续也不关连接。
///
/// 没有停摆超时，`bytes_stream()` 会永远等下去，整批下载卡死；
/// 有超时则判定为可续传中断，下一次尝试带 Range 把剩下的补齐。
#[tokio::test]
async fn stalled_connection_times_out_and_resumes_with_range() {
    let dir = temp_dir("stall");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/stall.jar".to_owned(), Route::stalling(&body, 0.6));
    let server = TestServer::start(routes).await;

    let downloader = Downloader::new()
        .with_attempts(3)
        .with_stall_timeout(Duration::from_millis(150));
    let dest = dir.join("stall.jar");
    let task = DownloadTask::new(server.url("/stall.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));

    let started = std::time::Instant::now();
    downloader.fetch(&task).await.expect("停摆后应续传成功");
    assert_eq!(std::fs::read(&dest).expect("读回"), body);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "必须在停摆超时后立刻重试，而不是等服务器自己断"
    );

    let hits = server.hits();
    assert_eq!(hits.len(), 2, "第一次停摆 + 第二次续传，共两次请求");
    assert!(hits[0].range.is_none(), "第一次是整文件请求");
    let expected = format!("bytes={}-", (body.len() as f32 * 0.6) as usize);
    assert_eq!(
        hits[1].range.as_deref(),
        Some(expected.as_str()),
        "第二次必须从停摆处续"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// 声明全长却只发一半就断开：没有大小/摘要元数据时靠 Content-Length 兜底，
/// 半个 jar 绝不能被 rename 成正式文件。
#[tokio::test]
async fn truncated_body_without_metadata_is_rejected() {
    let dir = temp_dir("truncate");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert("/cut.jar".to_owned(), Route::truncating(&body, 0.5));
    let server = TestServer::start(routes).await;

    let downloader = Downloader::new().with_attempts(1);
    let dest = dir.join("cut.jar");
    // 故意不带 size / hash：Fabric maven 的 jar 就是这种「三无」下载。
    let task = DownloadTask::new(server.url("/cut.jar"), &dest);

    let error = downloader.fetch(&task).await.expect_err("截断必须报错");
    let text = error.to_string();
    assert!(
        text.contains("传输中断") || text.contains("连续"),
        "错误信息要能让人看出是截断：{text}"
    );
    assert!(!dest.exists(), "半个文件不能出现在 dest");

    let _ = std::fs::remove_dir_all(&dir);
}

/// 「每轮都推进一点、但每轮都会断」的服务器：按「连败 3 次即放弃」永远下不完，
/// 按「无进展才计数」才能走完。forge installer 在真实网络里就是这种表现。
#[tokio::test]
async fn progress_makes_retry_budget_reset() {
    let dir = temp_dir("progress");
    let body = payload();
    let mut routes = HashMap::new();
    routes.insert(
        "/flaky.jar".to_owned(),
        Route::stalling_times(&body, 0.3, 4),
    );
    let server = TestServer::start(routes).await;

    // 只给 1 次「无进展」容忍度：若按连败计数，第二轮就该放弃。
    let downloader = Downloader::new()
        .with_attempts(1)
        .with_stall_timeout(Duration::from_millis(120));
    let dest = dir.join("flaky.jar");
    let task = DownloadTask::new(server.url("/flaky.jar"), &dest)
        .with_size(body.len() as u64)
        .with_hash(Hash::sha1(sha1_hex(&body)).expect("摘要"));

    downloader.fetch(&task).await.expect("有进展就该继续重试");
    assert_eq!(std::fs::read(&dest).expect("读回"), body);
    assert!(server.count() >= 5, "4 次停摆 + 1 次成功");

    let _ = std::fs::remove_dir_all(&dir);
}

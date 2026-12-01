//! 进程管理：spawn、日志流、进程组杀。
//!
//! 「进程组杀」不是洁癖：Minecraft 在 macOS 上会 fork 出辅助进程（音频、Metal 编译），
//! 只 `child.kill()` 会留下孤儿进程占着 2GB 内存，用户下次启动发现内存不够——
//! 而任务管理器里只看到一个“不存在的” java。

use std::path::Path;
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;

use crate::LaunchError;

/// 日志级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// TRACE。
    Trace,
    /// DEBUG。
    Debug,
    /// INFO。
    Info,
    /// WARN。
    Warn,
    /// ERROR / FATAL。
    Error,
    /// 认不出来（mod 自己 print 的行、JVM 的崩溃摘要）。
    Unknown,
}

impl LogLevel {
    /// 从一行里猜级别。
    #[must_use]
    pub fn sniff(raw: &str) -> Self {
        // 前缀带 `/`：正文里出现 "INFO]" 不该被判成日志级别。
        for (needle, level) in [
            ("/TRACE]", Self::Trace),
            ("/DEBUG]", Self::Debug),
            ("/INFO]", Self::Info),
            ("/WARN]", Self::Warn),
            ("/ERROR]", Self::Error),
            ("/FATAL]", Self::Error),
        ] {
            if raw.contains(needle) {
                return level;
            }
        }
        Self::Unknown
    }
}

/// 一行日志。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// 级别。
    pub level: LogLevel,
    /// 原文（去掉行尾 `\r`）。
    pub raw: String,
    /// 去掉时间戳与线程前缀后的正文。
    pub message: String,
}

impl LogLine {
    /// 解析一行。
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let raw = raw.trim_end_matches('\r').to_owned();
        let level = LogLevel::sniff(&raw);
        // 格式：`[12:34:56] [Render thread/INFO]: 正文`
        let message = raw
            .split_once("]: ")
            .map(|(_, rest)| rest.to_owned())
            .unwrap_or_else(|| raw.clone());
        Self {
            level,
            raw,
            message,
        }
    }
}

/// 一个跑起来的游戏进程。
pub struct GameProcess {
    child: Child,
    pid: u32,
    readers: Vec<JoinHandle<()>>,
    killed: bool,
}

/// 把 argv 拼成可以直接粘回终端的命令行。
///
/// 文件路径里常有空格（macOS 的 `Application Support`），单纯 `join(" ")`
/// 复制出去会散架，所以按 shell 规则加引号。
fn shell_line(args: &[String]) -> String {
    let mut out = String::new();
    for arg in args {
        if !out.is_empty() {
            out.push(' ');
        }
        if arg.is_empty() || arg.contains([' ', '\'', '"', '$', '\\']) {
            out.push('\'');
            out.push_str(&arg.replace('\'', "'\\''"));
            out.push('\'');
        } else {
            out.push_str(arg);
        }
    }
    out
}

impl GameProcess {
    /// 用 java 的绝对路径与 argv（**不含**可执行文件本身）启动。
    pub fn spawn<F>(java_bin: &Path, args: &[String], sink: F) -> Result<Self, LaunchError>
    where
        F: Fn(LogLine) + Send + Sync + 'static,
    {
        Self::spawn_program(java_bin, args, sink)
    }

    /// 启动任意程序。测试用它跑 `sh`，生产代码走 [`Self::spawn`]。
    pub fn spawn_program<F>(program: &Path, args: &[String], sink: F) -> Result<Self, LaunchError>
    where
        F: Fn(LogLine) + Send + Sync + 'static,
    {
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // 自成进程组：`kill(-pid)` 才能一次带走全部子进程。
        #[cfg(unix)]
        {
            command.process_group(0);
        }

        // 出问题时要能一眼看出到底传了什么：游戏崩溃日志里只有游戏参数，
        // JVM 参数（尤其 `-XstartOnFirstThread` 这种平台相关的）只能从这里看。
        tracing::debug!(
            program = %program.display(),
            args = %shell_line(args),
            "启动进程"
        );

        let mut child = command.spawn().map_err(|source| LaunchError::Process {
            what: "启动游戏进程",
            source,
        })?;
        let pid = child.id().unwrap_or(0);

        let sink = std::sync::Arc::new(sink);
        let mut readers = Vec::new();
        if let Some(stdout) = child.stdout.take() {
            readers.push(spawn_reader(stdout, sink.clone()));
        }
        if let Some(stderr) = child.stderr.take() {
            readers.push(spawn_reader(stderr, sink));
        }

        Ok(Self {
            child,
            pid,
            readers,
            killed: false,
        })
    }

    /// 进程 id。
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// 非阻塞查一次状态。
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    /// 等它结束。
    pub async fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let status = self.child.wait().await?;
        self.join_readers().await;
        Ok(status)
    }

    /// 杀掉整棵进程树。
    ///
    /// 顺序：先杀组（`kill -9 -pid`），再杀自己（`child.kill()`）。
    /// 反过来会让组里的子进程先失去父进程、被 init 收养，`-pid` 就杀不到了。
    pub fn kill_tree(&mut self) -> std::io::Result<()> {
        if self.killed {
            return Ok(());
        }
        self.killed = true;
        kill_group(self.pid);
        // `start_kill` 是同步的（只是发信号），`kill` 是它的 async 包装。
        self.child.start_kill()
    }

    /// 等日志读取任务收尾（进程结束后管道 EOF，任务自然退出）。
    async fn join_readers(&mut self) {
        for reader in self.readers.drain(..) {
            let _ = reader.await;
        }
    }
}

impl Drop for GameProcess {
    fn drop(&mut self) {
        // 不 `kill_tree`：进程可能被上层主动 detach（“启动后关掉 TapMC 也让游戏继续跑”）。
        // 但要把读任务收掉，避免 task 泄漏。
        for reader in self.readers.drain(..) {
            reader.abort();
        }
    }
}

fn spawn_reader<R, F>(stream: R, sink: std::sync::Arc<F>) -> JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
    F: Fn(LogLine) + Send + Sync + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => sink(LogLine::parse(&line)),
                Ok(None) => break,
                Err(err) => {
                    tracing::warn!(error = %err, "读取游戏输出失败");
                    break;
                }
            }
        }
    })
}

/// 只拿得到 pid 时杀整组（GUI 把进程交出去之后只剩这个）。
///
/// `GameProcess` 自己走 [`GameProcess::kill_tree`]；这个函数给「游戏已经被
/// 移交出去、手上只有一个 pid」的场景用——比如 FFI 侧重启、或 Ctrl+C 处理。
pub fn kill_tree_by_pid(pid: u32) {
    kill_group(pid);
}

/// 杀进程组。Unix 用 `kill -9 -pid`（`GameProcess::spawn` 里已 `process_group(0)`），
/// Windows 用 `taskkill /T` 连子树一起。
fn kill_group(pid: u32) {
    #[cfg(unix)]
    {
        // `kill` 是 coreutils / busybox 都有的；不引 libc，省一个依赖。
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    #[test]
    fn parses_vanilla_log_line() {
        let line = LogLine::parse("[12:34:56] [Render thread/INFO]: SoundEngine started");
        assert_eq!(line.level, LogLevel::Info);
        assert_eq!(line.message, "SoundEngine started");
    }

    #[test]
    fn parses_error_and_unknown() {
        assert_eq!(
            LogLine::parse("[12:34:56] [main/ERROR]: boom").level,
            LogLevel::Error
        );
        let plain = LogLine::parse("Exception in thread \"main\" java.lang.NoClassDefFoundError");
        assert_eq!(plain.level, LogLevel::Unknown);
        assert_eq!(
            plain.message,
            "Exception in thread \"main\" java.lang.NoClassDefFoundError"
        );
    }

    #[tokio::test]
    async fn captures_stdout_lines() {
        let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink_lines = Arc::clone(&lines);
        let mut process = GameProcess::spawn_program(
            Path::new("/bin/sh"),
            &["-c".to_owned(), "echo '[1] [main/INFO]: hello'".to_owned()],
            move |line| sink_lines.lock().expect("锁").push(line.message),
        )
        .expect("启动");
        let status = process.wait().await.expect("等待");
        assert!(status.success());
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(lines.lock().expect("锁").as_slice(), ["hello"]);
    }

    #[tokio::test]
    async fn process_tree_kills_grandchildren() {
        let pid_file = std::env::temp_dir().join(format!(
            "tapmc-tree-{}-{}.pid",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("时间")
                .as_nanos()
        ));
        let script = format!("sleep 60 & echo $! > {} ; wait", pid_file.to_string_lossy());
        let mut process =
            GameProcess::spawn_program(Path::new("/bin/sh"), &["-c".to_owned(), script], |_| {})
                .expect("启动");

        // 等孙进程写好自己的 pid。
        let mut grandchild = 0u32;
        for _ in 0..50 {
            if let Ok(text) = std::fs::read_to_string(&pid_file) {
                if let Ok(pid) = text.trim().parse::<u32>() {
                    grandchild = pid;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(grandchild > 0, "孙进程应当起来并写 pid");

        process.kill_tree().expect("杀树");
        let _ = process.wait().await;

        // 孙进程在几轮内应当消失。
        let mut alive = true;
        for _ in 0..40 {
            let status = std::process::Command::new("kill")
                .args(["-0", &grandchild.to_string()])
                .status();
            match status {
                Ok(status) if status.success() => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                _ => {
                    alive = false;
                    break;
                }
            }
        }
        let _ = std::fs::remove_file(&pid_file);
        assert!(!alive, "孙进程 {grandchild} 仍然活着——进程组没杀掉");
    }
}

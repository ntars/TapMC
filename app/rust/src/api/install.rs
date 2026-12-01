//! 装实例的 FFI 出口。
//!
//! 真正的编排在 `tapmc_install::dispatch`——这里只负责「把 StreamSink 包成回调」
//! 和「把结果摊平成 Dart 能吃的形状」。
//!
//! 接口刻意是**同步返回 + 后台线程**：安装要几十秒到几分钟，`await` 它只会让
//! Dart 侧多一个悬着的 future；进度与结局都走同一个 stream 更简单，也不会在
//! 用户切页时丢掉「装到哪了」。

use anyhow::Result;
use tapmc_install::dispatch::{install, InstallOutcome, InstallRequest};
use tapmc_install::InstallProgress;
use tapmc_paths::Root;

use crate::api::game::open_root;
use crate::frb_generated::StreamSink;

/// 装实例的参数。
pub struct InstallParams {
    /// 游戏版本，如 `1.20.1`。
    pub game_version: String,
    /// 实例 id（目录名）。
    pub instance_id: String,
    /// 展示名；`None` 自动起。
    pub name: Option<String>,
    /// `vanilla` / `fabric` / `quilt` / `legacy-fabric` / `forge` / `neoforge` /
    /// `liteloader` / `optifine`。
    pub loader: String,
    /// 加载器版本；`None` 取最新。
    pub loader_version: Option<String>,
    /// 内存 MB；`None` 自动。
    pub memory_mb: Option<u32>,
    /// 跳过资源下载。
    pub skip_assets: bool,
}

/// 安装事件：进度一行，或者终态。
///
/// 只有一个 struct 而不是「进度/结果两个类型」：Dart 侧一个 `listen` 拿到全部，
/// 不用在完成时再切一次状态机。
pub struct InstallEvent {
    /// `progress` / `ready` / `needs_user` / `failed`。
    pub status: String,
    /// 阶段名，已是中文（`下载资源` / `解压原生库` …）。
    pub stage: String,
    /// 0–100；`None` 表示这一步没有可计数的总量。
    pub percent: Option<f64>,
    /// 已完成数。
    pub done: u64,
    /// 总数。
    pub total: u64,
    /// 装好的实例 id；`ready` 时有值。
    pub instance_id: String,
    /// 实际启动的版本 id。
    pub version_id: String,
    /// 原版 jar 数量。
    pub libraries: u64,
    /// 资源对象数量。
    pub assets: u64,
    /// 下载字节数。
    pub bytes: u64,
    /// OptiFine 的 installer jar（`needs_user` 时有值）。
    pub jar: String,
    /// 给人看的安装说明（`needs_user` 时有值）。
    pub instructions: String,
    /// 失败原因（`failed` 时有值）。
    pub error: String,
}

/// 一个全空的骨架，其余字段用 `..blank()` 覆盖。
fn blank() -> InstallEvent {
    InstallEvent {
        status: String::new(),
        stage: String::new(),
        percent: None,
        done: 0,
        total: 0,
        instance_id: String::new(),
        version_id: String::new(),
        libraries: 0,
        assets: 0,
        bytes: 0,
        jar: String::new(),
        instructions: String::new(),
        error: String::new(),
    }
}

fn progress_event(update: &InstallProgress) -> InstallEvent {
    InstallEvent {
        status: "progress".to_owned(),
        stage: update.stage.label().to_owned(),
        percent: update.percent(),
        done: update.done,
        total: update.total,
        ..blank()
    }
}

/// 装一个实例：立刻返回，进度与结局推给 `sink`。
///
/// 调用方拿到的第一个事件一定是 `progress`（「解析版本 JSON」），最后一个是
/// `ready` / `needs_user` / `failed` 之一——据此关掉等待界面。
pub fn install_instance(params: InstallParams, sink: StreamSink<InstallEvent>) -> Result<()> {
    // 先建 root：`TAPMC_ROOT` 指错、目录没权限这类错误应该同步报给调用方，
    // 而不是变成一个「装到一半失败」的事件。
    let root = open_root()?;

    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(err) => {
                let _ = sink.add(InstallEvent {
                    status: "failed".to_owned(),
                    error: format!("初始化异步运行时失败：{err}"),
                    ..blank()
                });
                return;
            }
        };

        // `StreamSink` 不可 clone，但进度回调和「发终态」两处都要用它，
        // 包一层 `Arc` 让两处共享同一个 sink。
        let sink = std::sync::Arc::new(sink);
        runtime.block_on(async move {
            let mut request = InstallRequest::new(params.game_version, params.instance_id);
            request.name = params.name;
            request.loader = params.loader;
            request.loader_version = params.loader_version;
            request.skip_assets = params.skip_assets;

            // 进度节流：跨语言调用本身有开销，1 万个资源文件如果逐个 add 会卡住 UI。
            // 规则：阶段变化立刻发，同一阶段最多 10 次/秒。
            let started = std::time::Instant::now();
            let last_at = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
            let last_stage = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(u8::MAX));
            let sink_for_progress = std::sync::Arc::clone(&sink);
            let progress = move |update: InstallProgress| {
                let now = started.elapsed().as_millis() as u64;
                let stage_byte = update.stage as u8;
                let changed =
                    last_stage.swap(stage_byte, std::sync::atomic::Ordering::Relaxed) != stage_byte;
                let elapsed =
                    now.saturating_sub(last_at.load(std::sync::atomic::Ordering::Relaxed));
                if !changed && elapsed < 100 {
                    return;
                }
                last_at.store(now, std::sync::atomic::Ordering::Relaxed);
                let _ = sink_for_progress.add(progress_event(&update));
            };

            let memory_mb = params.memory_mb;
            let outcome = install(root, request, progress).await;

            let event = match outcome {
                Ok(InstallOutcome::Ready(installed)) => {
                    let id = installed.instance.id.to_string();
                    if let Some(mb) = memory_mb {
                        if let Err(err) =
                            crate::api::game::set_instance_memory(id.clone(), Some(mb))
                        {
                            tracing::warn!(%err, "设内存失败，实例已装好");
                        }
                    }
                    InstallEvent {
                        status: "ready".to_owned(),
                        stage: "完成".to_owned(),
                        percent: Some(100.0),
                        instance_id: id,
                        version_id: installed.version_id,
                        libraries: installed.libraries as u64,
                        assets: installed.assets as u64,
                        bytes: installed.bytes,
                        ..blank()
                    }
                }
                Ok(InstallOutcome::NeedsUser {
                    jar,
                    instructions,
                    detected,
                }) => InstallEvent {
                    status: "needs_user".to_owned(),
                    stage: "等你自己跑 installer".to_owned(),
                    jar: jar.display().to_string(),
                    instructions: if detected.is_empty() {
                        instructions
                    } else {
                        format!("{instructions}\n已检测到：{}", detected.join("、"))
                    },
                    ..blank()
                },
                Err(err) => InstallEvent {
                    status: "failed".to_owned(),
                    error: err.to_string(),
                    ..blank()
                },
            };
            let _ = sink.add(event);
        });
    });

    Ok(())
}

/// 只扫一遍磁盘上已经装好的 OptiFine（用户跑完 installer 后点「我已装好」时调）。
pub fn detect_optifine(game_version: String) -> Result<Vec<String>> {
    let root: Root = open_root()?;
    Ok(tapmc_install::optifine::scan(&root, &game_version)
        .into_iter()
        .map(|found| found.version_id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_optifine_on_empty_root_is_empty_not_error() {
        let _guard = crate::api::env_lock();
        let dir = tempfile::tempdir().expect("临时目录");
        std::env::set_var("TAPMC_ROOT", dir.path());
        assert!(detect_optifine("1.20.1".to_owned())
            .expect("扫描")
            .is_empty());
    }
}

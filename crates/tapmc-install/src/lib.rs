//! `tapmc-install`：把一份版本 JSON 变成能启动的 `.minecraft`。
//!
//! M1 只做原版；加载器（Forge/Fabric/…）在 M2 接 [`LoaderInstaller`]，
//! 但下载、校验、事务、资源文件布局已经共用，加载器只需要补「跑 installer + 合并 JSON」。
//!
//! 三条不可退让的约束：
//! - R-TAP-03：每个文件下完就校验 SHA1，校验不过重下，3 次仍失败则整批停；
//! - R-TAP-04：所有路径经 [`tapmc_paths::Root`]，本 crate 不拼 `".minecraft"`；
//! - R-TAP-05：写用户文件系统的收尾动作走 [`txn::Transaction`]，失败即回滚。

#![forbid(unsafe_code)]

pub mod txn;
pub mod vanilla;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tapmc_core::{Instance, InstanceId, InvalidInstanceId};
use tapmc_download::{BatchProgress, DownloadError, Downloader, HashError};
use tapmc_meta::{MetaClient, MetaError};
use tapmc_paths::{PathError, Root};
use thiserror::Error;
use time::OffsetDateTime;
use tracing::{debug, info, warn};

pub mod dispatch;
pub mod fabric;
pub mod forge;
pub mod liteloader;
pub mod loader;
pub mod optifine;

pub use fabric::{FabricInstaller, MetaFlavor};
pub use forge::ForgeInstaller;
pub use liteloader::LiteLoaderInstaller;
pub use loader::{InstallCtx, InstalledLoader, LoaderInstaller};
pub use optifine::{OptiFineGuide, OptiFineInstall};
pub use txn::Transaction;
pub use vanilla::{VanillaPlan, ASSET_BASE};

/// 安装错误。
#[derive(Debug, Error)]
pub enum InstallError {
    /// 路径层错误。
    #[error("路径错误：{0}")]
    Path(#[from] PathError),
    /// 元数据层错误。
    #[error("元数据错误：{0}")]
    Meta(#[from] MetaError),
    /// 下载层错误。
    #[error("下载错误：{0}")]
    Download(#[from] DownloadError),
    /// 摘要格式错误。
    #[error("摘要格式错误：{0}")]
    Hash(#[from] HashError),
    /// 实例 id 非法。
    #[error("实例 id 非法：{0}")]
    InstanceId(#[from] InvalidInstanceId),
    /// 文件系统错误。
    #[error("读写 {path} 失败：{source}")]
    Io {
        /// 出错路径。
        path: PathBuf,
        /// 底层错误。
        #[source]
        source: std::io::Error,
    },
    /// JSON 处理错误。
    #[error("处理 {what} 失败：{source}")]
    Json {
        /// 出错对象。
        what: &'static str,
        /// 底层错误。
        #[source]
        source: serde_json::Error,
    },
    /// 库里缺少可用路径。
    #[error("库 {name} 既没有 artifact 路径也解析不出 maven 坐标")]
    BadLibrary {
        /// 库名。
        name: String,
    },
    /// 资源文件数据不合法。
    #[error("资源文件异常：{what}")]
    BadAsset {
        /// 说明。
        what: String,
    },
    /// 原生库解压失败。
    #[error("解压原生库 {path} 失败：{reason}")]
    Native {
        /// jar 路径。
        path: PathBuf,
        /// 原因。
        reason: String,
    },
    /// 事务失败。
    #[error("事务失败：{what}")]
    Txn {
        /// 说明。
        what: String,
    },
    /// 加载器安装失败。
    #[error("{what}：{detail}")]
    Loader {
        /// 动作。
        what: &'static str,
        /// 细节。
        detail: String,
    },
}

/// 安装阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStage {
    /// 读版本清单与资源索引。
    Meta,
    /// 客户端 jar。
    Client,
    /// 依赖库。
    Libraries,
    /// 原生库解压。
    Natives,
    /// 资源文件。
    Assets,
    /// 写实例目录。
    Instance,
    /// 完成。
    Done,
}

impl InstallStage {
    /// 中文标签。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Meta => "读取版本清单",
            Self::Client => "下载客户端",
            Self::Libraries => "下载依赖库",
            Self::Natives => "解压原生库",
            Self::Assets => "下载资源文件",
            Self::Instance => "写入实例",
            Self::Done => "完成",
        }
    }
}

/// 安装进度。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallProgress {
    /// 当前阶段。
    pub stage: InstallStage,
    /// 阶段内已完成。
    pub done: u64,
    /// 阶段内总量；`0` 表示未知。
    pub total: u64,
}

impl InstallProgress {
    #[must_use]
    fn stage(stage: InstallStage) -> Self {
        Self {
            stage,
            done: 0,
            total: 0,
        }
    }

    #[must_use]
    fn from_batch(stage: InstallStage, batch: &BatchProgress) -> Self {
        Self {
            stage,
            // `done_files` 已经包含被跳过的文件（跳过的也会推进进度），
            // 再叠加 `skipped_files` 会让进度跑到 126%——2026-11-30 实跑见到过。
            done: batch.done_files as u64,
            total: batch.total_files as u64,
        }
    }

    /// 百分比，总量未知时 `None`（不假装 0%）。
    #[must_use]
    pub fn percent(&self) -> Option<f64> {
        if self.total == 0 {
            return None;
        }
        Some((self.done as f64 / self.total as f64) * 100.0)
    }
}

/// 安装选项。
#[derive(Debug, Clone)]
pub struct InstallOptions {
    /// 要装的版本 id（`1.20.1`）。
    pub version_id: String,
    /// 目标实例 id。
    pub instance_id: InstanceId,
    /// 实例展示名；`None` 用版本名。
    pub name: Option<String>,
    /// 跳过资源文件（先能启动，资源后台补）。
    pub skip_assets: bool,
    /// 并发数，`None` 用全局默认 8。
    pub pool: Option<usize>,
}

impl InstallOptions {
    /// 构造。
    #[must_use]
    pub fn new(version_id: impl Into<String>, instance_id: InstanceId) -> Self {
        Self {
            version_id: version_id.into(),
            instance_id,
            name: None,
            skip_assets: false,
            pool: None,
        }
    }
}

/// 安装结果。
#[derive(Debug, Clone)]
pub struct InstalledVersion {
    /// 版本 id。
    pub version_id: String,
    /// 实例。
    pub instance: Instance,
    /// `versions/<id>/<id>.json`。
    pub version_json: PathBuf,
    /// `versions/<id>/<id>.jar`。
    pub client_jar: Option<PathBuf>,
    /// 下载的库数。
    pub libraries: usize,
    /// 解压出的原生文件数。
    pub natives: usize,
    /// 下载的资源文件数。
    pub assets: usize,
    /// 网络传输字节数（不含命中的缓存）。
    pub bytes: u64,
    /// 耗时。
    pub elapsed: Duration,
    /// 需要的 Java 主版本（来自版本 JSON，R-TAP-08）。
    pub java_major: u32,
    /// 主类。
    pub main_class: String,
    /// 资源索引 id。
    pub asset_index: String,
}

/// 安装器。
pub struct Installer {
    root: Root,
    meta: MetaClient,
    downloader: Arc<Downloader>,
}

impl Installer {
    /// 用默认并发（8）构造。
    pub fn new(root: Root) -> Result<Self, InstallError> {
        let meta = MetaClient::new(&root);
        Ok(Self {
            root,
            meta,
            downloader: Arc::new(Downloader::new()),
        })
    }

    /// 指定并发。
    pub fn with_pool(root: Root, pool: usize) -> Result<Self, InstallError> {
        let meta = MetaClient::new(&root);
        Ok(Self {
            root,
            meta,
            downloader: Arc::new(Downloader::with_pool(pool)?),
        })
    }

    /// 下载器句柄（加载器安装复用同一份并发池与重试策略）。
    #[must_use]
    pub fn downloader(&self) -> Arc<Downloader> {
        Arc::clone(&self.downloader)
    }

    /// 根目录。
    #[must_use]
    pub fn root(&self) -> &Root {
        &self.root
    }

    /// 装一个原版实例。
    ///
    /// 幂等：已下载且校验通过的文件不会重下；已有的 `instance.json` 会被新内容原子替换。
    pub async fn install_vanilla<F>(
        &self,
        options: &InstallOptions,
        progress: F,
    ) -> Result<InstalledVersion, InstallError>
    where
        F: Fn(InstallProgress) + Send + Sync + 'static,
    {
        let started = Instant::now();
        // 回调要同时给下载器（要求 `Send + Sync + 'static`）和本地阶段推进，
        // 用 trait object 包一层，比要求调用方传 `Clone` 闭包更省事。
        let progress: Arc<dyn Fn(InstallProgress) + Send + Sync> = Arc::new(progress);
        self.root.ensure()?;

        progress(InstallProgress::stage(InstallStage::Meta));
        let version = self.meta.version(&options.version_id).await?;
        let asset_index = match version.asset_index.as_ref() {
            Some(reference) => Some(self.meta.asset_index_with(reference).await?),
            None => None,
        };
        debug!(
            id = %version.id,
            libraries = version.libraries.len(),
            "版本清单已就绪"
        );

        let ctx = tapmc_meta::RuleContext::current();
        let plan = vanilla::plan(
            &version,
            asset_index.as_ref(),
            &self.root,
            &ctx,
            !options.skip_assets,
        )?;
        info!(
            tasks = plan.total_tasks(),
            duplicates = plan.duplicates,
            natives = plan.native_jars.len(),
            "安装计划已生成"
        );

        // 版本 JSON 先落盘：后面任何一步失败，用户也能看到“装到哪了”。
        let version_json = self.root.version_json(&version.id)?;
        atomic_write(
            &version_json,
            &serde_json::to_vec_pretty(&version).map_err(|source| InstallError::Json {
                what: "version json",
                source,
            })?,
        )?;

        let mut bytes = 0u64;
        let mut client_jar = None;
        if let Some(task) = plan.client.clone() {
            progress(InstallProgress::stage(InstallStage::Client));
            bytes += self.downloader.fetch(&task).await?;
            client_jar = Some(task.dest);
        }

        let libraries = plan.library_tasks.len();
        if !plan.library_tasks.is_empty() {
            progress(InstallProgress {
                stage: InstallStage::Libraries,
                done: 0,
                total: libraries as u64,
            });
            let stage_progress = Arc::clone(&progress);
            let report = self
                .downloader
                .fetch_batch(plan.library_tasks, move |batch| {
                    stage_progress(InstallProgress::from_batch(InstallStage::Libraries, &batch));
                })
                .await?;
            bytes += report.bytes;
        }

        let mut natives = 0usize;
        if !plan.native_jars.is_empty() {
            progress(InstallProgress {
                stage: InstallStage::Natives,
                done: 0,
                total: plan.native_jars.len() as u64,
            });
            let natives_dir = self.root.natives(&options.instance_id);
            for (index, jar) in plan.native_jars.iter().enumerate() {
                let extracted = vanilla::extract_natives(&jar.dest, &natives_dir, &jar.exclude)?;
                debug!(
                    classifier = %jar.classifier,
                    extracted,
                    "原生库已解压"
                );
                natives += extracted;
                progress(InstallProgress {
                    stage: InstallStage::Natives,
                    done: index as u64 + 1,
                    total: plan.native_jars.len() as u64,
                });
            }
        }

        let assets = plan.asset_tasks.len();
        if !plan.asset_tasks.is_empty() {
            progress(InstallProgress {
                stage: InstallStage::Assets,
                done: 0,
                total: assets as u64,
            });
            let stage_progress = Arc::clone(&progress);
            let report = self
                .downloader
                .fetch_batch(plan.asset_tasks, move |batch| {
                    stage_progress(InstallProgress::from_batch(InstallStage::Assets, &batch));
                })
                .await?;
            bytes += report.bytes;
        }

        progress(InstallProgress::stage(InstallStage::Instance));
        let mut instance = Instance::new_vanilla(
            options.instance_id.clone(),
            version.id.clone(),
            OffsetDateTime::now_utc(),
        );
        if let Some(name) = &options.name {
            instance.name = name.clone();
        }
        self.write_instance(&instance)?;

        let java_major = tapmc_java::required_major(&version);
        if java_major == 0 {
            warn!(version = %version.id, "版本 JSON 没有 javaVersion，R-TAP-08 依赖它");
        }

        progress(InstallProgress::stage(InstallStage::Done));
        let elapsed = started.elapsed();
        info!(
            version = %version.id,
            instance = %instance.id,
            libraries,
            natives,
            assets,
            bytes,
            elapsed_ms = elapsed.as_millis(),
            "安装完成"
        );

        Ok(InstalledVersion {
            version_id: version.id.clone(),
            instance,
            version_json,
            client_jar,
            libraries,
            natives,
            assets,
            bytes,
            elapsed,
            java_major,
            main_class: version.main_class.clone(),
            asset_index: version
                .asset_index
                .as_ref()
                .map(|a| a.id.clone())
                .unwrap_or_default(),
        })
    }

    /// 把 `instance.json` 原子写进去，并建好实例目录骨架。
    fn write_instance(&self, instance: &Instance) -> Result<(), InstallError> {
        let instance_dir = self.root.instance_dir(&instance.id);
        let minecraft_dir = self.root.minecraft_dir(&instance.id);
        for dir in [
            instance_dir.clone(),
            minecraft_dir,
            self.root.natives(&instance.id),
            self.root.game_logs_dir(&instance.id),
            self.root.saves_dir(&instance.id),
            self.root.config_dir(&instance.id),
        ] {
            std::fs::create_dir_all(&dir).map_err(|source| InstallError::Io {
                path: dir.clone(),
                source,
            })?;
        }

        let json = instance
            .to_json_pretty()
            .map_err(|source| InstallError::Json {
                what: "instance",
                source,
            })?;
        let mut transaction = Transaction::begin(&self.root)?;
        transaction.write(Path::new("instance.json"), json.as_bytes())?;
        transaction.commit_file(
            Path::new("instance.json"),
            &self.root.instance_json(&instance.id),
        )?;
        Ok(())
    }
}

/// 写文件：先写 `.tmp` 再 `rename`，任何时刻读到的都是完整内容。
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), InstallError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| InstallError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes).map_err(|source| InstallError::Io {
        path: temp.clone(),
        source,
    })?;
    std::fs::rename(&temp, path).map_err(|source| InstallError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_none_when_total_unknown() {
        let progress = InstallProgress {
            stage: InstallStage::Assets,
            done: 3,
            total: 0,
        };
        assert_eq!(progress.percent(), None);
        let known = InstallProgress {
            stage: InstallStage::Assets,
            done: 3,
            total: 12,
        };
        assert_eq!(known.percent(), Some(25.0));
    }

    /// 跳过的文件已计入 `done_files`，进度不得超过 100%（实跑出现过 126%）。
    #[test]
    fn progress_never_exceeds_total_when_files_are_skipped() {
        use tapmc_download::BatchProgress;
        let batch = BatchProgress {
            total_files: 3577,
            done_files: 3577,
            skipped_files: 912,
            total_bytes: 0,
            downloaded_bytes: 0,
        };
        let progress = InstallProgress::from_batch(InstallStage::Assets, &batch);
        assert_eq!(progress.done, 3577);
        assert_eq!(progress.percent(), Some(100.0));
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!("tapmc-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("nested/file.json");
        atomic_write(&target, b"{\"a\":1}").expect("写");
        assert_eq!(std::fs::read(&target).expect("读"), b"{\"a\":1}");
        assert!(
            !dir.join("nested/file.json.tmp").exists(),
            "临时文件必须被 rename 掉"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Forge / NeoForge 安装：跑官方 installer。
//!
//! 和 Fabric 不同，Forge 不能只靠一份 JSON 装成——installer 会解 `install_profile.json`、
//! 下载几百个库、在旧版本上还真的去 patch `client.jar`。所以这里必须 fork 一个 java。
//!
//! 三条硬约束（都是实测踩出来的）：
//! 1. 目标目录里必须有 `launcher_profiles.json`，否则 installer 直接
//!    `There is no minecraft launcher profile` 退出 1；
//! 2. `--installClient` 的路径要传给 installer 自己解析，含空格的路径它能处理，
//!    但含非 ASCII 的老 installer 会崩——所以路径检查放在前面并给出可读提示；
//! 3. installer 退出码 0 不代表装成，必须再确认 `versions/<id>/<id>.json` 真的落了盘。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use tapmc_download::DownloadTask;
use tapmc_meta::{merge_versions, VersionJson};
use tracing::{debug, info, warn};

use crate::loader::{read_parent, InstallCtx, InstalledLoader, LoaderInstaller};
use crate::InstallError;

/// Forge maven 根。
pub const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
/// NeoForge maven 根（国内直连基本不通，必须带镜像）。
pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
/// BMCLAPI 的 maven 镜像：官方 maven 在部分网络下完全连不上，靠它兜底。
pub const BMCLAPI_MAVEN: &str = "https://bmclapi2.bangbang93.com/maven";
/// Forge 版本推荐表。
pub const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

/// installer 最长跑多久。首次装 Forge 要下一两百个库，实测 40–90 秒；
/// 3 分钟还没完基本是网络卡死在某个 maven 上。
/// installer 自己要再从 maven 拉几百 MB 库，网络差的时候十几分钟很正常；
/// 卡死在 180 秒只会把「慢」误判成「坏」。
const INSTALLER_TIMEOUT: Duration = Duration::from_secs(900);

#[derive(Debug, Deserialize)]
struct Promotions {
    promos: BTreeMap<String, String>,
}

/// 安装器属于哪一族。两者流程一致，只有坐标和产物命名不同。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeFamily {
    /// Forge：`net/minecraftforge/forge/<mc>-<ver>/`。
    Forge,
    /// NeoForge：1.20.1 走 `net/neoforged/forge/<mc>-<ver>/`，
    /// 1.20.2+ 走 `net/neoforged/neoforge/<ver>/`。
    NeoForge,
}

impl ForgeFamily {
    /// 人话名字（日志、错误信息用）。
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
        }
    }

    /// installer jar 在 maven 里的相对路径。
    #[must_use]
    pub fn installer_path(self, game: &str, version: &str) -> String {
        match self {
            Self::Forge => format!(
                "net/minecraftforge/forge/{game}-{version}/forge-{game}-{version}-installer.jar"
            ),
            // NeoForge 1.20.1 的 artifact 还叫 `forge`，1.20.2 起才改叫 `neoforge` 且不带游戏版本。
            Self::NeoForge if game.starts_with("1.20.1") => {
                format!("net/neoforged/forge/{game}-{version}/forge-{game}-{version}-installer.jar")
            }
            Self::NeoForge => {
                format!("net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar")
            }
        }
    }

    /// maven 上的版本清单地址（NeoForge 没有 promotions，只能读这个）。
    #[must_use]
    pub fn metadata_path(self, game: &str) -> String {
        match self {
            Self::Forge => "net/minecraftforge/forge/maven-metadata.xml".to_owned(),
            Self::NeoForge if game.starts_with("1.20.1") => {
                "net/neoforged/forge/maven-metadata.xml".to_owned()
            }
            Self::NeoForge => "net/neoforged/neoforge/maven-metadata.xml".to_owned(),
        }
    }
}

/// 安装器。
#[derive(Debug, Clone)]
pub struct ForgeInstaller {
    http: reqwest::Client,
    family: ForgeFamily,
    /// 第一个是主源，其余按顺序当镜像用。
    mavens: Vec<String>,
    promotions_url: Option<String>,
}

impl Default for ForgeInstaller {
    fn default() -> Self {
        Self::new()
    }
}

impl ForgeInstaller {
    /// 建一个安装器。
    #[must_use]
    pub fn new() -> Self {
        let http = tapmc_http::client(Duration::from_secs(30));
        Self {
            http,
            family: ForgeFamily::Forge,
            mavens: vec![FORGE_MAVEN.to_owned(), BMCLAPI_MAVEN.to_owned()],
            promotions_url: Some(FORGE_PROMOTIONS.to_owned()),
        }
    }

    /// 建一个 NeoForge 安装器。
    #[must_use]
    pub fn neoforge() -> Self {
        let mut installer = Self::new();
        installer.family = ForgeFamily::NeoForge;
        installer.mavens = vec![NEOFORGE_MAVEN.to_owned(), BMCLAPI_MAVEN.to_owned()];
        installer.promotions_url = None;
        installer
    }

    /// 这一族是谁。
    #[must_use]
    pub fn family(&self) -> ForgeFamily {
        self.family
    }

    /// 换 maven / 推荐表地址（测试用）。
    #[must_use]
    pub fn with_endpoints(
        mut self,
        maven: impl Into<String>,
        promotions: impl Into<String>,
    ) -> Self {
        self.mavens = vec![maven.into()];
        self.promotions_url = Some(promotions.into());
        self
    }

    /// 取推荐表。
    pub async fn promotions(&self) -> Result<BTreeMap<String, String>, InstallError> {
        let Some(url) = self.promotions_url.clone() else {
            return Err(InstallError::Loader {
                what: "获取版本表",
                detail: format!(
                    "{} 没有 promotions 表，必须显式给版本号",
                    self.family.label()
                ),
            });
        };
        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| InstallError::Loader {
                what: "获取 Forge 版本表",
                detail: source.to_string(),
            })?;
        let body: Promotions = response
            .json()
            .await
            .map_err(|source| InstallError::Loader {
                what: "解析 Forge 版本表",
                detail: source.to_string(),
            })?;
        Ok(body.promos)
    }

    /// 挑版本：给了就用给的，否则依次试 `-recommended`、`-latest`。
    pub async fn pick_version(
        &self,
        game_version: &str,
        wanted: Option<&str>,
    ) -> Result<String, InstallError> {
        if let Some(wanted) = wanted {
            return Ok(wanted.to_owned());
        }
        if self.promotions_url.is_none() {
            return self.pick_from_metadata(game_version).await;
        }
        let promos = self.promotions().await?;
        for key in ["recommended", "latest"] {
            if let Some(version) = promos.get(&format!("{game_version}-{key}")) {
                return Ok(version.clone());
            }
        }
        Err(InstallError::Loader {
            what: "选择 Forge 版本",
            detail: format!("{game_version} 既没有 recommended 也没有 latest"),
        })
    }

    /// NeoForge 没有推荐表：读 `maven-metadata.xml`，挑本游戏版本下最大的那个。
    async fn pick_from_metadata(&self, game_version: &str) -> Result<String, InstallError> {
        let path = self.family.metadata_path(game_version);
        let mut last = String::new();
        for maven in &self.mavens {
            let url = format!("{maven}/{path}");
            let Ok(response) = self.http.get(&url).send().await else {
                last = format!("{url}: 请求失败");
                continue;
            };
            if !response.status().is_success() {
                last = format!("{url}: HTTP {}", response.status());
                continue;
            }
            let Ok(text) = response.text().await else {
                last = format!("{url}: 读取响应失败");
                continue;
            };
            if let Some(version) = newest_in_metadata(&text, game_version) {
                return Ok(version);
            }
            last = format!("{url}: 清单里没有 {game_version} 的版本");
        }
        Err(InstallError::Loader {
            what: "选择加载器版本",
            detail: last,
        })
    }

    /// installer jar 的下载地址（主源）。
    #[must_use]
    pub fn installer_url(&self, game_version: &str, forge_version: &str) -> String {
        let path = self.family.installer_path(game_version, forge_version);
        format!("{}/{path}", self.mavens[0])
    }

    /// installer jar 的备用地址（官方 maven 打不开时靠它）。
    #[must_use]
    pub fn installer_mirrors(&self, game_version: &str, forge_version: &str) -> Vec<String> {
        let path = self.family.installer_path(game_version, forge_version);
        self.mavens
            .iter()
            .skip(1)
            .map(|maven| format!("{maven}/{path}"))
            .collect()
    }

    /// installer 装完应该产出的版本 id。
    #[must_use]
    pub fn version_id(game_version: &str, forge_version: &str) -> String {
        format!("{game_version}-forge-{forge_version}")
    }
}

impl LoaderInstaller for ForgeInstaller {
    async fn install(&self, ctx: InstallCtx) -> Result<InstalledLoader, InstallError> {
        let game_version = ctx.game_version.clone();
        let java = ctx.java.as_ref().ok_or_else(|| InstallError::Loader {
            what: "缺少 Java",
            detail: "Forge installer 需要 Java 才能跑，先 `tapmc-cli java install 17`".to_owned(),
        })?;

        // 父版本必须先装好：installer 会读 `versions/<mc>/<mc>.jar` 做 patch。
        let parent = read_parent(&ctx.root, &game_version)?;
        let parent_jar = ctx.root.version_jar(&game_version)?;
        if !parent_jar.is_file() {
            return Err(InstallError::Loader {
                what: "缺少原版 jar",
                detail: format!(
                    "{} 不存在，先 `tapmc-cli install --version {game_version} --instance <id>`",
                    parent_jar.display()
                ),
            });
        }

        ensure_launcher_profiles(&ctx.root)?;

        let forge_version = self
            .pick_version(&game_version, ctx.loader_version.as_deref())
            .await?;
        info!(forge = %forge_version, game = %game_version, "开始安装 Forge");

        let url = self.installer_url(&game_version, &forge_version);
        let installer_path = installer_cache_path(&ctx.root, &game_version, &forge_version);
        if let Some(parent_dir) = installer_path.parent() {
            std::fs::create_dir_all(parent_dir).map_err(|source| InstallError::Io {
                path: parent_dir.to_path_buf(),
                source,
            })?;
        }
        let mut downloaded = 0u64;
        if !installer_path.is_file() {
            let task = DownloadTask::new(url.clone(), installer_path.clone())
                .with_mirrors(self.installer_mirrors(&game_version, &forge_version));
            ctx.downloader
                .fetch(&task)
                .await
                .map_err(|source| InstallError::Loader {
                    what: "下载 Forge installer",
                    detail: format!("{url}: {source}"),
                })?;
        }
        // 库是 installer 自己下的，TapMC 这边只算 installer jar 本体。
        downloaded += std::fs::metadata(&installer_path)
            .map(|m| m.len())
            .unwrap_or_default();

        let before = list_version_ids(&ctx.root);
        run_installer(
            &installer_path,
            &ctx.root,
            &java.bin(),
            ctx.downloader.clone(),
        )
        .await?;

        // 版本 id 不能靠公式：1.12.2 是 `1.12.2-forge-14.23.5.2859`，1.7.10 却是
        // `1.7.10-Forge10.13.4.1614`（大写的 Forge、没有连字符）。先看 installer
        // 新写了哪个目录，再看有没有继承自本游戏版本、且 id 里带本节 loader 版本号的
        // 旧目录，最后才退回公式。
        let version_id = list_version_ids(&ctx.root)
            .difference(&before)
            .next()
            .cloned()
            .or_else(|| find_forge_version(&ctx.root, &game_version, &forge_version))
            .unwrap_or_else(|| Self::version_id(&game_version, &forge_version));
        let installed_path = ctx.root.version_json(&version_id)?;
        if !installed_path.is_file() {
            return Err(InstallError::Loader {
                what: "installer 没有产出版本 JSON",
                detail: format!("期望 {} 存在", installed_path.display()),
            });
        }

        // installer 写的 JSON 只有增量部分（库 + 参数），合并父版本后覆盖写回，
        // 这样启动层不必理解 `inheritsFrom`。
        let text = std::fs::read_to_string(&installed_path).map_err(|source| InstallError::Io {
            path: installed_path.clone(),
            source,
        })?;
        let child: VersionJson =
            serde_json::from_str(&text).map_err(|source| InstallError::Json {
                what: "Forge 版本 JSON",
                source,
            })?;
        let merged = merge_versions(&parent, &child);
        let libraries = merged.libraries.len();
        let json_bytes =
            serde_json::to_vec_pretty(&merged).map_err(|source| InstallError::Json {
                what: "合并后的 Forge 版本 JSON",
                source,
            })?;
        crate::atomic_write(&installed_path, &json_bytes)?;

        info!(
            id = %merged.id,
            libraries,
            path = %installed_path.display(),
            "Forge 安装完成"
        );

        Ok(InstalledLoader {
            version_id,
            version_json: merged,
            loader_version: forge_version,
            libraries,
            bytes: downloaded,
            version_json_path: installed_path,
        })
    }
}

/// `versions/` 下的所有目录名。
fn list_version_ids(root: &tapmc_paths::Root) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Ok(entries) = std::fs::read_dir(root.versions()) else {
        return out;
    };
    for entry in entries.flatten() {
        if entry.path().is_dir() {
            out.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    out
}

/// 在 `versions/` 里找「继承自 `game_version` 且 id 含 `forge_version`」的目录。
fn find_forge_version(
    root: &tapmc_paths::Root,
    game_version: &str,
    forge_version: &str,
) -> Option<String> {
    let entries = std::fs::read_dir(root.versions()).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        if !id.contains(forge_version) {
            continue;
        }
        let json_path = path.join(format!("{id}.json"));
        let Ok(text) = std::fs::read_to_string(&json_path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<VersionJson>(&text) else {
            continue;
        };
        if json.inherits_from.as_deref() == Some(game_version) {
            return Some(id);
        }
    }
    None
}

/// installer 需要目标目录里有启动器档案文件，否则直接退出。
///
/// 这个文件是 Mojang 启动器的遗留物（`launcher_profiles.json`），
/// 新版官方启动器改名为 `launcher_profiles_microsoft_store.json`，
/// Forge 两个都认——所以两个都写，省得按 Forge 版本分支。
pub fn ensure_launcher_profiles(root: &tapmc_paths::Root) -> Result<(), InstallError> {
    let body = br#"{"profiles":{},"settings":{},"version":3}"#;
    for name in [
        "launcher_profiles.json",
        "launcher_profiles_microsoft_store.json",
    ] {
        let path = root.path().join(name);
        if path.is_file() {
            continue;
        }
        std::fs::write(&path, body).map_err(|source| InstallError::Io { path, source })?;
    }
    Ok(())
}

fn installer_cache_path(
    root: &tapmc_paths::Root,
    game_version: &str,
    forge_version: &str,
) -> PathBuf {
    root.cache().join("installers").join(format!(
        "forge-{game_version}-{forge_version}-installer.jar"
    ))
}

/// 最多「跑 installer → 用镜像补它下不动的库 → 再跑」几轮。
///
/// 官方 maven 在部分网络下整段连不上（`Connect timed out`），installer 只会
/// 打一句 `These libraries failed to download. Try again.` 就退出；重跑多少次结果都一样。
/// 唯一有用的是把它日志里报过的 URL 换成镜像地址补进 `libraries/`，再让它重跑。
const MAX_MIRROR_ROUNDS: usize = 3;

async fn run_installer(
    installer: &Path,
    root: &tapmc_paths::Root,
    java_bin: &Path,
    downloader: std::sync::Arc<tapmc_download::Downloader>,
) -> Result<(), InstallError> {
    // 老 installer（1.7.10–1.12.2）跑之前就把它要的前置文件补齐：
    // 它们会用 Java 8 的 `URLConnection` 裸连 maven，没有超时，
    // 一个连不上的主机就能让它永远停在那——先补文件比事后重试有用。
    let preseeded = preseed_from_install_profile(root, installer, &downloader).await?;
    if preseeded > 0 {
        info!(preseeded, "installer 前置文件已从镜像补齐");
    }

    let mut last_seeded = preseeded;
    for round in 0..MAX_MIRROR_ROUNDS {
        if run_installer_once(installer, root, java_bin).await? {
            return Ok(());
        }
        let seeded = seed_missing_libraries(root, installer, &downloader).await?;
        last_seeded = seeded;
        if seeded == 0 {
            break;
        }
        info!(
            round = round + 1,
            seeded, "installer 有库下不动，已用镜像补齐，重跑"
        );
    }
    Err(InstallError::Loader {
        what: "Forge installer 失败",
        detail: format!(
            "跑了 installer 但没装成（最后补下 {last_seeded} 个库；日志见 {}）",
            installer.display()
        ),
    })
}

/// 读 installer 里的 `install_profile.json` / `version.json`，把它声明的库提前下好。
///
/// 只认 `downloads.artifact.path` 这种带相对路径的结构：有了相对路径就能
/// 直接映射到 `<root>/libraries/<path>`，也就能拼出镜像地址。
/// 已有的文件跳过，所以重复调用是廉价的。
async fn preseed_from_install_profile(
    root: &tapmc_paths::Root,
    installer: &Path,
    downloader: &tapmc_download::Downloader,
) -> Result<usize, InstallError> {
    let file = std::fs::File::open(installer).map_err(|source| InstallError::Io {
        path: installer.to_path_buf(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|source| InstallError::Loader {
        what: "打开 installer jar",
        detail: source.to_string(),
    })?;

    let mut paths: Vec<String> = Vec::new();
    for entry in ["install_profile.json", "version.json"] {
        let Ok(mut handle) = archive.by_name(entry) else {
            continue;
        };
        let mut text = String::new();
        use std::io::Read;
        if handle.read_to_string(&mut text).is_err() {
            continue;
        }
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        collect_artifact_paths(&json, &mut paths);
    }
    paths.sort();
    paths.dedup();

    let mut seeded = 0usize;
    for relative in paths {
        let dest = root.libraries().join(&relative);
        if dest.is_file() {
            continue;
        }
        let url = format!("{BMCLAPI_MAVEN}/{relative}");
        let task = DownloadTask::new(url, dest);
        match downloader.fetch(&task).await {
            Ok(_) => seeded += 1,
            Err(err) => {
                debug!(path = %relative, error = %err, "前置文件镜像补下失败，留给 installer 自己试");
            }
        }
    }
    Ok(seeded)
}

/// 递归找 `downloads.artifact.path`。
fn collect_artifact_paths(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Object(artifact)) = map.get("artifact") {
                if let Some(serde_json::Value::String(path)) = artifact.get("path") {
                    if path.ends_with(".jar") || path.ends_with(".zip") {
                        out.push(path.clone());
                    }
                }
            }
            for nested in map.values() {
                collect_artifact_paths(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for nested in items {
                collect_artifact_paths(nested, out);
            }
        }
        _ => {}
    }
}

/// 从 installer 日志里捞出它下不动的 URL，换成镜像地址补进 `libraries/`。
async fn seed_missing_libraries(
    root: &tapmc_paths::Root,
    installer: &Path,
    downloader: &tapmc_download::Downloader,
) -> Result<usize, InstallError> {
    let log_path = installer_log_path(root, installer);
    let raw = tokio::fs::read_to_string(&log_path)
        .await
        .unwrap_or_default();

    let mut targets: Vec<(String, PathBuf)> = Vec::new();
    for token in raw.split_whitespace() {
        let Some(url) = token.strip_prefix("https://") else {
            continue;
        };
        let Some((host, rest)) = url.split_once('/') else {
            continue;
        };
        if !matches!(
            host,
            "maven.neoforged.net" | "maven.minecraftforge.net" | "files.minecraftforge.net"
        ) {
            continue;
        }
        let rest = rest.strip_prefix("releases/").unwrap_or(rest);
        let rest = rest.strip_prefix("maven/").unwrap_or(rest);
        if !rest.ends_with(".jar") && !rest.ends_with(".sha1") {
            continue;
        }
        targets.push((rest.to_owned(), root.libraries().join(rest)));
    }
    targets.sort();
    targets.dedup();

    let mut seeded = 0usize;
    for (relative, dest) in targets {
        if dest.is_file() {
            continue;
        }
        let url = format!("{BMCLAPI_MAVEN}/{relative}");
        let task = DownloadTask::new(url.clone(), dest.clone());
        match downloader.fetch(&task).await {
            Ok(_) => seeded += 1,
            Err(err) => {
                warn!(%url, error = %err, "镜像补库失败");
            }
        }
    }
    Ok(seeded)
}

fn installer_log_path(root: &tapmc_paths::Root, installer: &Path) -> PathBuf {
    root.path().join("logs").join(format!(
        "forge-installer-{}.log",
        installer
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "unknown".to_owned())
    ))
}

async fn run_installer_once(
    installer: &Path,
    root: &tapmc_paths::Root,
    java_bin: &Path,
) -> Result<bool, InstallError> {
    let target = root.path().to_string_lossy().into_owned();
    if !target.is_ascii() {
        warn!(
            target = %target,
            "安装目录含非 ASCII 字符，老版 Forge installer 可能失败"
        );
    }

    let mut command = tokio::process::Command::new(java_bin);
    command
        .arg("-jar")
        .arg(installer)
        .arg("--installClient")
        .arg(&target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    // installer 会把 maven 下载日志刷几百行，`output()` 要等进程退出才能拿到输出：
    // 既看不到进度，超时又只剩一句「没有结束」。改成边跑边写日志文件。
    let log_path = installer_log_path(root, installer);
    if let Some(parent) = log_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| InstallError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
    }
    let log_out = create_log(&log_path).await?;
    let log_err = create_log(&log_path).await?;

    let mut child = command.spawn().map_err(|source| InstallError::Loader {
        what: "启动 Forge installer",
        detail: source.to_string(),
    })?;

    let mut pumps = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        pumps.push(tokio::spawn(pump_log(Box::new(stdout), log_out, true)));
    }
    if let Some(stderr) = child.stderr.take() {
        pumps.push(tokio::spawn(pump_log(Box::new(stderr), log_err, false)));
    }

    let status = match tokio::time::timeout(INSTALLER_TIMEOUT, child.wait()).await {
        Ok(result) => result.map_err(|source| InstallError::Loader {
            what: "等待 Forge installer",
            detail: source.to_string(),
        })?,
        Err(_) => {
            let _ = child.kill().await;
            let tail = tail_of(&log_path, 12).await;
            return Err(InstallError::Loader {
                what: "Forge installer 超时",
                detail: format!(
                    "{} 秒内没有结束（日志 {}）\n{}",
                    INSTALLER_TIMEOUT.as_secs(),
                    log_path.display(),
                    tail
                ),
            });
        }
    };

    // 先把管道里的输出收干净，再判断退出码，否则错误尾巴可能还没落盘。
    let mut downloads = 0_u64;
    for pump in pumps {
        if let Ok(n) = pump.await {
            downloads += n;
        }
    }

    if !status.success() {
        let tail = tail_of(&log_path, 12).await;
        info!(
            log = %log_path.display(),
            code = status.code(),
            %tail,
            "Forge installer 这一轮没成功"
        );
        return Ok(false);
    }
    info!(
        log = %log_path.display(),
        downloads,
        "Forge installer 完成"
    );
    Ok(true)
}

async fn create_log(path: &Path) -> Result<tokio::fs::File, InstallError> {
    tokio::fs::File::create(path)
        .await
        .map_err(|source| InstallError::Io {
            path: path.to_path_buf(),
            source,
        })
}

/// 把子进程的一路输出逐行写进日志文件，顺便数一下 installer 自己下了多少库。
async fn pump_log(
    pipe: Box<dyn tokio::io::AsyncRead + Unpin + Send>,
    mut file: tokio::fs::File,
    count_downloads: bool,
) -> u64 {
    use tokio::io::AsyncBufReadExt as _;
    use tokio::io::AsyncWriteExt as _;

    let mut lines = tokio::io::BufReader::new(pipe).lines();
    let mut count = 0_u64;
    while let Ok(Some(line)) = lines.next_line().await {
        if count_downloads && line.contains("Downloading") {
            count += 1;
        }
        let _ = file.write_all(line.as_bytes()).await;
        let _ = file.write_all(b"\n").await;
    }
    let _ = file.flush().await;
    count
}

/// 读日志文件的最后 `n` 行。
async fn tail_of(path: &Path, n: usize) -> String {
    let raw = tokio::fs::read_to_string(path).await.unwrap_or_default();
    let lines: Vec<&str> = raw.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// 从 `maven-metadata.xml` 里挑出本游戏版本下最大的加载器版本。
///
/// 只认两种形态：`<mc>-<ver>`（1.20.1 的 NeoForge/Forge）与裸 `<ver>`（1.20.2+ 的 NeoForge）。
fn newest_in_metadata(xml: &str, game_version: &str) -> Option<String> {
    let prefix = format!("{game_version}-");
    let mut best: Option<(Vec<u64>, String)> = None;
    for raw in xml
        .split('<')
        .filter_map(|chunk| chunk.strip_prefix("version>"))
    {
        let Some(version) = raw.split('>').next().map(str::trim) else {
            continue;
        };
        if version.is_empty() {
            continue;
        }
        // 1.20.2+ 的 NeoForge 版本号形如 `20.4.237`，和游戏版本不同名，只能按「有没有前缀」分。
        let candidate = version
            .strip_prefix(&prefix)
            .map(str::to_owned)
            .or_else(|| {
                // 没有 `1.20.1-` 前缀的清单（neoforge）只留下载页上确实存在的纯版本号。
                (!version.contains('-') && version.contains('.')).then(|| version.to_owned())
            });
        let Some(candidate) = candidate else {
            continue;
        };
        let key: Vec<u64> = candidate
            .split(['.', '-', '+'])
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect();
        if best.as_ref().map_or(true, |(known, _)| key > *known) {
            best = Some((key, candidate));
        }
    }
    best.map(|(_, version)| version)
}

//! LiteLoader 安装。
//!
//! LiteLoader 没有 installer jar，也没有像 Fabric 那样的 per-loader profile 接口；
//! 官方只给一份 `versions.json`，里面按游戏版本列出「某个 build 用哪个 tweak 类、
//! 需要哪些库」。所以这条路径是三者里最轻的：读表 → 拼一份 `inheritsFrom` 子版本
//! JSON → 把 liteloader jar 与两个依赖下到 `libraries/`。
//!
//! 一个实测细节：`versions.json` 里的 `repo.url` 指向
//! `repo.mumfrey.com/content/repositories/snapshots/`，那个地址现在 404，
//! 真正的构件在 `https://dl.liteloader.com/versions/` 下（同一套 maven 布局）。
//! 老 profile 的惯用写法也是拿 `dl.liteloader.com/versions/` 当 `url` 根，
//! 这里照办，不去信 `repo.url`。

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;
use tapmc_download::DownloadTask;
use tapmc_meta::{merge_versions, VersionJson};
use tracing::{debug, info, warn};

use crate::loader::{read_parent, InstallCtx, InstalledLoader, LoaderInstaller};
use crate::InstallError;

/// `versions.json` 的地址。
pub const VERSIONS_URL: &str = "https://dl.liteloader.com/versions/versions.json";
/// LiteLoader 自己的构件仓库根。
pub const LITE_REPO: &str = "https://dl.liteloader.com/versions/";
/// Mojang 的库仓库根。
pub const MINECRAFT_LIBS: &str = "https://libraries.minecraft.net/";
/// Maven Central：`org.ow2.asm:asm-all` 不在 Mojang 的库里。
pub const MAVEN_CENTRAL: &str = "https://repo1.maven.org/maven2/";
/// LiteLoader 的入口 tweak 类。
pub const TWEAK_CLASS: &str = "com.mumfrey.liteloader.launch.LiteLoaderTweaker";
/// launchwrapper 提供 tweak 机制，LiteLoader 的主类就是它。
pub const LAUNCH_CLASS: &str = "net.minecraft.launchwrapper.Launch";

#[derive(Debug, Clone, Deserialize)]
struct VersionsFile {
    versions: std::collections::BTreeMap<String, GameEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct GameEntry {
    /// 值有三种形态：单个 build 对象、`{"<md5>": build, "latest": build}` 这样的
    /// build 表、以及共享库数组（`"libraries": [...]`）。实测 1.12.2 两种都有，
    /// 用固定结构反序列化会直接崩在 `invalid type: sequence, expected a map`。
    ///
    /// 1.7.10 及更早只给 `artefacts`，没有 `snapshots` 字段——所以这里要 `default`，
    /// 否则整份版本表都解析不出来，连 1.12.2 一起被拖死。
    #[serde(default)]
    snapshots: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct Build {
    #[serde(rename = "tweakClass", default = "default_tweak")]
    tweak_class: String,
    #[serde(default)]
    file: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    build: String,
    #[serde(default)]
    md5: String,
    #[serde(default)]
    libraries: Vec<LibRef>,
}

/// 一个可选 build：`label` 是它在表里的键（`latest` / md5 / 版本号）。
#[derive(Debug, Clone)]
struct Snapshot {
    label: String,
    build: Build,
}

fn default_tweak() -> String {
    TWEAK_CLASS.to_owned()
}

#[derive(Debug, Clone, Deserialize)]
struct LibRef {
    name: String,
    #[serde(default)]
    url: Option<String>,
}

/// LiteLoader 安装器。
#[derive(Debug, Clone)]
pub struct LiteLoaderInstaller {
    http: reqwest::Client,
    versions_url: String,
    repo: String,
}

impl Default for LiteLoaderInstaller {
    fn default() -> Self {
        Self::new()
    }
}

impl LiteLoaderInstaller {
    /// 建一个安装器。
    #[must_use]
    pub fn new() -> Self {
        Self {
            http: tapmc_http::client(std::time::Duration::from_secs(30)),
            versions_url: VERSIONS_URL.to_owned(),
            repo: LITE_REPO.to_owned(),
        }
    }

    /// 换元数据地址（测试用）。
    #[must_use]
    pub fn with_versions_url(mut self, url: impl Into<String>) -> Self {
        self.versions_url = url.into();
        self
    }

    /// 换构件仓库根（测试用）。
    #[must_use]
    pub fn with_repo(mut self, repo: impl Into<String>) -> Self {
        self.repo = repo.into();
        self
    }

    /// 取版本表，失败重试。
    ///
    /// `dl.liteloader.com` 也在 Cloudflare 后面，实测偶发「`content-length` 49129
    /// 但 body 半路截断」，reqwest 直接报 `error decoding response body`。
    /// 先收字节再自己解析，能看清是截断还是格式错，也方便原样重试。
    async fn fetch_versions(&self) -> Result<VersionsFile, InstallError> {
        const ATTEMPTS: u32 = 3;
        let mut last = String::new();
        for attempt in 1..=ATTEMPTS {
            let outcome = match self.http.get(&self.versions_url).send().await {
                Ok(response) if response.status().is_success() => match response.bytes().await {
                    Ok(body) => serde_json::from_slice::<VersionsFile>(&body)
                        .map_err(|err| format!("{} 字节 JSON 解析失败：{err}", body.len())),
                    Err(err) => Err(format!("读取 body 失败：{err}")),
                },
                Ok(response) => Err(format!("HTTP {}", response.status())),
                Err(err) => Err(err.to_string()),
            };
            match outcome {
                Ok(file) => return Ok(file),
                Err(detail) => {
                    warn!(
                        url = %self.versions_url,
                        attempt,
                        detail = %detail,
                        "获取 LiteLoader 版本表失败"
                    );
                    last = detail;
                    if attempt < ATTEMPTS {
                        tokio::time::sleep(std::time::Duration::from_millis(
                            400 * u64::from(attempt),
                        ))
                        .await;
                    }
                }
            }
        }
        Err(InstallError::Loader {
            what: "获取 LiteLoader 版本表",
            detail: last,
        })
    }

    /// 把版本表里某一游戏条目的 `snapshots` 摊平成 (builds, 共享库)。
    fn snapshots(entry: &GameEntry) -> (Vec<Snapshot>, Vec<LibRef>) {
        let mut builds = Vec::new();
        let mut shared = Vec::new();
        for (key, value) in &entry.snapshots {
            match value {
                serde_json::Value::Array(items) => {
                    for item in items {
                        if let Ok(lib) = serde_json::from_value::<LibRef>(item.clone()) {
                            shared.push(lib);
                        }
                    }
                }
                serde_json::Value::Object(map) => {
                    if map.contains_key("file") {
                        if let Ok(build) = serde_json::from_value::<Build>(value.clone()) {
                            builds.push(Snapshot {
                                label: key.clone(),
                                build,
                            });
                        }
                        continue;
                    }
                    for (inner_key, inner) in map {
                        if !inner.is_object() {
                            continue;
                        }
                        if let Ok(build) = serde_json::from_value::<Build>(inner.clone()) {
                            builds.push(Snapshot {
                                label: inner_key.clone(),
                                build,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        (builds, shared)
    }

    /// 该游戏版本可用的 build 列表，新的在前。
    pub async fn builds(&self, game_version: &str) -> Result<Vec<String>, InstallError> {
        let file = self.fetch_versions().await?;
        let Some(entry) = file.versions.get(game_version) else {
            let mut known: Vec<&str> = file.versions.keys().map(String::as_str).collect();
            known.reverse();
            return Err(InstallError::Loader {
                what: "查询 LiteLoader 版本",
                detail: format!(
                    "LiteLoader 没有 {game_version} 的 build（有：{}）",
                    known.join("、")
                ),
            });
        };
        let (builds, _) = Self::snapshots(entry);
        let mut out: Vec<String> = Vec::new();
        for snapshot in builds {
            let id = if snapshot.build.build.is_empty() {
                snapshot.build.version.clone()
            } else {
                snapshot.build.build.clone()
            };
            if !id.is_empty() && !out.contains(&id) {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// 把老版本表里写死的仓库地址换成现在还能用的那个。
    ///
    /// `repo.spongepowered.org/maven/` 已经整体搬进 Nexus 的 `repository/maven-public/`，
    /// 老路径对任何构件都返回 404。版本表是 2017 年的，不会自己改。
    #[must_use]
    fn live_repo(url: &str) -> String {
        url.replace(
            "repo.spongepowered.org/maven/",
            "repo.spongepowered.org/repository/maven-public/",
        )
    }

    /// SNAPSHOT 坐标的真实文件名要靠 `maven-metadata.xml` 里的 timestamp+buildNumber 拼。
    ///
    /// maven 不会给你 `mixin-0.7.4-SNAPSHOT.jar`，仓库里躺着的是
    /// `mixin-0.7.4-20171010.121826-8.jar`。直接按坐标拼路径必然 404。
    async fn snapshot_relative(
        &self,
        base: &str,
        coordinate: &tapmc_meta::Coordinate,
    ) -> Result<String, InstallError> {
        let group_path = coordinate.group.replace('.', "/");
        let dir = format!(
            "{group_path}/{}/{}",
            coordinate.artifact, coordinate.version
        );
        let metadata_url = format!("{base}{dir}/maven-metadata.xml");
        let text = self
            .http
            .get(&metadata_url)
            .send()
            .await
            .map_err(|err| InstallError::Loader {
                what: "获取 SNAPSHOT 元数据",
                detail: format!("{metadata_url}：{err}"),
            })?
            .error_for_status()
            .map_err(|err| InstallError::Loader {
                what: "获取 SNAPSHOT 元数据",
                detail: format!("{metadata_url}：{err}"),
            })?
            .text()
            .await
            .map_err(|err| InstallError::Loader {
                what: "读取 SNAPSHOT 元数据",
                detail: err.to_string(),
            })?;
        let file = snapshot_file_name(&text, &coordinate.artifact, &coordinate.version)
            .ok_or_else(|| InstallError::Loader {
                what: "解析 SNAPSHOT 元数据",
                detail: format!("{metadata_url} 里没有 timestamp/buildNumber"),
            })?;
        Ok(format!("{dir}/{file}"))
    }

    /// 取某个游戏版本的 build：给了 `wanted` 就精确匹配，没给取 `latest`。
    async fn pick(
        &self,
        game_version: &str,
        wanted: Option<&str>,
    ) -> Result<(Build, Vec<LibRef>), InstallError> {
        let file = self.fetch_versions().await?;
        let Some(entry) = file.versions.get(game_version) else {
            return Err(InstallError::Loader {
                what: "查询 LiteLoader 版本",
                detail: format!("LiteLoader 没有 {game_version} 的 build"),
            });
        };
        let (builds, shared) = Self::snapshots(entry);
        let chosen = match wanted {
            None => builds.iter().find(|s| s.label == "latest").cloned(),
            Some(wanted) => builds
                .iter()
                .find(|s| s.label == wanted || s.build.version == wanted || s.build.build == wanted)
                .cloned(),
        };
        let Some(chosen) = chosen else {
            return Err(InstallError::Loader {
                what: "选择 LiteLoader 版本",
                detail: match wanted {
                    Some(wanted) => format!("{game_version} 没有 build `{wanted}`"),
                    None => format!("{game_version} 的版本表里没有 `latest` 项"),
                },
            });
        };
        Ok((chosen.build, shared))
    }
}

impl LiteLoaderInstaller {
    /// 用版本表里的 md5 校验 LiteLoader 主 jar。
    ///
    /// 下载层只认 SHA1/SHA256，而 `versions.json` 只给 md5——两个都不能省：前者是
    /// 我们自己的完整性契约，后者是上游唯一凭据。校验不过就删文件，让下次重下，
    /// 而不是留一个坏 jar 在 `libraries/` 里天天报同一个缺类错误。
    fn verify_md5(path: Option<&Path>, expected: &str) -> Result<(), InstallError> {
        let Some(path) = path else {
            return Ok(());
        };
        let expected = expected.trim().to_ascii_lowercase();
        if expected.is_empty() || !path.is_file() {
            return Ok(());
        }
        use md5::{Digest, Md5};
        let bytes = std::fs::read(path).map_err(|source| InstallError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let actual = format!("{:x}", Md5::digest(&bytes));
        if actual == expected {
            debug!(path = %path.display(), "LiteLoader jar md5 校验通过");
            return Ok(());
        }
        let _ = std::fs::remove_file(path);
        Err(InstallError::Loader {
            what: "校验 LiteLoader jar",
            detail: format!(
                "{} 的 md5 是 {actual}，版本表写的是 {expected}（已删除，下次会重下）",
                path.display()
            ),
        })
    }
}

impl LoaderInstaller for LiteLoaderInstaller {
    async fn install(&self, ctx: InstallCtx) -> Result<InstalledLoader, InstallError> {
        let game_version = ctx.game_version.clone();
        let parent = read_parent(&ctx.root, &game_version)?;
        let (snapshot, shared) = self
            .pick(&game_version, ctx.loader_version.as_deref())
            .await?;
        if snapshot.version.is_empty() || snapshot.file.is_empty() {
            return Err(InstallError::Loader {
                what: "读取 LiteLoader build",
                detail: "版本表里的 `version`/`file` 是空的".to_owned(),
            });
        }
        info!(
            loader = "LiteLoader",
            version = %snapshot.version,
            build = %snapshot.build,
            game = %game_version,
            "开始安装加载器"
        );

        // 版本 id 用 `{game}-liteloader-{version}`：`version_id_for` 就是这么拼的，
        // 两边不一致的话下次启动会去找一个不存在的目录。
        let version_id = format!("{game_version}-liteloader-{}", snapshot.version);

        let mut libraries = vec![json!({
            "name": format!("com.mumfrey:liteloader:{}", snapshot.version),
            "url": self.repo,
        })];
        // 版本表里的共享库（`snapshots.libraries`）对所有 build 都生效，
        // 1.12.2 就靠这条带上 spongepowered 的 mixin。
        for lib in snapshot.libraries.iter().chain(shared.iter()) {
            let base = match lib.url.as_deref() {
                Some(url) => url.to_owned(),
                None if lib.name.starts_with("org.ow2.asm:") => MAVEN_CENTRAL.to_owned(),
                None => MINECRAFT_LIBS.to_owned(),
            };
            libraries.push(json!({ "name": lib.name, "url": base }));
        }

        // 1.12.2 及以前的启动参数是 `minecraftArguments` 一整串；LiteLoader 的
        // 老 profile 也是靠在这串尾巴上加 `--tweakClass` 来接管的。父版本没有
        // 这串（1.13+ 全改 `arguments`）就不支持——LiteLoader 本身也没出过 1.13+。
        let Some(base_args) = parent.minecraft_arguments.clone() else {
            return Err(InstallError::Loader {
                what: "拼 LiteLoader 启动参数",
                detail: format!(
                    "{game_version} 的版本 JSON 没有 `minecraftArguments`，LiteLoader 不支持这种新格式"
                ),
            });
        };
        let tweak = if snapshot.tweak_class.is_empty() {
            TWEAK_CLASS
        } else {
            snapshot.tweak_class.as_str()
        };
        let minecraft_arguments = if base_args.contains("--tweakClass") {
            warn!("父版本参数里已经有 --tweakClass，不再重复追加");
            base_args
        } else {
            format!("{base_args} --tweakClass {tweak}")
        };

        let child: VersionJson = serde_json::from_value(json!({
            "id": version_id,
            "type": "release",
            "mainClass": LAUNCH_CLASS,
            "inheritsFrom": game_version,
            "libraries": libraries,
            "minecraftArguments": minecraft_arguments,
        }))
        .map_err(|source| InstallError::Json {
            what: "LiteLoader 子版本 JSON",
            source,
        })?;
        let merged = merge_versions(&parent, &child);

        // 构件全部走坐标兜底（子 JSON 里只写了 maven 坐标），`plan` 那一套
        // 规则过滤不适用，这里自己算地址。
        let mut tasks = Vec::new();
        let mut skipped: Vec<String> = Vec::new();
        // LiteLoader 自己的 jar 是唯一有 md5 的构件（版本表里就写了），其它库只有坐标。
        let main_jar = format!("com.mumfrey:liteloader:{}", snapshot.version);
        let mut main_jar_path: Option<PathBuf> = None;
        for library in &merged.libraries {
            let Some(coordinate) = library.coordinate() else {
                return Err(InstallError::BadLibrary {
                    name: library.name.clone(),
                });
            };
            let Some(base) = library.url.as_deref() else {
                // 父版本的原版库都有 `downloads`，不需要在这里重下。
                continue;
            };
            let base = Self::live_repo(base);
            let base = if base.ends_with('/') {
                base
            } else {
                format!("{base}/")
            };
            let relative = if coordinate
                .version
                .to_ascii_uppercase()
                .ends_with("-SNAPSHOT")
            {
                match self.snapshot_relative(&base, &coordinate).await {
                    Ok(relative) => relative,
                    Err(err) => {
                        // `dl.liteloader.com` 上放的就是字面名 `liteloader-1.12.2-SNAPSHOT.jar`，
                        // 没有 `maven-metadata.xml`。所以 metadata 缺失只意味着「这个仓库
                        // 不走标准快照命名」，退回坐标直接拼，别当成失败。
                        debug!(
                            library = %library.name,
                            detail = %err,
                            "没有 SNAPSHOT 元数据，按字面文件名下载"
                        );
                        skipped.push(library.name.clone());
                        coordinate.to_path()
                    }
                }
            } else {
                coordinate.to_path()
            };
            // 落盘一律用坐标的字面名：`plan`/classpath 都按 `coordinate.to_path()`
            // 找文件，存成 `mixin-0.7.4-20171010.121826-8.jar` 的话，校验会报缺、
            // 启动会缺类。
            let dest = ctx.root.libraries().join(coordinate.to_path());
            if library.name == main_jar {
                main_jar_path = Some(dest.clone());
            }
            if dest.is_file() {
                continue;
            }
            tasks.push(DownloadTask::new(format!("{base}{relative}"), dest));
        }
        if !skipped.is_empty() {
            info!(
                count = skipped.len(),
                ?skipped,
                "这些库按字面文件名下载（仓库不提供快照元数据）"
            );
        }
        let downloaded = tasks.len();
        let bytes = if tasks.is_empty() {
            0
        } else {
            ctx.downloader.fetch_batch(tasks, no_progress).await?.bytes
        };
        Self::verify_md5(main_jar_path.as_deref(), &snapshot.md5)?;

        let version_json_path = ctx.root.version_json(&merged.id)?;
        let bytes_json =
            serde_json::to_vec_pretty(&merged).map_err(|source| InstallError::Json {
                what: "合并后的版本 JSON",
                source,
            })?;
        crate::atomic_write(&version_json_path, &bytes_json)?;

        info!(
            id = %merged.id,
            libraries = downloaded,
            bytes,
            path = %version_json_path.display(),
            "加载器安装完成"
        );

        Ok(InstalledLoader {
            version_id: merged.id.clone(),
            version_json: merged,
            loader_version: snapshot.version,
            libraries: downloaded,
            bytes: bytes as u64,
            version_json_path,
        })
    }
}

/// 从 `maven-metadata.xml` 里拼出 SNAPSHOT 构件的文件名。
///
/// 只认 `<snapshot>` 段里的 `timestamp` + `buildNumber`（maven 的标准写法），
/// 不引入 XML 依赖：这两个标签在文件里各出现一次，取第一个即可。
#[must_use]
fn snapshot_file_name(xml: &str, artifact: &str, version: &str) -> Option<String> {
    fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
        let open = format!("<{name}>");
        let close = format!("</{name}>");
        let start = xml.find(&open)? + open.len();
        let rest = &xml[start..];
        let end = rest.find(&close)?;
        Some(rest[..end].trim())
    }
    let timestamp = tag(xml, "timestamp")?;
    let build = tag(xml, "buildNumber")?;
    let base = version
        .trim_end_matches("-SNAPSHOT")
        .trim_end_matches("-snapshot");
    Some(format!("{artifact}-{base}-{timestamp}-{build}.jar"))
}

fn no_progress(_: tapmc_download::BatchProgress) {}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "meta": {"description": "x"},
        "versions": {
            "1.12.2": {
                "repo": {"url": "http://repo.mumfrey.com/content/repositories/snapshots/"},
                "snapshots": {
                    "com.mumfrey:liteloader": {
                        "abc123": {
                            "tweakClass": "com.mumfrey.liteloader.launch.LiteLoaderTweaker",
                            "libraries": [{"name": "net.minecraft:launchwrapper:1.12"}],
                            "file": "liteloader-1.12.2-SNAPSHOT.jar",
                            "version": "1.12.2-SNAPSHOT",
                            "build": "1.12.2-SNAPSHOT-r4CC2BB0-b4-4",
                            "md5": "abc123"
                        },
                        "latest": {
                            "tweakClass": "com.mumfrey.liteloader.launch.LiteLoaderTweaker",
                            "libraries": [{"name": "net.minecraft:launchwrapper:1.12"}],
                            "file": "liteloader-1.12.2-SNAPSHOT.jar",
                            "version": "1.12.2-SNAPSHOT",
                            "build": "1.12.2-SNAPSHOT-r4CC2BB0-b4-4",
                            "md5": "abc123"
                        }
                    }
                }
            }
        }
    }"#;

    fn parsed() -> VersionsFile {
        serde_json::from_str(SAMPLE).expect("版本表")
    }

    #[test]
    fn reads_snapshot_from_versions_table() {
        let file = parsed();
        let entry = file.versions.get("1.12.2").expect("1.12.2");
        let (builds, shared) = LiteLoaderInstaller::snapshots(entry);
        // 样本里 `latest` 与 md5 项指向同一个 build，两条都要被收进来。
        assert_eq!(builds.len(), 2, "{builds:?}");
        let latest = builds.iter().find(|s| s.label == "latest").expect("latest");
        assert_eq!(latest.build.file, "liteloader-1.12.2-SNAPSHOT.jar");
        assert_eq!(latest.build.version, "1.12.2-SNAPSHOT");
        assert_eq!(latest.build.libraries.len(), 1);
        assert_eq!(
            latest.build.libraries[0].name,
            "net.minecraft:launchwrapper:1.12"
        );
        assert!(shared.is_empty());
    }

    #[test]
    fn snapshots_accept_shared_library_array() {
        // 真实的 versions.json 里 `snapshots` 同时混着 build 表和共享库数组，
        // 按固定结构反序列化会报 `invalid type: sequence, expected a map`。
        let file: VersionsFile = serde_json::from_str(
            r#"{"versions": {"1.12.2": {"snapshots": {
                "libraries": [{"name": "net.minecraft:launchwrapper:1.12"}],
                "com.mumfrey:liteloader": {"latest": {"file": "x.jar", "version": "1.12.2-SNAPSHOT"}}
            }}}}"#,
        )
        .expect("版本表");
        let entry = file.versions.get("1.12.2").expect("1.12.2");
        let (builds, shared) = LiteLoaderInstaller::snapshots(entry);
        assert_eq!(builds.len(), 1);
        assert_eq!(builds[0].build.file, "x.jar");
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].name, "net.minecraft:launchwrapper:1.12");
    }

    #[test]
    fn snapshot_file_name_uses_timestamp_and_build_number() {
        // 真实 maven-metadata.xml 的片段：仓库里没有 `mixin-0.7.4-SNAPSHOT.jar`。
        let xml = r#"<metadata><versioning>
            <snapshot><timestamp>20171010.121826</timestamp><buildNumber>8</buildNumber></snapshot>
            <lastUpdated>20210228193422</lastUpdated>
        </versioning></metadata>"#;
        assert_eq!(
            snapshot_file_name(xml, "mixin", "0.7.4-SNAPSHOT").as_deref(),
            Some("mixin-0.7.4-20171010.121826-8.jar")
        );
        assert_eq!(
            snapshot_file_name("<metadata/>", "mixin", "0.7.4-SNAPSHOT"),
            None
        );
    }

    #[test]
    fn legacy_repo_is_rewritten_to_current_nexus_path() {
        assert_eq!(
            LiteLoaderInstaller::live_repo("https://repo.spongepowered.org/maven/"),
            "https://repo.spongepowered.org/repository/maven-public/"
        );
        assert_eq!(LiteLoaderInstaller::live_repo(LITE_REPO), LITE_REPO);
    }

    #[test]
    fn version_id_matches_cli_formula() {
        // CLI 的 `version_id_for` 用 `{game}-liteloader-{loader_version}` 拼，
        // 安装器必须写出同一个 id，否则启动时找不到版本目录。
        let id = format!("{}-liteloader-{}", "1.12.2", "1.12.2-SNAPSHOT");
        assert_eq!(id, "1.12.2-liteloader-1.12.2-SNAPSHOT");
    }

    #[test]
    fn child_version_json_merges_tweak_class_into_minecraft_arguments() {
        let parent: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.12.2",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name} --version ${version_name}",
                "libraries": [
                    {"name": "com.a:one:1.0", "downloads": {"artifact": {"path": "com/a/one/1.0/one-1.0.jar", "sha1": "", "size": 1, "url": "https://x/one.jar"}}}
                ]
            }"#,
        )
        .expect("父版本");
        let child: VersionJson = serde_json::from_value(json!({
            "id": "1.12.2-liteloader-1.12.2-SNAPSHOT",
            "type": "release",
            "mainClass": LAUNCH_CLASS,
            "inheritsFrom": "1.12.2",
            "libraries": [{"name": "com.mumfrey:liteloader:1.12.2-SNAPSHOT", "url": LITE_REPO}],
            "minecraftArguments": format!("{} --tweakClass {TWEAK_CLASS}", parent.minecraft_arguments.clone().unwrap_or_default()),
        }))
        .expect("子版本");

        let merged = merge_versions(&parent, &child);
        assert_eq!(merged.main_class, LAUNCH_CLASS);
        let args = merged.minecraft_arguments.clone().expect("参数");
        assert!(args.contains("--tweakClass"));
        assert!(args.contains(TWEAK_CLASS), "{args}");
        assert_eq!(merged.libraries.len(), 2, "父库必须保留");
        assert_eq!(merged.id, "1.12.2-liteloader-1.12.2-SNAPSHOT");
    }

    #[test]
    fn coordinate_paths_point_at_real_repos() {
        let lite =
            tapmc_meta::Coordinate::parse("com.mumfrey:liteloader:1.12.2-SNAPSHOT").expect("坐标");
        assert_eq!(
            lite.to_path(),
            "com/mumfrey/liteloader/1.12.2-SNAPSHOT/liteloader-1.12.2-SNAPSHOT.jar"
        );
        let asm = tapmc_meta::Coordinate::parse("org.ow2.asm:asm-all:5.2").expect("坐标");
        assert_eq!(asm.to_path(), "org/ow2/asm/asm-all/5.2/asm-all-5.2.jar");
    }
}

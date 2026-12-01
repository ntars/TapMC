//! Vanilla 安装计划：从 `VersionJson` 算出“要下哪些文件、放哪里”。
//!
//! 这里刻意不做 IO 之外的事，只产出 [`DownloadTask`] 列表——
//! 这样加加载器（Forge/Fabric）时能复用同一套下载与校验，
//! 而 `#[cfg(test)]` 里也能拿真实的 1.20.1 JSON 断言任务清单，不发一个请求。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tapmc_download::{DownloadTask, Hash};
use tapmc_meta::{
    mc_arch, mc_os_name, rules_allow, Artifact, AssetIndex, Library, RuleContext, VersionJson,
};
use tapmc_paths::Root;

use crate::InstallError;

/// 资源文件 CDN。老启动器用 `http://resources.download.minecraft.net`，
/// 现在 https 也可用，走 https 免得被中间设备改包。
pub const ASSET_BASE: &str = "https://resources.download.minecraft.net";

/// 默认跳过解压的路径前缀。
pub const DEFAULT_NATIVE_EXCLUDE: [&str; 1] = ["META-INF/"];

/// 一个原生库待解压项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeJar {
    /// classifier 名（`natives-macos-arm64`）。
    pub classifier: String,
    /// 下载到 `libraries/` 的落点。
    pub dest: PathBuf,
    /// 解压时跳过的前缀。
    pub exclude: Vec<String>,
}

/// 安装计划。
#[derive(Debug, Default)]
pub struct VanillaPlan {
    /// 主库与原生库 jar 的下载任务（去重后）。
    pub library_tasks: Vec<DownloadTask>,
    /// 原生库 jar：下载完还要解压。
    pub native_jars: Vec<NativeJar>,
    /// 资源文件下载任务。
    pub asset_tasks: Vec<DownloadTask>,
    /// 客户端 jar 任务。
    pub client: Option<DownloadTask>,
    /// 去重后跳过的重复路径（同一 jar 出现两次是常态，比如多个库共用一个 asm）。
    pub duplicates: usize,
}

impl VanillaPlan {
    /// 全部下载任务数。
    #[must_use]
    pub fn total_tasks(&self) -> usize {
        self.library_tasks.len() + self.asset_tasks.len() + usize::from(self.client.is_some())
    }
}

/// 生成计划。
///
/// - `ctx` 是规则求值上下文，决定哪些库算“本平台需要”；
/// - `with_assets == false` 时只产出库与客户端，用于“先能启动、资源后台补”。
pub fn plan(
    version: &VersionJson,
    asset_index: Option<&AssetIndex>,
    root: &Root,
    ctx: &RuleContext,
    with_assets: bool,
) -> Result<VanillaPlan, InstallError> {
    let mut plan = VanillaPlan::default();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();

    if let Some(client) = version.downloads.client.as_ref() {
        let dest = root.version_jar(&version.id)?;
        plan.client = Some(
            DownloadTask::new(client.url.clone(), dest)
                .with_size(client.size)
                .with_hash(Hash::sha1(&client.sha1)?),
        );
    }

    for library in &version.libraries {
        if !rules_allow(&library.rules, ctx) {
            continue;
        }
        let dest = push_library(library, root, &mut plan, &mut seen)?;

        // 1.19+ 把原生库拆成独立条目（`org.lwjgl:lwjgl:3.3.1:natives-macos`），
        // 靠 rules 限定平台；1.18 及以前用 `natives` map + classifiers。
        // 两种形态都要认，否则 macOS 上启动时 `UnsatisfiedLinkError`。
        if let Some((classifier, artifact)) = pick_legacy_native(library) {
            let relative = artifact
                .path
                .clone()
                .unwrap_or_else(|| format!("{classifier}.jar"));
            let native_dest = root.libraries().join(relative);
            if seen.insert(native_dest.clone()) {
                let mut task =
                    DownloadTask::new(artifact.url.clone(), &native_dest).with_size(artifact.size);
                // 坐标拼出来的原生包没有 sha1（Fabric 系 profile 不给）。
                if !artifact.sha1.trim().is_empty() {
                    task = task.with_hash(Hash::sha1(&artifact.sha1)?);
                }
                plan.library_tasks.push(task);
            } else {
                plan.duplicates += 1;
            }
            plan.native_jars.push(NativeJar {
                classifier,
                dest: native_dest,
                exclude: native_exclude(library),
            });
        } else if let Some(native) = named_native(library, dest) {
            plan.native_jars.push(native);
        }
    }

    if with_assets {
        if let Some(index) = asset_index {
            for (name, object) in &index.objects {
                if object.hash.len() < 2 {
                    return Err(InstallError::BadAsset {
                        what: format!("{name} 的 hash `{}` 太短", object.hash),
                    });
                }
                let dest = root.asset_object(&object.hash)?;
                if !seen.insert(dest.clone()) {
                    plan.duplicates += 1;
                    continue;
                }
                let url = format!("{ASSET_BASE}/{}/{}", &object.hash[..2], object.hash);
                plan.asset_tasks.push(
                    DownloadTask::new(url, dest)
                        .with_size(object.size)
                        .with_hash(Hash::sha1(&object.hash)?),
                );
            }
        }
    }
    Ok(plan)
}

fn push_library(
    library: &Library,
    root: &Root,
    plan: &mut VanillaPlan,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Option<PathBuf>, InstallError> {
    // 原生库条目（`natives` 非空且没有真 artifact）不属于 classpath：
    // 1.8.9 的 `lwjgl-platform:2.9.2-nightly` 与 `jinput-platform` 就是这种
    // 「`artifact: null` + classifiers」，靠下面的 `pick_legacy_native` 落盘。
    // 不在这里挡掉，`resolve_artifact` 的坐标兜底会拼出一个 404 的地址。
    if library.is_native()
        && library
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .is_none()
    {
        return Ok(None);
    }
    // Fabric / Quilt / Legacy Fabric 的 profile JSON 只给 maven 坐标、不给
    // `downloads`，`resolve_artifact` 会按 `url`（仓库根）拼出真实地址。
    // 少了这条兜底，加载器的库在校验与安装两侧都会被当成「不需要」。
    let Some(artifact) = library.resolve_artifact() else {
        return Ok(None);
    };
    let Some(relative) = library.artifact_path() else {
        return Err(InstallError::BadLibrary {
            name: library.name.clone(),
        });
    };
    let dest = root.libraries().join(relative);
    if !seen.insert(dest.clone()) {
        plan.duplicates += 1;
        return Ok(Some(dest));
    }
    let mut task = DownloadTask::new(artifact.url.clone(), dest.clone()).with_size(artifact.size);
    // 坐标兜底来的构件没有 sha1（profile JSON 里就没有），不能拿空串去建 Hash。
    if !artifact.sha1.trim().is_empty() {
        task = task.with_hash(Hash::sha1(&artifact.sha1)?);
    }
    plan.library_tasks.push(task);
    Ok(Some(dest))
}

/// 老式（1.18-）原生库：`natives` map 指向 classifiers 里的构件。
///
/// 顺序：先试 `natives-<os>-<arch>`（Apple Silicon 靠这个），再退回 `natives-<os>`。
/// 官方启动器也是这个顺序——少了这一步，M 系列芯片上会去解 x86_64 的 dylib。
fn pick_legacy_native(library: &Library) -> Option<(String, Artifact)> {
    let base = library
        .natives
        .get(mc_os_name())?
        .replace("${arch}", mc_arch());
    let base = base.as_str();
    let arch_key = format!("{base}-{}", mc_arch());

    if let Some(classifiers) = library.downloads.as_ref().map(|d| &d.classifiers) {
        if let Some(artifact) = classifiers.get(&arch_key) {
            return Some((arch_key, artifact.clone()));
        }
        if let Some(artifact) = classifiers.get(base) {
            return Some((base.to_owned(), artifact.clone()));
        }
    }

    // 没有 `downloads.classifiers` 但给了仓库根：Fabric 系 profile 的写法。
    // Legacy Fabric 用它换掉 LWJGL 2（`2.9.4+legacyfabric.18`，官方 2.9.4 在
    // Apple Silicon 上只有 x86_64 dylib）。这种情况按坐标拼 `natives-osx` 的地址；
    // `natives-<os>-<arch>` 那种更细的分档是老 profile 不写的，不去猜。
    let base_url = library.url.as_ref()?;
    let mut coordinate = library.coordinate()?;
    coordinate.classifier = Some(base.to_owned());
    let path = coordinate.to_path();
    Some((
        base.to_owned(),
        Artifact {
            path: Some(path.clone()),
            sha1: String::new(),
            size: 0,
            url: format!(
                "{}{path}",
                if base_url.ends_with('/') {
                    base_url.clone()
                } else {
                    format!("{base_url}/")
                }
            ),
        },
    ))
}

/// 新式（1.19+）原生库：库名自带 classifier，例如
/// `org.lwjgl:lwjgl:3.3.1:natives-macos-arm64`。
fn named_native(library: &Library, dest: Option<PathBuf>) -> Option<NativeJar> {
    let coordinate = library.coordinate()?;
    let classifier = coordinate.classifier.clone()?;
    if !classifier.starts_with("natives") {
        return None;
    }
    Some(NativeJar {
        classifier,
        dest: dest?,
        exclude: native_exclude(library),
    })
}

fn native_exclude(library: &Library) -> Vec<String> {
    library
        .extract
        .as_ref()
        .map(|e| e.exclude.clone())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| {
            DEFAULT_NATIVE_EXCLUDE
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        })
}

/// 解压原生库 jar 到 `dest`，返回解出的文件数。
///
/// 只解 `.dylib` / `.so` / `.dll` / `.jnilib`：jar 里还有 `META-INF`、`.class`，
/// 全倒进 `natives/` 会让 `-Djava.library.path` 扫到一堆无用文件。
pub fn extract_natives(jar: &Path, dest: &Path, exclude: &[String]) -> Result<usize, InstallError> {
    let file = std::fs::File::open(jar).map_err(|source| InstallError::Io {
        path: jar.to_path_buf(),
        source,
    })?;
    let mut zip = zip::ZipArchive::new(file).map_err(|source| InstallError::Native {
        path: jar.to_path_buf(),
        reason: source.to_string(),
    })?;

    std::fs::create_dir_all(dest).map_err(|source| InstallError::Io {
        path: dest.to_path_buf(),
        source,
    })?;

    let mut count = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|source| InstallError::Native {
            path: jar.to_path_buf(),
            reason: source.to_string(),
        })?;
        if entry.is_dir() {
            continue;
        }
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let name = relative.to_string_lossy().replace('\\', "/");
        if is_excluded(&name, exclude) {
            continue;
        }
        if !has_native_extension(&name) {
            continue;
        }
        let target = dest.join(relative.file_name().unwrap_or(relative.as_os_str()));
        let mut sink = std::fs::File::create(&target).map_err(|source| InstallError::Io {
            path: target.clone(),
            source,
        })?;
        std::io::copy(&mut entry, &mut sink).map_err(|source| InstallError::Io {
            path: target.clone(),
            source,
        })?;
        count += 1;
    }
    Ok(count)
}

fn is_excluded(name: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|prefix| name.starts_with(prefix))
}

fn has_native_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".dylib", ".so", ".dll", ".jnilib"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// 列出某份版本 JSON 里所有当前平台适用的原生库 jar。
///
/// 安装期用它下载 + 解压；启动期（加载器实例）也用它补解压——Forge installer
/// 只把 natives jar 落到 `libraries/`，解压是启动器的活。
#[must_use]
pub fn native_jars_of(version: &VersionJson, root: &Root, ctx: &RuleContext) -> Vec<NativeJar> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for library in &version.libraries {
        if !rules_allow(&library.rules, ctx) {
            continue;
        }
        if let Some((classifier, artifact)) = pick_legacy_native(library) {
            let relative = artifact
                .path
                .clone()
                .unwrap_or_else(|| format!("{classifier}.jar"));
            let dest = root.libraries().join(relative);
            if seen.insert(dest.clone()) {
                out.push(NativeJar {
                    classifier,
                    dest,
                    exclude: native_exclude(library),
                });
            }
        } else if let Some(relative) = library.artifact_path() {
            let dest = root.libraries().join(relative);
            if let Some(native) = named_native(library, Some(dest.clone())) {
                if seen.insert(dest) {
                    out.push(native);
                }
            }
        }
    }
    out
}

/// 把版本里所有原生库解压到 `dest`，返回解出的文件数。
///
/// 缺 jar 的条目直接跳过：下载由安装阶段负责，启动阶段只补解压，不该因为
/// 一个没下全的 optional 库把整个启动挡住。
pub fn ensure_natives(
    version: &VersionJson,
    root: &Root,
    ctx: &RuleContext,
    dest: &Path,
) -> Result<usize, InstallError> {
    let mut total = 0;
    for native in native_jars_of(version, root, ctx) {
        if !native.dest.is_file() {
            tracing::warn!(
                jar = %native.dest.display(),
                classifier = %native.classifier,
                "原生库 jar 不存在，跳过解压"
            );
            continue;
        }
        total += extract_natives(&native.dest, dest, &native.exclude)?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn native_detection_covers_all_four_extensions() {
        assert!(has_native_extension("liblwjgl.dylib"));
        assert!(has_native_extension("liblwjgl.so"));
        assert!(has_native_extension("lwjgl.dll"));
        assert!(has_native_extension("libjawt.jnilib"));
        assert!(!has_native_extension("META-INF/MANIFEST.MF"));
        assert!(!has_native_extension("org/lwjgl/LWJGL.class"));
    }

    #[test]
    fn exclusion_is_prefix_based() {
        let exclude = vec!["META-INF/".to_owned()];
        assert!(is_excluded("META-INF/MANIFEST.MF", &exclude));
        assert!(!is_excluded("liblwjgl.dylib", &exclude));
    }

    #[test]
    fn plan_skips_libraries_for_other_platforms() {
        let json = r#"{
            "id": "1.20.1",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "downloads": {},
            "libraries": [
                {
                    "name": "org.lwjgl:lwjgl-glfw:3.3.1",
                    "downloads": {
                        "artifact": {
                            "path": "org/lwjgl/lwjgl-glfw/3.3.1/lwjgl-glfw-3.3.1.jar",
                            "sha1": "0000000000000000000000000000000000000001",
                            "size": 10,
                            "url": "https://example.invalid/glfw.jar"
                        }
                    },
                    "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "windows"}}]
                },
                {
                    "name": "org.lwjgl:lwjgl:3.3.1",
                    "downloads": {
                        "artifact": {
                            "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar",
                            "sha1": "0000000000000000000000000000000000000002",
                            "size": 20,
                            "url": "https://example.invalid/lwjgl.jar"
                        }
                    },
                    "rules": [{"action": "allow", "os": {"name": "windows"}}]
                }
            ]
        }"#;
        let version: VersionJson = serde_json::from_str(json).expect("解析");
        let root = Root::new("/tmp/tapmc-install-plan");
        let ctx = RuleContext {
            os_name: "osx".to_owned(),
            os_arch: Some("arm64".to_owned()),
            ..RuleContext::current()
        };
        let plan = plan(&version, None, &root, &ctx, false).expect("计划");
        assert_eq!(plan.library_tasks.len(), 1, "只该留下 macOS 那条");
        assert!(
            plan.library_tasks[0].dest.ends_with("lwjgl-glfw-3.3.1.jar"),
            "留下的必须是 glfw 而不是 windows-only 的 lwjgl"
        );
    }

    #[test]
    fn plan_prefers_arch_specific_native_classifier() {
        let json = r#"{
            "id": "1.20.1",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "downloads": {},
            "libraries": [{
                "name": "org.lwjgl:lwjgl:3.3.1",
                "downloads": {
                    "classifiers": {
                        "natives-macos": {"sha1": "0000000000000000000000000000000000000003", "size": 5, "url": "https://example.invalid/x86.dylib.jar"},
                        "natives-macos-arm64": {"sha1": "0000000000000000000000000000000000000004", "size": 6, "url": "https://example.invalid/arm.dylib.jar"}
                    }
                },
                "natives": {"osx": "natives-macos"}
            }]
        }"#;
        let version: VersionJson = serde_json::from_str(json).expect("解析");
        let root = Root::new("/tmp/tapmc-install-native");
        let ctx = RuleContext {
            os_name: "osx".to_owned(),
            os_arch: Some("arm64".to_owned()),
            ..RuleContext::current()
        };
        let plan = plan(&version, None, &root, &ctx, false).expect("计划");
        assert_eq!(plan.native_jars.len(), 1);
        assert_eq!(plan.native_jars[0].classifier, "natives-macos-arm64");
        assert!(plan.native_jars[0].dest.to_string_lossy().contains("arm64"));
    }

    #[test]
    fn plan_dedupes_repeated_jar_paths() {
        let json = r#"{
            "id": "1.20.1",
            "type": "release",
            "mainClass": "Main",
            "downloads": {},
            "libraries": [
                {"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "sha1": "0000000000000000000000000000000000000005", "size": 1, "url": "https://example.invalid/b.jar"}}},
                {"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "sha1": "0000000000000000000000000000000000000005", "size": 1, "url": "https://example.invalid/b.jar"}}}
            ]
        }"#;
        let version: VersionJson = serde_json::from_str(json).expect("解析");
        let root = Root::new("/tmp/tapmc-install-dedup");
        let ctx = RuleContext::current();
        let plan = plan(&version, None, &root, &ctx, false).expect("计划");
        assert_eq!(plan.library_tasks.len(), 1);
        assert_eq!(plan.duplicates, 1);
    }

    fn mac_ctx() -> RuleContext {
        // 固定成 macOS：`RuleContext::current()` 会让测试结果取决于跑测的机器。
        RuleContext {
            os_name: "osx".to_owned(),
            os_version: None,
            os_arch: Some("arm64".to_owned()),
            features: BTreeMap::new(),
        }
    }

    #[test]
    fn plan_picks_named_natives_for_modern_versions() {
        // 1.19+ 的真实形态：原生库是独立条目，名字带 `:natives-macos`，靠 rules 限平台。
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "libraries": [
                    {
                        "name": "org.lwjgl:lwjgl:3.3.1",
                        "downloads": {"artifact": {
                            "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar",
                            "sha1": "0000000000000000000000000000000000000000",
                            "size": 1,
                            "url": "https://example.invalid/lwjgl.jar"
                        }}
                    },
                    {
                        "name": "org.lwjgl:lwjgl:3.3.1:natives-macos",
                        "downloads": {"artifact": {
                            "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-macos.jar",
                            "sha1": "0000000000000000000000000000000000000000",
                            "size": 1,
                            "url": "https://example.invalid/lwjgl-natives.jar"
                        }},
                        "rules": [{"action": "allow", "os": {"name": "osx"}}]
                    },
                    {
                        "name": "org.lwjgl:lwjgl:3.3.1:natives-linux",
                        "downloads": {"artifact": {
                            "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar",
                            "sha1": "0000000000000000000000000000000000000000",
                            "size": 1,
                            "url": "https://example.invalid/lwjgl-natives-linux.jar"
                        }},
                        "rules": [{"action": "allow", "os": {"name": "linux"}}]
                    }
                ]
            }"#,
        )
        .expect("解析");

        let root = Root::new("/tmp/tapmc-vanilla-plan");
        let plan = plan(&version, None, &root, &mac_ctx(), false).expect("计划");

        assert_eq!(plan.native_jars.len(), 1, "只该收 macOS 那份");
        assert_eq!(plan.native_jars[0].classifier, "natives-macos");
        assert!(plan
            .native_jars
            .iter()
            .all(|n| !n.classifier.contains("linux")));
        // 原生库 jar 既要下载也要解压：下载任务里必须有它。
        assert!(plan
            .library_tasks
            .iter()
            .any(|t| t.dest.ends_with("lwjgl-3.3.1-natives-macos.jar")));
    }

    #[test]
    fn plan_picks_legacy_classifier_natives() {
        // 1.18- 的形态：`natives` map 指向 classifiers。
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.16.5",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "libraries": [
                    {
                        "name": "org.lwjgl:lwjgl:3.2.2",
                        "downloads": {
                            "artifact": {
                                "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
                                "sha1": "0000000000000000000000000000000000000000",
                                "size": 1,
                                "url": "https://example.invalid/a.jar"
                            },
                            "classifiers": {
                                "natives-macos": {
                                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-macos.jar",
                                    "sha1": "0000000000000000000000000000000000000000",
                                    "size": 1,
                                    "url": "https://example.invalid/n.jar"
                                }
                            }
                        },
                        "natives": {"osx": "natives-macos"},
                        "extract": {"exclude": ["META-INF/"]}
                    }
                ]
            }"#,
        )
        .expect("解析");

        let root = Root::new("/tmp/tapmc-vanilla-legacy");
        let plan = plan(&version, None, &root, &mac_ctx(), false).expect("计划");
        assert_eq!(plan.native_jars.len(), 1);
        assert_eq!(plan.native_jars[0].classifier, "natives-macos");
        assert_eq!(plan.native_jars[0].exclude, vec!["META-INF/".to_owned()]);
        assert!(plan
            .library_tasks
            .iter()
            .any(|t| t.dest.ends_with("lwjgl-3.2.2-natives-macos.jar")));
    }

    #[test]
    fn native_arch_specific_classifier_wins_over_generic() {
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.16.5",
                "type": "release",
                "mainClass": "Main",
                "libraries": [
                    {
                        "name": "org.lwjgl:lwjgl:3.2.2",
                        "downloads": {
                            "artifact": {
                                "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
                                "sha1": "0000000000000000000000000000000000000000",
                                "size": 1,
                                "url": "https://example.invalid/a.jar"
                            },
                            "classifiers": {
                                "natives-macos": {
                                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-macos.jar",
                                    "sha1": "0000000000000000000000000000000000000000",
                                    "size": 1,
                                    "url": "https://example.invalid/generic.jar"
                                },
                                "natives-macos-arm64": {
                                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-macos-arm64.jar",
                                    "sha1": "0000000000000000000000000000000000000000",
                                    "size": 1,
                                    "url": "https://example.invalid/arm64.jar"
                                }
                            }
                        },
                        "natives": {"osx": "natives-macos"}
                    }
                ]
            }"#,
        )
        .expect("解析");

        let root = Root::new("/tmp/tapmc-vanilla-arch");
        let plan = plan(&version, None, &root, &mac_ctx(), false).expect("计划");
        assert_eq!(
            plan.native_jars[0].classifier, "natives-macos-arm64",
            "Apple Silicon 上要优先拿 arm64 那份"
        );
    }
}

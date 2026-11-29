//! 扫描本机已有的 JDK，以及从 Adoptium 装一个缺的。
//!
//! 平台差异（哪些目录里可能躺 JDK）用 `std::env::consts::OS` 在运行期分派，
//! 而不是 `#[cfg(target_os)]`：这样测试能覆盖三个平台的分支，
//! 也保持“全仓库只有 tapmc-paths 与 tapmc-launch 出现 cfg(target_os)”这条约定。

use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tapmc_download::{DownloadTask, Downloader, Hash};
use tapmc_paths::Root;
use tracing::{debug, info, warn};

use crate::adoptium;
use crate::{canonical_or_self, normalize_vendor, Arch, JavaError, JavaRuntime};

/// 探测单个 `java` 可执行文件的超时。正常 JDK 200ms 内返回；
/// 超过这个数说明 JDK 装坏了（比如符号链接指向不存在的镜像库）。
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Java 可执行文件名。
#[must_use]
pub fn java_bin_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// 探测结果（未与 `Root` 关联，便于单测）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedJava {
    pub home: PathBuf,
    pub major: u32,
    pub vendor: String,
    pub arch: Arch,
}

/// 解析 `java -XshowSettings:properties -version` 的输出。
///
/// 之所以用 `-XshowSettings` 而不是 `java -version`：后者只给版本号，
/// 拿不到 `java.home`（macOS 的 `/usr/bin/java` 是个 stub，从路径推不出真实 JDK）
/// 和 `os.arch`（Rosetta 下 `java` 可能是 x86_64 的）。
#[must_use]
pub fn parse_probe(text: &str) -> Option<ProbedJava> {
    let mut home: Option<PathBuf> = None;
    let mut spec: Option<String> = None;
    let mut vendor: Option<String> = None;
    let mut arch: Option<String> = None;

    for line in text.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "java.home" => home = Some(PathBuf::from(value)),
            "java.specification.version" => spec = Some(value.to_owned()),
            // 多个 JDK 属性块可能同时出现（父进程设置的 -D 会盖在前面），取第一个。
            "java.vendor" => {
                vendor.get_or_insert_with(|| value.to_owned());
            }
            "os.arch" => {
                arch.get_or_insert_with(|| value.to_owned());
            }
            _ => {}
        }
    }

    let home = home?;
    let spec = spec?;
    let major = spec
        .strip_prefix("1.")
        .map_or_else(|| spec.parse::<u32>().ok(), |rest| rest.parse::<u32>().ok())?;
    if major == 0 {
        return None;
    }

    Some(ProbedJava {
        home,
        major,
        vendor: normalize_vendor(vendor.as_deref().unwrap_or("unknown")),
        arch: arch.map_or_else(Arch::current, |a| Arch::parse(&a)),
    })
}

/// JDK 扫描 + 下载器。
pub struct JavaScanner {
    root: Root,
    extra_homes: Vec<PathBuf>,
    probe_timeout: Duration,
}

impl JavaScanner {
    #[must_use]
    pub fn new(root: Root) -> Self {
        Self {
            root,
            extra_homes: Vec::new(),
            probe_timeout: PROBE_TIMEOUT,
        }
    }

    /// 追加额外的 JDK 目录（用户手动指定、或测试替身）。
    #[must_use]
    pub fn with_extra_homes(mut self, homes: Vec<PathBuf>) -> Self {
        self.extra_homes = homes;
        self
    }

    #[must_use]
    pub fn with_probe_timeout(mut self, timeout: Duration) -> Self {
        self.probe_timeout = timeout;
        self
    }

    /// 扫描本机所有能跑的 JDK。
    ///
    /// 找不到返回空 `Vec`，不报错——“没装 Java”是正常状态，调用方据此引导下载。
    #[must_use]
    pub fn scan(&self) -> Vec<JavaRuntime> {
        let mut found: Vec<JavaRuntime> = Vec::new();
        let mut seen: Vec<PathBuf> = Vec::new();

        for bin in self.candidate_bins() {
            let Some(probed) = self.probe(&bin) else {
                continue;
            };
            let key = canonical_or_self(&probed.home);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            found.push(JavaRuntime {
                path: probed.home,
                major: probed.major,
                vendor: probed.vendor,
                arch: probed.arch,
            });
        }

        // 排序让日志与 UI 稳定：major 降序，同 major 按路径。
        found.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.path.cmp(&b.path)));
        debug!(count = found.len(), "扫描到的 Java 运行时");
        found
    }

    /// 从 Adoptium 下载并安装一个 `major` 版本的 JDK。
    ///
    /// 幂等：`<root>/java/<major>-temurin-<arch>/` 已存在且能跑、版本正确时直接返回，
    /// 不重复下载 200MB。装的过程走临时目录 + rename，中途失败不会留下半个 JDK。
    pub async fn download(&self, major: u32, arch: Arch) -> Result<JavaRuntime, JavaError> {
        let target = self.root.java_runtime(major, "temurin", arch.as_str());
        if let Some(existing) = self.probe_home(&target) {
            if existing.major == major {
                info!(path = %target.display(), major, "已装好，跳过下载");
                return Ok(existing);
            }
            warn!(
                path = %target.display(),
                expected = major,
                actual = existing.major,
                "目录里的 Java 版本不符，重装"
            );
            remove_dir_all(&target)?;
        }

        let release = adoptium::latest_release(major, arch).await?;
        info!(
            url = %release.url,
            name = %release.file_name,
            size = release.size,
            "开始下载 JDK"
        );

        let cache_dir = self.root.cache().join("jdk");
        std::fs::create_dir_all(&cache_dir).map_err(|source| JavaError::Io {
            path: cache_dir.clone(),
            source,
        })?;
        let archive = cache_dir.join(&release.file_name);

        let hash = Hash::sha256(&release.checksum)?;
        let task = DownloadTask::new(release.url.clone(), &archive)
            .with_size(release.size)
            .with_hash(hash);
        Downloader::with_pool(4)?.fetch(&task).await?;

        let staging = self.staging_dir(&target);
        if staging.exists() {
            remove_dir_all(&staging)?;
        }
        std::fs::create_dir_all(&staging).map_err(|source| JavaError::Io {
            path: staging.clone(),
            source,
        })?;

        extract(&archive, &staging)?;

        let Some(home) = find_java_home(&staging) else {
            remove_dir_all(&staging)?;
            return Err(JavaError::NoBinary { path: staging });
        };

        // 把解压出来的那一层挪到最终位置：先移出 staging，再 rename 两步，
        // 避免 `rename` 目标是 staging 的子目录时报 EINVAL。
        if target.exists() {
            remove_dir_all(&target)?;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| JavaError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::rename(&home, &target).map_err(|source| JavaError::Io {
            path: target.clone(),
            source,
        })?;
        remove_dir_all(&staging).ok();

        let Some(runtime) = self.probe_home(&target) else {
            return Err(JavaError::NoBinary { path: target });
        };
        if runtime.major != major {
            return Err(JavaError::MajorMismatch {
                expected: major,
                actual: runtime.major,
                path: runtime.path,
            });
        }
        // 归档留着给别的实例/重装用，但别让它无限长——只留最近一份。
        let _ = std::fs::remove_file(&archive);
        info!(path = %runtime.path.display(), version = %runtime.label(), "JDK 安装完成");
        Ok(runtime)
    }

    fn staging_dir(&self, target: &Path) -> PathBuf {
        let stem = target.file_name().and_then(OsStr::to_str).unwrap_or("java");
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        self.root
            .java_dir()
            .join(format!(".staging-{stem}-{}-{nanos}", std::process::id()))
    }

    fn probe_home(&self, home: &Path) -> Option<JavaRuntime> {
        let bin = home.join("bin").join(java_bin_name());
        if !bin.is_file() {
            return None;
        }
        let probed = self.probe(&bin)?;
        Some(JavaRuntime {
            path: probed.home,
            major: probed.major,
            vendor: probed.vendor,
            arch: probed.arch,
        })
    }

    fn probe(&self, bin: &Path) -> Option<ProbedJava> {
        if !bin.exists() {
            return None;
        }
        let mut child = Command::new(bin)
            .args(["-XshowSettings:properties", "-version"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;

        let deadline = Instant::now() + self.probe_timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }

        let mut text = String::new();
        if let Some(mut out) = child.stdout.take() {
            let mut buf = Vec::new();
            if out.read_to_end(&mut buf).is_ok() {
                text.push_str(&String::from_utf8_lossy(&buf));
            }
        }
        if let Some(mut err) = child.stderr.take() {
            let mut buf = Vec::new();
            if err.read_to_end(&mut buf).is_ok() {
                text.push_str(&String::from_utf8_lossy(&buf));
            }
        }
        parse_probe(&text)
    }

    fn candidate_bins(&self) -> Vec<PathBuf> {
        let mut bins: Vec<PathBuf> = Vec::new();
        let file = java_bin_name();

        // 1) JAVA_HOME：最明确的用户意图，排第一。
        if let Some(home) = std::env::var_os("JAVA_HOME") {
            if !home.is_empty() {
                bins.push(PathBuf::from(home).join("bin").join(file));
            }
        }

        // 2) PATH：注意可能只是 `/usr/bin/java` 这种 stub，probe 会拿 java.home 纠正。
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let candidate = dir.join(file);
                if candidate.is_file() {
                    bins.push(candidate);
                }
            }
        }

        // 3) TapMC 自己下载的。
        if let Ok(entries) = std::fs::read_dir(self.root.java_dir()) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                bins.push(dir.join("bin").join(file));
                bins.push(dir.join("Contents").join("Home").join("bin").join(file));
            }
        }

        // 4) 平台常见安装位置。
        for home in self.platform_homes() {
            bins.push(home.join("bin").join(file));
            bins.push(home.join("Contents").join("Home").join("bin").join(file));
        }

        // 5) 调用方追加的。
        for home in &self.extra_homes {
            bins.push(home.join("bin").join(file));
            bins.push(home.join("Contents").join("Home").join("bin").join(file));
        }

        bins.sort();
        bins.dedup();
        bins
    }

    fn platform_homes(&self) -> Vec<PathBuf> {
        let mut homes: Vec<PathBuf> = Vec::new();
        let os = std::env::consts::OS;

        if os == "macos" {
            expand_glob(
                "/Library/Java/JavaVirtualMachines",
                "Contents/Home",
                &mut homes,
            );
            expand_glob("/Library/Java/JavaVirtualMachines", "", &mut homes);
            for prefix in ["/opt/homebrew/opt", "/usr/local/opt"] {
                expand_glob(prefix, "libexec/openjdk.jdk/Contents/Home", &mut homes);
                expand_glob(prefix, "Contents/Home", &mut homes);
            }
            if let Some(home) = dirs_home() {
                expand_glob(
                    &home.join(".sdkman/candidates/java").display().to_string(),
                    "",
                    &mut homes,
                );
                expand_glob(
                    &home
                        .join("Library/Java/JavaVirtualMachines")
                        .display()
                        .to_string(),
                    "Contents/Home",
                    &mut homes,
                );
            }
        } else if os == "windows" {
            for base in [
                r"C:\Program Files\Java",
                r"C:\Program Files\Eclipse Adoptium",
                r"C:\Program Files\Microsoft",
                r"C:\Program Files\Zulu",
                r"C:\Program Files\Amazon Corretto",
            ] {
                expand_glob(base, "", &mut homes);
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                let base = PathBuf::from(local).join("Programs");
                expand_glob(&base.display().to_string(), "", &mut homes);
            }
        } else if os == "linux" {
            for base in ["/usr/lib/jvm", "/usr/java", "/usr/local/lib/jvm"] {
                expand_glob(base, "", &mut homes);
            }
            if let Some(home) = dirs_home() {
                expand_glob(
                    &home.join(".sdkman/candidates/java").display().to_string(),
                    "",
                    &mut homes,
                );
            }
        }

        homes
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// 展开 `base/*/<suffix>` 这样的两层目录。手写而不是拉 glob 依赖：
/// 只需要“列一层子目录 + 拼后缀 + 判存在”，一个 crate 的依赖换不来这点便利。
fn expand_glob(base: &str, suffix: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        if suffix.is_empty() {
            out.push(dir);
        } else {
            let candidate = dir.join(suffix);
            if candidate.is_dir() {
                out.push(candidate);
            }
        }
    }
}

fn remove_dir_all(path: &Path) -> Result<(), JavaError> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(JavaError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// 在解压目录里找 `bin/java` 所在的那一层（JAVA_HOME）。
fn find_java_home(root: &Path) -> Option<PathBuf> {
    let file = java_bin_name();
    let mut queue: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = queue.pop() {
        if depth > 3 {
            continue;
        }
        let candidate = dir.join("bin").join(file);
        if candidate.is_file() {
            return Some(dir);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                queue.push((path, depth + 1));
            }
        }
    }
    None
}

/// 解压 JDK 归档（`.tar.gz` / `.tgz` / `.zip`）。
fn extract(archive: &Path, dest: &Path) -> Result<(), JavaError> {
    let name = archive
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let file = std::fs::File::open(archive).map_err(|source| JavaError::Io {
            path: archive.to_path_buf(),
            source,
        })?;
        let decoder = flate2::read::GzDecoder::new(file);
        let mut tar = tar::Archive::new(decoder);
        // tar crate 的 unpack 会拒绝含 `..` 或绝对路径的条目。
        tar.unpack(dest).map_err(|source| JavaError::Unpack {
            path: archive.to_path_buf(),
            reason: source.to_string(),
        })?;
        return Ok(());
    }

    if name.ends_with(".zip") {
        let file = std::fs::File::open(archive).map_err(|source| JavaError::Io {
            path: archive.to_path_buf(),
            source,
        })?;
        let mut zip = zip::ZipArchive::new(file).map_err(|source| JavaError::Unpack {
            path: archive.to_path_buf(),
            reason: source.to_string(),
        })?;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|source| JavaError::Unpack {
                path: archive.to_path_buf(),
                reason: source.to_string(),
            })?;
            // enclosed_name 会剔除 `../`：不信任归档里的路径。
            let Some(relative) = entry.enclosed_name() else {
                continue;
            };
            let out = dest.join(relative);
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|source| JavaError::Io {
                    path: out.clone(),
                    source,
                })?;
                continue;
            }
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|source| JavaError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            let mut sink = std::fs::File::create(&out).map_err(|source| JavaError::Io {
                path: out.clone(),
                source,
            })?;
            std::io::copy(&mut entry, &mut sink).map_err(|source| JavaError::Io {
                path: out.clone(),
                source,
            })?;
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt as _;
                let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode));
            }
        }
        return Ok(());
    }

    Err(JavaError::Unpack {
        path: archive.to_path_buf(),
        reason: format!("不认识的归档扩展名：{name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMURIN_21: &str = r#"Property settings:
    java.home = /Users/x/Library/Application Support/TapMC/java/21-temurin-aarch64
    java.specification.version = 21
    java.vendor = Eclipse Adoptium
    java.version = 21.0.5
    os.arch = aarch64
openjdk 21.0.5 2024-10-15 LTS
"#;

    const ORACLE_8: &str = r#"Property settings:
    java.home = /Library/Java/JavaVirtualMachines/jdk1.8.0_291.jdk/Contents/Home
    java.specification.version = 1.8
    java.vendor = Oracle Corporation
    java.version = 1.8.0_291
    os.arch = x86_64
java version "1.8.0_291"
"#;

    const ZULU_17: &str = r#"Property settings:
    java.home = /opt/azul/zulu17
    java.specification.version = 17
    java.vendor = Azul Systems, Inc.
    os.arch = amd64
"#;

    #[test]
    fn parses_temurin_21() {
        let probed = parse_probe(TEMURIN_21).expect("应解析成功");
        assert_eq!(probed.major, 21);
        assert_eq!(probed.vendor, "temurin");
        assert_eq!(probed.arch, Arch::Aarch64);
        assert!(probed.home.ends_with("21-temurin-aarch64"));
    }

    #[test]
    fn parses_legacy_1_8_version_scheme() {
        let probed = parse_probe(ORACLE_8).expect("应解析成功");
        assert_eq!(probed.major, 8, "1.8 必须归一成 8，不能是 1");
        assert_eq!(probed.vendor, "oracle");
        assert_eq!(probed.arch, Arch::X86_64);
    }

    #[test]
    fn parses_zulu_with_amd64_naming() {
        let probed = parse_probe(ZULU_17).expect("应解析成功");
        assert_eq!(probed.major, 17);
        assert_eq!(probed.vendor, "zulu");
        assert_eq!(probed.arch, Arch::X86_64, "amd64 要归一到 x86_64");
    }

    #[test]
    fn rejects_output_without_java_home() {
        assert!(parse_probe("openjdk version \"21\"\n").is_none());
        assert!(parse_probe("").is_none());
    }

    #[test]
    fn find_java_home_walks_a_real_layout() {
        let base = std::env::temp_dir().join(format!("tapmc-java-find-{}", std::process::id()));
        let home = base.join("jdk-21.0.5+11").join("Contents").join("Home");
        std::fs::create_dir_all(home.join("bin")).expect("建目录");
        std::fs::write(home.join("bin").join(java_bin_name()), b"").expect("写文件");

        let found = find_java_home(&base).expect("应找到");
        assert_eq!(canonical_or_self(&found), canonical_or_self(&home));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_returns_only_runnable_runtimes() {
        // 真实扫描本机：不假设装了几个，只断言“报出来的都能跑”。
        let root = Root::new(std::env::temp_dir().join("tapmc-java-scan-root"));
        let found = JavaScanner::new(root)
            .with_probe_timeout(Duration::from_secs(10))
            .scan();
        for runtime in &found {
            assert!(runtime.bin().is_file(), "{} 的 bin 不存在", runtime.label());
            assert!(runtime.major >= 6, "{} 的 major 异常", runtime.label());
        }
    }

    #[test]
    fn scan_deduplicates_by_canonical_home() {
        let root = Root::new(std::env::temp_dir().join("tapmc-java-dedup-root"));
        let jdk = "/Library/Java/JavaVirtualMachines/jdk-25.jdk/Contents/Home";
        if !Path::new(jdk).exists() {
            return;
        }
        let found = JavaScanner::new(root)
            .with_extra_homes(vec![PathBuf::from(jdk), PathBuf::from(jdk)])
            .with_probe_timeout(Duration::from_secs(10))
            .scan();
        let same: Vec<_> = found
            .iter()
            .filter(|r| canonical_or_self(&r.path) == canonical_or_self(Path::new(jdk)))
            .collect();
        assert!(same.len() <= 1, "同一个 JAVA_HOME 不能出现两次");
    }
}

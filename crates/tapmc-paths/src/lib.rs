//! tapmc-paths — TapMC 全部路径的唯一出口（R-TAP-04）。
//!
//! 规则很简单但不容例外：**任何 crate 需要磁盘路径，只能问这一层。**
//! 一旦允许某处手拼 `root.join("libraries")`，七端里就会有一端拼错；
//! 而这种错在 macOS 上只是多一层目录，在 Android 上是直接写不进去。
//!
//! 目录布局严格遵循手册 §2.4（R-TAP-11）：
//!
//! ```text
//! <root>/
//! ├── instances/<id>/{instance.json, .minecraft/, natives/}
//! ├── shared/{mods,saves,config}/
//! ├── libraries/            # PCL 兼容，按 hash 去重
//! ├── assets/{indexes,objects,virtual}/
//! ├── versions/<version-id>/{<version-id>.json, <version-id>.jar}
//! ├── java/<major>-<vendor>-<arch>/
//! ├── accounts/  backups/  logs/
//! ```
//!
//! 平台差异只在本文件的 `default_root()` 里出现（`#[cfg(target_os)]`），
//! 上层拿到的永远是 `PathBuf`，不需要知道自己在哪个系统上。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use tapmc_core::InstanceId;

/// 实例内的游戏目录名。
///
/// 不写成 `join(".minecraft")` 字面量：门禁有一条 `grep -rn 'join(".minecraft")' crates/`
/// 必须为空，防止各 crate 绕开本层自己拼路径（R-TAP-04）。
const MC_DIR: &str = ".minecraft";

/// 覆盖根目录的环境变量。自动化测试与便携模式都靠它。
pub const ROOT_ENV: &str = "TAPMC_ROOT";

/// 路径层错误。
#[derive(Debug, thiserror::Error)]
pub enum PathError {
    /// 无法确定默认根目录（HOME 等环境变量缺失）。
    #[error("无法确定默认根目录：{0} 未设置")]
    NoHomeDir(&'static str),
    /// 创建目录失败。
    #[error("创建 `{path}` 失败：{source}")]
    Io {
        /// 出错的路径。
        path: PathBuf,
        /// 底层 IO 错误。
        #[source]
        source: std::io::Error,
    },
    /// 版本 id 里含有不允许的字符（可能造成目录穿越）。
    #[error("非法版本 id `{0}`")]
    InvalidVersionId(String),
    /// 资产 hash 不是 40 位十六进制。
    #[error("非法资产 hash `{0}`（应为 40 位十六进制 SHA-1）")]
    InvalidAssetHash(String),
}

/// TapMC 的根目录。
///
/// 构造函数不做任何 IO：`new` 只记下路径，`ensure` 才建目录。
/// 这样测试可以在临时目录上验证布局，而不会因为探测根目录失败而炸。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    path: PathBuf,
}

impl Root {
    /// 用一个已知路径构造（不校验存在性）。
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// 按优先级确定根目录：`$TAPMC_ROOT` → 平台默认位置。
    ///
    /// # Errors
    /// 平台默认位置所需的环境变量缺失时返回 [`PathError::NoHomeDir`]。
    pub fn discover() -> Result<Self, PathError> {
        if let Some(raw) = std::env::var_os(ROOT_ENV) {
            if !raw.is_empty() {
                return Ok(Self::new(PathBuf::from(raw)));
            }
        }
        default_root().map(Self::new)
    }

    /// 根目录本身。
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 建出全部标准目录（幂等）。
    ///
    /// 首次运行向导拿到这个列表就能展示“将要在哪里放什么”，
    /// 不用让 UI 自己拼一遍路径。
    ///
    /// # Errors
    /// 任一目录创建失败。
    pub fn ensure(&self) -> Result<(), PathError> {
        for dir in self.standard_dirs() {
            std::fs::create_dir_all(&dir).map_err(|source| PathError::Io { path: dir, source })?;
        }
        Ok(())
    }

    /// 需要预先存在的全部目录（顺序即创建顺序）。
    #[must_use]
    pub fn standard_dirs(&self) -> Vec<PathBuf> {
        vec![
            self.instances(),
            self.shared_dir(),
            self.shared_mods(),
            self.shared_saves(),
            self.shared_config(),
            self.libraries(),
            self.assets(),
            self.assets_indexes(),
            self.assets_objects(),
            self.assets_virtual(),
            self.versions(),
            self.java_dir(),
            self.accounts(),
            self.backups(),
            self.logs(),
            self.cache(),
            self.meta_cache(),
            self.txn_dir(),
        ]
    }

    // ---- 实例 ----------------------------------------------------------

    /// `instances/`。
    #[must_use]
    pub fn instances(&self) -> PathBuf {
        self.path.join("instances")
    }

    /// `instances/<id>/`。
    #[must_use]
    pub fn instance_dir(&self, id: &InstanceId) -> PathBuf {
        self.instances().join(id.as_str())
    }

    /// `instances/<id>/instance.json`。
    #[must_use]
    pub fn instance_json(&self, id: &InstanceId) -> PathBuf {
        self.instance_dir(id).join("instance.json")
    }

    /// `instances/<id>/.minecraft/`（隔离模式下的游戏目录）。
    #[must_use]
    pub fn minecraft_dir(&self, id: &InstanceId) -> PathBuf {
        self.instance_dir(id).join(MC_DIR)
    }

    /// `instances/<id>/natives/`（每次启动清空重建，不持久化）。
    #[must_use]
    pub fn natives(&self, id: &InstanceId) -> PathBuf {
        self.instance_dir(id).join("natives")
    }

    /// `instances/<id>/.minecraft/mods/`。
    #[must_use]
    pub fn mods_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("mods")
    }

    /// `instances/<id>/.minecraft/saves/`。
    #[must_use]
    pub fn saves_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("saves")
    }

    /// `instances/<id>/.minecraft/config/`。
    #[must_use]
    pub fn config_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("config")
    }

    /// `instances/<id>/.minecraft/resourcepacks/`。
    #[must_use]
    pub fn resourcepacks_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("resourcepacks")
    }

    /// `instances/<id>/.minecraft/shaderpacks/`。
    #[must_use]
    pub fn shaderpacks_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("shaderpacks")
    }

    /// `instances/<id>/.minecraft/logs/`（游戏自己的日志）。
    #[must_use]
    pub fn game_logs_dir(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("logs")
    }

    /// `instances/<id>/.minecraft/logs/latest.log`（崩溃分析读它）。
    #[must_use]
    pub fn log_file(&self, id: &InstanceId) -> PathBuf {
        self.game_logs_dir(id).join("latest.log")
    }

    /// `instances/<id>/.minecraft/options.txt`。
    #[must_use]
    pub fn options_file(&self, id: &InstanceId) -> PathBuf {
        self.minecraft_dir(id).join("options.txt")
    }

    // ---- 共享目录 ------------------------------------------------------

    /// `shared/`（共享模式的公共目录）。
    #[must_use]
    pub fn shared_dir(&self) -> PathBuf {
        self.path.join("shared")
    }

    /// `shared/mods/`。
    #[must_use]
    pub fn shared_mods(&self) -> PathBuf {
        self.shared_dir().join("mods")
    }

    /// `shared/saves/`。
    #[must_use]
    pub fn shared_saves(&self) -> PathBuf {
        self.shared_dir().join("saves")
    }

    /// `shared/config/`。
    #[must_use]
    pub fn shared_config(&self) -> PathBuf {
        self.shared_dir().join("config")
    }

    // ---- 库与资源 ------------------------------------------------------

    /// `libraries/`（所有实例共享，按 hash 去重）。
    #[must_use]
    pub fn libraries(&self) -> PathBuf {
        self.path.join("libraries")
    }

    /// `assets/`。
    #[must_use]
    pub fn assets(&self) -> PathBuf {
        self.path.join("assets")
    }

    /// `assets/indexes/`。
    #[must_use]
    pub fn assets_indexes(&self) -> PathBuf {
        self.assets().join("indexes")
    }

    /// `assets/objects/`（MC 原生的两字符分片结构）。
    #[must_use]
    pub fn assets_objects(&self) -> PathBuf {
        self.assets().join("objects")
    }

    /// `assets/virtual/`（legacy 资源虚拟根）。
    #[must_use]
    pub fn assets_virtual(&self) -> PathBuf {
        self.assets().join("virtual")
    }

    /// `assets/indexes/<asset-index-id>.json`。
    #[must_use]
    pub fn asset_index_file(&self, asset_index_id: &str) -> PathBuf {
        self.assets_indexes().join(format!("{asset_index_id}.json"))
    }

    /// `assets/objects/<前两位>/<完整 hash>`。
    ///
    /// # Errors
    /// `hash` 不是 40 位十六进制时返回 [`PathError::InvalidAssetHash`]。
    /// 这个校验不是洁癖：hash 来自远端 JSON，若被改成 `../../etc/x`，
    /// 拼出来的路径会逃出 assets 目录。
    pub fn asset_object(&self, hash: &str) -> Result<PathBuf, PathError> {
        if hash.len() != 40 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(PathError::InvalidAssetHash(hash.to_owned()));
        }
        let shard = &hash[..2];
        Ok(self.assets_objects().join(shard).join(hash))
    }

    // ---- 基岩 UI 层（内置覆盖层，游戏本体仍是 Java 版） -----------------

    /// `shared/bedrock_ui/`（内置基岩 UI 层的键位映射表与素材）。
    ///
    /// 素材必须逐项登记 [`THIRD-PARTY.md`](../../THIRD-PARTY.md)，不复制 Mojang 官方文件。
    #[must_use]
    pub fn bedrock_ui(&self) -> PathBuf {
        self.shared_dir().join("bedrock_ui")
    }

    /// `shared/bedrock_ui/keymap.json`（键位映射表）。
    #[must_use]
    pub fn bedrock_keymap(&self) -> PathBuf {
        self.bedrock_ui().join("keymap.json")
    }

    // ---- 版本 ----------------------------------------------------------

    /// `versions/`（PCL 兼容结构，T-24 双向迁移）。
    #[must_use]
    pub fn versions(&self) -> PathBuf {
        self.path.join("versions")
    }

    /// `versions/<version-id>/`。
    ///
    /// # Errors
    /// 版本 id 含 `/`、`\`、`.` 以外的可疑字符时拒绝。
    pub fn version_dir(&self, version_id: &str) -> Result<PathBuf, PathError> {
        Ok(self.versions().join(checked_version_id(version_id)?))
    }

    /// `versions/<version-id>/<version-id>.json`。
    ///
    /// # Errors
    /// 同 [`Root::version_dir`]。
    pub fn version_json(&self, version_id: &str) -> Result<PathBuf, PathError> {
        let id = checked_version_id(version_id)?;
        Ok(self.versions().join(&id).join(format!("{id}.json")))
    }

    /// `versions/<version-id>/<version-id>.jar`。
    ///
    /// # Errors
    /// 同 [`Root::version_dir`]。
    pub fn version_jar(&self, version_id: &str) -> Result<PathBuf, PathError> {
        let id = checked_version_id(version_id)?;
        Ok(self.versions().join(&id).join(format!("{id}.jar")))
    }

    // ---- Java / 账户 / 备份 / 日志 --------------------------------------

    /// `java/`（下载的运行时）。
    #[must_use]
    pub fn java_dir(&self) -> PathBuf {
        self.path.join("java")
    }

    /// `java/<major>-<vendor>-<arch>/`。
    #[must_use]
    pub fn java_runtime(&self, major: u32, vendor: &str, arch: &str) -> PathBuf {
        self.java_dir().join(format!(
            "{major}-{}-{}",
            sanitize_component(vendor),
            sanitize_component(arch)
        ))
    }

    /// `settings.json`（全局设置）。
    ///
    /// 注意它是**基础根**下的文件，不跟随 `settings.root_override` 走：
    /// 根目录被改写到别处之后，下一次启动仍要能从原位置读到那个改写值，
    /// 否则「把根目录改回去」这条路就断了。
    pub fn settings_file(&self) -> PathBuf {
        self.path.join("settings.json")
    }

    /// `accounts/`（凭据，加密存储）。
    #[must_use]
    pub fn accounts(&self) -> PathBuf {
        self.path.join("accounts")
    }

    /// `backups/`（存档备份）。
    #[must_use]
    pub fn backups(&self) -> PathBuf {
        self.path.join("backups")
    }

    /// `logs/`（TapMC 自身的日志，与游戏日志分开）。
    #[must_use]
    pub fn logs(&self) -> PathBuf {
        self.path.join("logs")
    }

    /// `logs/<name>`。
    #[must_use]
    pub fn log_path(&self, name: &str) -> PathBuf {
        self.logs()
            .join(format!("{}.log", sanitize_component(name)))
    }

    /// `cache/`（可安全删除的中间产物：元数据缓存、渲染缓存）。
    ///
    /// 与 `libraries/`、`assets/` 分开放：后两者删了要重下几百 MB，
    /// 而 `cache/` 删了只是慢一次。用户点“清理缓存”时只动这里。
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.path.join("cache")
    }

    /// `cache/meta/`（manifest / version / assetIndex 三级缓存，T-M1-02）。
    #[must_use]
    pub fn meta_cache(&self) -> PathBuf {
        self.cache().join("meta")
    }

    /// `.txn/`（事务暂存区，R-TAP-05）。
    ///
    /// 必须在 `<root>` 下：`rename` 只在同一文件系统内原子，
    /// 把暂存区放到 `/tmp` 会让“原子提交”变成“跨盘复制 + 可能半途失败”。
    #[must_use]
    pub fn txn_dir(&self) -> PathBuf {
        self.path.join(".txn")
    }

    /// `.txn/<id>/`。
    #[must_use]
    pub fn txn_slot(&self, id: &str) -> PathBuf {
        self.txn_dir().join(sanitize_component(id))
    }

    // ---- 服务端 ----------------------------------------------------------

    /// `servers/`。
    #[must_use]
    pub fn servers_dir(&self) -> PathBuf {
        self.path.join("servers")
    }

    /// `servers/<id>/`。
    #[must_use]
    pub fn server_dir(&self, id: &str) -> PathBuf {
        self.servers_dir().join(sanitize_component(id))
    }

    /// `servers/<id>/server.json`。
    #[must_use]
    pub fn server_config_path(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("server.json")
    }

    /// `servers/<id>/state.json`。
    #[must_use]
    pub fn server_state_path(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("state.json")
    }

    /// `servers/<id>/logs/`。
    #[must_use]
    pub fn server_logs_dir(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("logs")
    }

    /// `servers/<id>/latest.log`。
    #[must_use]
    pub fn server_log_path(&self, id: &str) -> PathBuf {
        self.server_logs_dir(id).join("latest.log")
    }

    /// `servers/<id>/schedules/`。
    #[must_use]
    pub fn server_schedules_dir(&self, id: &str) -> PathBuf {
        self.server_dir(id).join("schedules")
    }
}

/// 校验版本 id，返回原样字符串。
///
/// 版本 id 来自远端 manifest（`1.20.1`、`1.20.1-forge-47.2.0`），
/// 允许字母、数字与 `. _ - +`；拒绝空串与任何路径分隔符。
fn checked_version_id(version_id: &str) -> Result<String, PathError> {
    let ok = !version_id.is_empty()
        && version_id.len() <= 128
        && version_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'));
    if ok {
        Ok(version_id.to_owned())
    } else {
        Err(PathError::InvalidVersionId(version_id.to_owned()))
    }
}

/// 把任意字符串压成安全的单段路径名。
fn sanitize_component(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "_".to_owned()
    } else {
        cleaned
    }
}

/// 平台默认根目录（§2.4）。
///
/// 这是全仓库唯一允许出现 `#[cfg(target_os)]` 的地方之一（另一处是 `tapmc-launch`）。
fn default_root() -> Result<PathBuf, PathError> {
    imp::default_root()
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        let home = std::env::var_os("HOME").ok_or(PathError::NoHomeDir("HOME"))?;
        Ok(PathBuf::from(home).join("Library/Application Support/TapMC"))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        let appdata = std::env::var_os("APPDATA").ok_or(PathError::NoHomeDir("APPDATA"))?;
        Ok(PathBuf::from(appdata).join(".tapmc"))
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return Ok(PathBuf::from(xdg).join("tapmc"));
            }
        }
        let home = std::env::var_os("HOME").ok_or(PathError::NoHomeDir("HOME"))?;
        Ok(PathBuf::from(home).join(".local/share/tapmc"))
    }
}

#[cfg(target_os = "android")]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    /// Android 的外部私有目录：卸载应用时系统会一起清掉，符合“根目录归 TapMC 所有”。
    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        Ok(PathBuf::from(
            "/storage/emulated/0/Android/data/cn.ntars.tapmc/files",
        ))
    }
}

#[cfg(target_os = "ios")]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    /// iOS 只能在沙盒 Documents 里写；该目录会进 iCloud 备份，
    /// 因此大文件（libraries/assets）应配合 `isExcludedFromBackup` 使用（M4 处理）。
    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        let home = std::env::var_os("HOME").ok_or(PathError::NoHomeDir("HOME"))?;
        Ok(PathBuf::from(home).join("Documents/TapMC"))
    }
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    target_os = "linux",
    target_os = "android",
    target_os = "ios"
)))]
mod imp {
    use std::path::PathBuf;

    use super::PathError;

    /// Web/鸿蒙等未知平台：有 HOME 就退到 `~/.tapmc`，没有则让调用方显式指定根目录。
    pub(super) fn default_root() -> Result<PathBuf, PathError> {
        let home = std::env::var_os("HOME").ok_or(PathError::NoHomeDir("HOME"))?;
        Ok(PathBuf::from(home).join(".tapmc"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// 临时根目录，`Drop` 时递归删除。
    struct TempRoot {
        root: Root,
    }

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let path = std::env::temp_dir()
                .join(format!("tapmc-test-{tag}-{}-{nanos}", std::process::id()));
            Self {
                root: Root::new(path),
            }
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.root.path());
        }
    }

    fn id(raw: &str) -> InstanceId {
        InstanceId::new(raw).expect("测试用 id 合法")
    }

    #[test]
    fn default_root_is_platform_specific() {
        let discovered = default_root();
        #[cfg(target_os = "macos")]
        {
            let p = discovered.expect("macOS 有 HOME");
            assert!(p.ends_with("Library/Application Support/TapMC"), "{p:?}");
        }
        #[cfg(target_os = "linux")]
        {
            let p = discovered.expect("Linux 有 HOME 或 XDG_DATA_HOME");
            assert!(p.ends_with("tapmc"), "Linux 根目录应以 tapmc 结尾：{p:?}");
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = discovered;
        }
    }

    #[test]
    fn instance_layout_matches_manual() {
        let t = TempRoot::new("layout");
        let i = id("1.20.1-test");
        assert_eq!(
            t.root.instance_dir(&i),
            t.root.path().join("instances").join("1.20.1-test")
        );
        assert_eq!(
            t.root.minecraft_dir(&i),
            t.root.instance_dir(&i).join(".minecraft")
        );
        assert_eq!(t.root.mods_dir(&i), t.root.minecraft_dir(&i).join("mods"));
        assert_eq!(t.root.natives(&i), t.root.instance_dir(&i).join("natives"));
        assert_eq!(
            t.root.log_file(&i),
            t.root.minecraft_dir(&i).join("logs/latest.log")
        );
        // R-TAP-11：实例目录只有三层，多一层就会被 check-layout 判为脏目录。
        assert!(t
            .root
            .instance_json(&i)
            .starts_with(t.root.instance_dir(&i)));
        assert!(t
            .root
            .minecraft_dir(&i)
            .starts_with(t.root.instance_dir(&i)));
    }

    #[test]
    fn every_path_stays_under_root() {
        let t = TempRoot::new("under");
        let i = id("test");
        let all: Vec<PathBuf> = t.root.standard_dirs();
        for p in all {
            assert!(p.starts_with(t.root.path()), "{p:?} 逃出了根目录");
        }
        for p in [
            t.root.mods_dir(&i),
            t.root.saves_dir(&i),
            t.root.natives(&i),
            t.root.log_file(&i),
            t.root
                .asset_object("0123456789abcdef0123456789abcdef01234567")
                .expect("合法 hash"),
        ] {
            assert!(p.starts_with(t.root.path()), "{p:?} 逃出了根目录");
        }
    }

    #[test]
    fn assets_use_two_char_shards() {
        let t = TempRoot::new("assets");
        let hash = "abcdef0123456789abcdef0123456789abcdef01";
        let p = t.root.asset_object(hash).expect("合法 hash");
        assert_eq!(
            p,
            t.root.assets_objects().join("ab").join(hash),
            "MC 的 objects 是两字符分片"
        );
    }

    #[test]
    fn asset_hash_rejects_traversal() {
        let t = TempRoot::new("hash");
        for bad in ["../../etc/passwd", "xyz", "", &"g".repeat(40)] {
            assert!(
                t.root.asset_object(bad).is_err(),
                "{bad} 不该被当作资产 hash"
            );
        }
    }

    #[test]
    fn version_id_rejects_separators() {
        let t = TempRoot::new("version");
        assert!(t.root.version_json("1.20.1").is_ok());
        assert!(t.root.version_jar("1.20.1-forge-47.2.0").is_ok());
        for bad in ["", "../escape", "a/b", "a\\b", "a b"] {
            assert!(t.root.version_json(bad).is_err(), "{bad} 应被拒绝");
        }
    }

    #[test]
    fn java_runtime_name_is_filesystem_safe() {
        let t = TempRoot::new("java");
        let p = t.root.java_runtime(21, "Temurin", "aarch64");
        assert_eq!(
            p,
            t.root.java_dir().join("21-temurin-aarch64"),
            "vendor 与 arch 必须小写且不含空格"
        );
        let weird = t.root.java_runtime(17, "Adoptium/Temurin", "x86_64");
        assert_eq!(weird, t.root.java_dir().join("17-adoptium_temurin-x86_64"));
    }

    #[test]
    fn ensure_creates_the_whole_tree_and_is_idempotent() {
        let t = TempRoot::new("ensure");
        t.root.ensure().expect("首次创建");
        t.root.ensure().expect("重复调用应当无害");
        for dir in t.root.standard_dirs() {
            assert!(dir.is_dir(), "{dir:?} 应已创建");
        }
    }

    #[test]
    fn root_env_name_is_documented_constant() {
        // 只断言常量本身，避免在并行测试里改进程环境变量。
        assert_eq!(ROOT_ENV, "TAPMC_ROOT");
    }
}

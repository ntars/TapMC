//! 实例相关的 FFI 出口。
//!
//! 返回结构一律是**扁平的、全部 owned 的类型**：frb 在边界上逐字段序列化，
//! 传 `&Instance` 这种带引用的结构会让生成物里出现生命周期，Dart 侧根本表达不了。

use anyhow::{Context, Result};
use tapmc_core::{Instance, InstanceId, LoaderKind, MemorySpec};
use tapmc_paths::Root;

/// 实例列表项。只带首屏需要的字段——模组全名单那种大对象不过 FFI（§3.3 第 3 条）。
#[derive(Debug, Clone)]
pub struct InstanceSummary {
    /// 目录名，也是所有操作的句柄。
    pub id: String,
    /// 展示名（允许中文与空格）。
    pub name: String,
    /// 游戏版本，例如 `1.20.1`。
    pub game_version: String,
    /// 加载器稳定名（`vanilla` / `forge` / `legacy-fabric` …）。
    pub loader: String,
    /// 加载器版本；原版为空。
    pub loader_version: Option<String>,
    /// 实际启动的版本目录名；原版为空（等于 `game_version`）。
    pub version_id: Option<String>,
    /// 内存是否为自动。
    pub memory_auto: bool,
    /// 手动内存 MB；`memory_auto` 为 true 时为 0。
    pub memory_mb: u32,
    /// `mods/` 下的 jar 数量。
    pub mod_count: u32,
    /// 创建时间（RFC 3339）。
    pub created_at: String,
}

/// 打开根目录（`$TAPMC_ROOT` → 平台默认）并确保目录存在。
fn open_root() -> Result<Root> {
    let root = Root::discover().context("定位 TapMC 根目录失败")?;
    root.ensure().context("创建标准目录失败")?;
    Ok(root)
}

fn summary(root: &Root, instance: &Instance) -> InstanceSummary {
    let (memory_auto, memory_mb) = match instance.memory_mb {
        MemorySpec::Auto => (true, 0),
        MemorySpec::Fixed(mb) => (false, mb),
    };
    InstanceSummary {
        id: instance.id.as_str().to_owned(),
        name: instance.name.clone(),
        game_version: instance.game_version.clone(),
        loader: instance.loader.as_str().to_owned(),
        loader_version: instance.loader_version.clone(),
        version_id: instance.version_id.clone(),
        memory_auto,
        memory_mb,
        mod_count: count_mods(root, &instance.id),
        created_at: instance
            .created_at
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default(),
    }
}

/// 数 `mods/` 下的 `.jar`。目录不存在按 0 算——新实例本来就没有这个目录。
fn count_mods(root: &Root, id: &InstanceId) -> u32 {
    let Ok(entries) = std::fs::read_dir(root.mods_dir(id)) else {
        return 0;
    };
    u32::try_from(
        entries
            .flatten()
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
            })
            .count(),
    )
    .unwrap_or(u32::MAX)
}

/// 读一个实例的 `instance.json`。
fn load(root: &Root, id: &str) -> Result<Instance> {
    let id = InstanceId::new(id).map_err(|err| anyhow::anyhow!(err.to_string()))?;
    let path = root.instance_json(&id);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("读 {} 失败", path.display()))?;
    Instance::from_json(&text).map_err(|err| anyhow::anyhow!("{} 解析失败：{err}", path.display()))
}

/// 列出全部实例，按 id 升序。
///
/// 坏掉的 `instance.json` 不中断整张表：跳过并在日志里留一行，
/// 否则用户手改错一个字符就打不开启动页（而启动页正是修它的入口）。
pub fn list_instances() -> Result<Vec<InstanceSummary>> {
    let root = open_root()?;
    let entries = std::fs::read_dir(root.instances()).context("读 instances 目录失败")?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path().join("instance.json");
        if !path.is_file() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        match Instance::from_json(&text) {
            Ok(instance) => out.push(summary(&root, &instance)),
            Err(err) => tracing::warn!("跳过 {}：{err}", path.display()),
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// 单个实例的详情；不存在时返回可读错误而不是 `None`。
///
/// 为什么不用 `Option`：UI 拿 `None` 只能显示「不存在」，
/// 拿错误字符串才能显示「`instances/foo/instance.json` 解析失败：第 3 行」。
pub fn instance_summary(id: String) -> Result<InstanceSummary> {
    let root = open_root()?;
    let instance = load(&root, &id)?;
    Ok(summary(&root, &instance))
}

/// 根目录绝对路径。设置页「数据目录」一栏直接展示它。
pub fn data_dir() -> Result<String> {
    Ok(open_root()?.path().display().to_string())
}

/// 加载器是否受支持（供 UI 灰掉不支持的选项）。
pub fn loader_kinds() -> Vec<String> {
    [
        LoaderKind::Vanilla,
        LoaderKind::Fabric,
        LoaderKind::Quilt,
        LoaderKind::LegacyFabric,
        LoaderKind::Forge,
        LoaderKind::NeoForge,
        LoaderKind::LiteLoader,
        LoaderKind::OptiFine,
    ]
    .iter()
    .map(|k| k.as_str().to_owned())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tapmc_core::Instance;
    use time::OffsetDateTime;

    /// 用 `TAPMC_ROOT` 指到临时目录，避免碰到真实用户的实例。
    ///
    /// 环境变量是**进程级**的，而 cargo test 默认多线程：三个用例各自
    /// `set_var` 会互相踩，表现为随机「列表里多出一个别的用例的实例」。
    /// 所以用一把全局锁把「设变量 → 断言完」整段串起来，锁随返回值活到用例结束。
    fn with_temp_root() -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
        let guard = crate::api::env_lock();
        let dir = tempfile::tempdir().expect("临时目录");
        std::env::set_var("TAPMC_ROOT", dir.path());
        (dir, guard)
    }

    fn write_instance(root: &std::path::Path, id: &str) {
        let inst = Instance::new_vanilla(
            InstanceId::new(id).expect("id"),
            "1.20.1",
            OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("time"),
        );
        let dir = root.join("instances").join(id);
        std::fs::create_dir_all(&dir).expect("目录");
        std::fs::write(
            dir.join("instance.json"),
            inst.to_json_pretty().expect("json"),
        )
        .expect("写");
    }

    #[test]
    fn list_instances_reads_real_files_and_counts_mods() {
        let (root, _guard) = with_temp_root();
        write_instance(root.path(), "alpha");
        write_instance(root.path(), "beta");
        let mods = root.path().join("instances/alpha/.minecraft/mods");
        std::fs::create_dir_all(&mods).expect("mods");
        std::fs::write(mods.join("jei.jar"), b"x").expect("jar");
        std::fs::write(mods.join("readme.txt"), b"x").expect("txt");

        let list = list_instances().expect("列表");
        assert_eq!(list.len(), 2, "{list:?}");
        assert_eq!(list[0].id, "alpha");
        assert_eq!(list[0].mod_count, 1, "只数 jar，不数 txt");
        assert!(list[0].memory_auto, "新实例默认自动内存");
    }

    #[test]
    fn broken_instance_json_is_skipped_not_fatal() {
        let (root, _guard) = with_temp_root();
        write_instance(root.path(), "good");
        let bad = root.path().join("instances/bad");
        std::fs::create_dir_all(&bad).expect("目录");
        std::fs::write(bad.join("instance.json"), "{ 这不是 json").expect("写");

        let list = list_instances().expect("列表");
        assert_eq!(list.len(), 1, "坏文件只跳过自己：{list:?}");
        assert_eq!(list[0].id, "good");
    }

    #[test]
    fn instance_summary_reports_parse_failure_with_path() {
        let (root, _guard) = with_temp_root();
        let bad = root.path().join("instances/bad");
        std::fs::create_dir_all(&bad).expect("目录");
        std::fs::write(bad.join("instance.json"), "{}").expect("写");

        let err = instance_summary("bad".to_owned()).expect_err("缺字段应报错");
        let text = err.to_string();
        assert!(text.contains("instance.json"), "{text}");
    }
}

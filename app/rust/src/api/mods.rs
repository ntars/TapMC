//! 模组页的数据出口：列表、启停、删除、冲突报告、更新检测。

use anyhow::{Context, Result};
use tapmc_core::InstanceId;
use tapmc_paths::Root;

/// 列表里的一行。
#[derive(Debug, Clone)]
pub struct ModRow {
    /// 当前真实文件名（禁用态带 `.disabled`）。
    pub filename: String,
    /// 是否启用。
    pub enabled: bool,
    /// 字节数。
    pub size: u32,
    /// 模组 id。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 版本号原文。
    pub version: String,
    /// 加载器。
    pub loader: String,
    /// 元数据来自嵌套 jar（Forge 的 `-all.jar` 常见）。
    pub nested: bool,
}

/// 解析失败的一个文件。
#[derive(Debug, Clone)]
pub struct ModFailure {
    /// 文件名。
    pub filename: String,
    /// 原因。
    pub error: String,
}

/// 一次列目录的结果。
#[derive(Debug, Clone)]
pub struct ModListing {
    /// 启用态个数。
    pub enabled_count: u32,
    /// 全部条目（启用在前）。
    pub entries: Vec<ModRow>,
    /// 解析失败的 jar。
    pub failed: Vec<ModFailure>,
    /// 不是 jar 的文件数。
    pub ignored: u32,
}

/// 一条冲突。
#[derive(Debug, Clone)]
pub struct ConflictRow {
    /// 一方。
    pub a: String,
    /// 另一方。
    pub b: String,
    /// 原因短标签。
    pub reason: String,
    /// 人话说明。
    pub detail: String,
}

/// 一条缺前置。
#[derive(Debug, Clone)]
pub struct MissingRow {
    /// 谁缺。
    pub mod_id: String,
    /// 缺什么。
    pub missing: String,
    /// 版本范围原文。
    pub version_range: String,
    /// 说明。
    pub detail: String,
}

/// 依赖与冲突报告。
#[derive(Debug, Clone)]
pub struct ModReport {
    /// 检查了几个模组。
    pub checked: u32,
    /// 冲突。
    pub conflicts: Vec<ConflictRow>,
    /// 缺前置。
    pub missing: Vec<MissingRow>,
    /// 机器可读摘要（`checked=.. missing=.. conflicts=..`）。
    pub summary: String,
}

/// 一个可更新的模组。
#[derive(Debug, Clone)]
pub struct UpdateRow {
    /// 文件名。
    pub filename: String,
    /// 本地版本。
    pub local_version: String,
    /// 源上最新版本。
    pub latest_version: String,
    /// 源上项目 id。
    pub project_id: String,
}

fn open_root() -> Result<Root> {
    crate::api::game::open_root()
}

fn mods_dir(root: &Root, instance_id: &str) -> Result<std::path::PathBuf> {
    let id = InstanceId::new(instance_id).map_err(|err| anyhow::anyhow!(err.to_string()))?;
    Ok(root.mods_dir(&id))
}

/// 列出实例的模组。
pub fn mods_list(instance_id: String) -> Result<ModListing> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    let listing = tapmc_mods::list_mods(&dir);
    Ok(ModListing {
        enabled_count: listing.enabled_count() as u32,
        entries: listing
            .entries
            .into_iter()
            .map(|entry| ModRow {
                filename: entry.filename,
                enabled: entry.enabled,
                size: entry.size,
                id: entry.id,
                name: entry.name,
                version: entry.version,
                loader: entry.loader,
                nested: entry.nested,
            })
            .collect(),
        failed: listing
            .failed
            .into_iter()
            .map(|(filename, error)| ModFailure { filename, error })
            .collect(),
        ignored: listing.ignored as u32,
    })
}

/// 启用/禁用一个模组。`filename` 传当前真实文件名即可。
pub fn mods_set_enabled(instance_id: String, filename: String, enabled: bool) -> Result<()> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    tapmc_mods::set_mod_enabled(&dir, &filename, enabled)
        .map(|_| ())
        .map_err(|err| anyhow::anyhow!(err.to_string()))
}

/// 删掉一个模组文件。
pub fn mods_remove(instance_id: String, filename: String) -> Result<()> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    tapmc_mods::remove_mod(&dir, &filename).map_err(|err| anyhow::anyhow!(err.to_string()))
}

/// 跑一次依赖与冲突检查。
///
/// 禁用态也参与判定——禁用不等于卸载，缺前置的提示要看得见它们。
pub fn mods_report(instance_id: String) -> Result<ModReport> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    let scan = tapmc_mods::scan_dir(&dir);
    let mut all = scan.mods.clone();
    all.extend(scan.disabled);
    let report = tapmc_mods::analyze(&all);
    Ok(ModReport {
        checked: report.checked as u32,
        conflicts: report
            .conflicts
            .iter()
            .map(|conflict| ConflictRow {
                a: conflict.a.clone(),
                b: conflict.b.clone(),
                reason: conflict.reason.label().to_owned(),
                detail: conflict.reason.detail(),
            })
            .collect(),
        missing: report
            .missing
            .iter()
            .map(|miss| MissingRow {
                mod_id: miss.mod_id.clone(),
                missing: miss.missing.clone(),
                version_range: miss.version_range.clone().unwrap_or_default(),
                detail: miss.line(),
            })
            .collect(),
        summary: report.summary(),
    })
}

/// 查更新（联网）。查不到的自制 jar 直接跳过。
pub async fn mods_check_updates(instance_id: String) -> Result<Vec<UpdateRow>> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    let updates = tapmc_mods::check_updates(&dir).await;
    Ok(updates
        .into_iter()
        .map(|update| UpdateRow {
            filename: update.filename,
            local_version: update.local_version,
            latest_version: update.latest_version,
            project_id: update.project_id,
        })
        .collect())
}

/// 给 UI 拼详情时用：模组目录绝对路径。
pub fn mods_dir_path(instance_id: String) -> Result<String> {
    let root = open_root()?;
    let dir = mods_dir(&root, &instance_id)?;
    std::fs::create_dir_all(&dir).with_context(|| format!("建 {} 失败", dir.display()))?;
    Ok(dir.display().to_string())
}

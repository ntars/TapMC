//! 下载页的数据出口：版本清单、源搜索、装内容。
//!
//! 只有三件事注意：
//! 1. 版本清单走 `tapmc-meta` 的缓存（`root.cache()`），断网时能拿上次的结果顶一阵。
//! 2. 搜索一律走 Modrinth；CurseForge 要用户自己的 Key，属于设置页的范围（T-M3-05）。
//! 3. 安装走 `tapmc_mods::install_from_modrinth`，与 CLI 的 `mods add` 同一条路。

use anyhow::Result;
use tapmc_core::LoaderKind;
use tapmc_mods::ContentKind;

/// 版本清单里的一行。
#[derive(Debug, Clone)]
pub struct VersionRow {
    /// 版本 id，例如 `1.20.1`。
    pub id: String,
    /// `release` / `snapshot` / `old_beta` / `old_alpha`。
    pub kind: String,
    /// 发布时间（ISO 8601），可能为空。
    pub released: String,
    /// 是不是当前最新的正式版。
    pub latest_release: bool,
    /// 是不是当前最新的快照。
    pub latest_snapshot: bool,
}

/// 源上的一条搜索结果。
#[derive(Debug, Clone)]
pub struct CatalogHit {
    /// 源内 id。
    pub id: String,
    /// 短标识，装的时候用它。
    pub slug: String,
    /// 名字。
    pub title: String,
    /// 简介。
    pub description: String,
    /// 下载量。
    pub downloads: u64,
    /// 最近更新时间。
    pub updated: String,
}

/// 装好的一个文件。
#[derive(Debug, Clone)]
pub struct CatalogInstalled {
    /// 落盘文件名。
    pub filename: String,
    /// 落盘绝对路径。
    pub path: String,
    /// 内容自己的 id。
    pub id: String,
    /// 展示名。
    pub name: String,
    /// 内容自己的版本。
    pub version: String,
    /// 源里的版本号。
    pub source_version: String,
}

/// 拉版本清单。
///
/// `include_snapshots` 为假时只留正式版——快照装出来一半是坏的，默认不该出现在列表里。
pub async fn version_list(include_snapshots: bool, limit: u32) -> Result<Vec<VersionRow>> {
    let root = crate::api::game::open_root()?;
    let manifest = tapmc_meta::MetaClient::new(&root).manifest().await?;
    let latest_release = manifest.latest.release.clone();
    let latest_snapshot = manifest.latest.snapshot.clone();
    let limit = limit.clamp(1, 500) as usize;
    let mut rows = Vec::new();
    for version in manifest.versions {
        if !include_snapshots && version.version_type != "release" {
            continue;
        }
        rows.push(VersionRow {
            latest_release: version.id == latest_release,
            latest_snapshot: version.id == latest_snapshot,
            id: version.id,
            kind: version.version_type,
            released: version.release_time.or(version.time).unwrap_or_default(),
        });
        if rows.len() >= limit {
            break;
        }
    }
    Ok(rows)
}

/// 在 Modrinth 上搜内容。
///
/// `kind` 取 `mod` / `resourcepack` / `shader`；`loader` 只对模组有意义，
/// 传空串就是「不限加载器」。
pub async fn search_catalog(
    kind: String,
    query: String,
    loader: String,
    game_version: String,
    limit: u32,
) -> Result<Vec<CatalogHit>> {
    let kind = ContentKind::parse(&kind).unwrap_or(ContentKind::Mod);
    let loader = parse_loader(&loader);
    let game = if game_version.is_empty() {
        None
    } else {
        Some(game_version.as_str())
    };
    let hits = tapmc_mods::Modrinth::new()
        .search_kind(
            kind.as_str(),
            &query,
            loader,
            game,
            limit.clamp(1, 50) as usize,
        )
        .await?;
    Ok(hits
        .into_iter()
        .map(|hit| CatalogHit {
            id: hit.id,
            slug: hit.slug,
            title: hit.title,
            description: hit.description,
            downloads: hit.downloads,
            updated: hit.updated,
        })
        .collect())
}

/// 把一个项目装进实例。
///
/// 已存在同名文件时直接报错，不静默覆盖——源上的 `foo.jar` 换个版本还是同名，
/// 覆盖了用户就分不清装的是哪个版本了。
pub async fn install_catalog(
    instance_id: String,
    kind: String,
    project: String,
) -> Result<CatalogInstalled> {
    let root = crate::api::game::open_root()?;
    let instance = crate::api::game::load(&root, &instance_id)?;
    let kind = ContentKind::parse(&kind).unwrap_or(ContentKind::Mod);
    let installed =
        tapmc_mods::install_from_modrinth(&root, &instance, &project, kind, false, |_| {}).await?;
    Ok(CatalogInstalled {
        filename: installed.filename,
        path: installed.path.display().to_string(),
        id: installed.id,
        name: installed.name,
        version: installed.version,
        source_version: installed.source_version,
    })
}

/// 把字符串转成 `LoaderKind`；认不出就当原版（不限加载器）。
fn parse_loader(value: &str) -> Option<LoaderKind> {
    match value {
        "fabric" => Some(LoaderKind::Fabric),
        "quilt" => Some(LoaderKind::Quilt),
        "legacy-fabric" | "legacy_fabric" => Some(LoaderKind::LegacyFabric),
        "forge" => Some(LoaderKind::Forge),
        "neoforge" => Some(LoaderKind::NeoForge),
        "liteloader" => Some(LoaderKind::LiteLoader),
        "optifine" => Some(LoaderKind::OptiFine),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_loader;
    use tapmc_core::LoaderKind;

    #[test]
    fn loader_strings_round_trip() {
        for loader in [
            LoaderKind::Fabric,
            LoaderKind::Quilt,
            LoaderKind::LegacyFabric,
            LoaderKind::Forge,
            LoaderKind::NeoForge,
            LoaderKind::LiteLoader,
            LoaderKind::OptiFine,
        ] {
            assert_eq!(parse_loader(loader.as_str()), Some(loader));
        }
    }

    #[test]
    fn vanilla_and_garbage_are_unfiltered() {
        assert_eq!(parse_loader("vanilla"), None);
        assert_eq!(parse_loader(""), None);
    }
}

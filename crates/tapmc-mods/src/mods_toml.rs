//! `META-INF/mods.toml` 与 `META-INF/neoforge.mods.toml` 解析。
//!
//! 这两份 TOML 形状一致（NeoForge 只是改了文件名与 `modLoader` 取值），
//! 共用一套 serde 结构。要处理的坑：
//!
//! - `[[mods]]` 是多值，聚合包一个 jar 里塞好几个模组；
//! - `[[dependencies.<modid>]]` 的 key 是**模组 id** 而不是固定字段名，
//!   所以 `dependencies` 必须收成 `HashMap<String, Vec<RawDep>>`；
//! - `type` 是 Rust 关键字，`versionRange`/`modId` 是驼峰，得逐个 rename；
//! - 老 jar 里 `mandatory` 可能写成字符串 `"true"`，别让它把整份解析拖垮。

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use tapmc_core::LoaderKind;

use crate::{ModDep, ModDepKind, ModError, ModFile, ModFormat};

#[derive(Debug, Deserialize)]
struct RawToml {
    // `modLoader`（javafml / lowcodefml）不参与判定：格式已由文件名决定，
    // 留着只会让 serde 多分一个字段、多一条 dead_code 警告。
    #[serde(default)]
    mods: Vec<RawMod>,
    #[serde(default)]
    dependencies: HashMap<String, Vec<RawDep>>,
}

#[derive(Debug, Deserialize)]
struct RawMod {
    #[serde(default, rename = "modId")]
    mod_id: String,
    #[serde(default)]
    version: String,
    #[serde(default, rename = "displayName")]
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct RawDep {
    #[serde(default, rename = "modId")]
    mod_id: String,
    #[serde(default)]
    mandatory: MaybeBool,
    #[serde(default, rename = "versionRange")]
    version_range: String,
    #[serde(default)]
    reason: String,
    #[serde(default, rename = "type")]
    dep_type: String,
}

/// `mandatory` 在真实 jar 里见过 `true` / `"true"` / `1` 三种写法。
#[derive(Debug, Default, Deserialize)]
#[serde(untagged)]
enum MaybeBool {
    #[default]
    False,
    Bool(bool),
    Text(String),
    Number(i64),
}

impl MaybeBool {
    fn is_true(&self) -> bool {
        match self {
            Self::False => false,
            Self::Bool(value) => *value,
            Self::Text(text) => text.eq_ignore_ascii_case("true"),
            Self::Number(value) => *value != 0,
        }
    }
}

pub(crate) fn parse(
    path: &Path,
    text: &str,
    loader: LoaderKind,
    format: ModFormat,
) -> Result<ModFile, ModError> {
    let raw: RawToml = toml::from_str(text).map_err(|source| ModError::Toml {
        path: path.to_path_buf(),
        what: format.label(),
        message: source.to_string(),
    })?;

    let first = raw.mods.first().ok_or_else(|| ModError::MissingField {
        path: path.to_path_buf(),
        what: format.label(),
        field: "[[mods]]",
    })?;
    if first.mod_id.trim().is_empty() {
        return Err(ModError::MissingField {
            path: path.to_path_buf(),
            what: format.label(),
            field: "modId",
        });
    }

    let all_ids: Vec<String> = raw.mods.iter().map(|m| m.mod_id.clone()).collect();

    // 依赖：把每个模组名下的依赖都收进来。加载器只校验「本模组的依赖」，
    // 但一个聚合包里所有子模组的依赖都必须满足，所以合并不区分归属。
    let mut dependencies = Vec::new();
    for (owner, deps) in &raw.dependencies {
        for dep in deps {
            if dep.mod_id.trim().is_empty() {
                continue;
            }
            // 自己依赖自己是加载器要求的写法（声明版本范围），跳过。
            if dep.mod_id == *owner {
                continue;
            }
            let kind = if dep.dep_type.eq_ignore_ascii_case("incompatible") {
                ModDepKind::Incompatible
            } else if dep.dep_type.eq_ignore_ascii_case("optional") || !dep.mandatory.is_true() {
                ModDepKind::Optional
            } else {
                ModDepKind::Required
            };
            dependencies.push(ModDep {
                id: dep.mod_id.clone(),
                kind,
                version_range: Some(dep.version_range.clone()).filter(|v| !v.trim().is_empty()),
                reason: Some(dep.reason.clone()).filter(|v| !v.trim().is_empty()),
            });
        }
    }

    // 游戏版本从 `minecraft` 依赖的范围里反推：`[1.20.1,1.21)` → 无法枚举，
    // 所以这里只把范围原文塞进 `game_versions` 的兼容判断交给 `supports` 之外的逻辑。
    // 简化处理：范围下界若是精确版本就记下，区间就留空（`supports` 视为可用）。
    let game_versions = dependencies
        .iter()
        .find(|d| d.id == "minecraft")
        .and_then(|d| d.version_range.clone())
        .and_then(|range| single_version(&range))
        .into_iter()
        .collect();

    let name = if first.display_name.trim().is_empty() {
        first.mod_id.clone()
    } else {
        first.display_name.clone()
    };

    Ok(ModFile {
        path: path.to_path_buf(),
        id: first.mod_id.clone(),
        name,
        version: first.version.clone(),
        loader,
        game_versions,
        dependencies,
        format,
        all_ids,
        nested: false,
        embedded: Vec::new(),
    })
}

/// `[1.20.1]` 或 `1.20.1` 这种单点范围能反推出确切版本；真正的区间反推不了。
fn single_version(range: &str) -> Option<String> {
    let trimmed = range.trim();
    let body = trimmed
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(trimmed);
    if body.contains(',') || body.is_empty() || body == "*" {
        return None;
    }
    Some(body.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
modLoader = "javafml"
loaderVersion = "[47,)"
license = "LGPL-2.1-only"

[[mods]]
modId = "jei"
version = "15.2.0.27"
displayName = "Just Enough Items"
description = "View items and recipes"

[[dependencies.jei]]
modId = "forge"
mandatory = true
versionRange = "[47,)"
ordering = "NONE"
side = "BOTH"

[[dependencies.jei]]
modId = "minecraft"
mandatory = true
versionRange = "[1.20.1]"
ordering = "NONE"
side = "BOTH"

[[dependencies.jei]]
modId = "create"
mandatory = false
versionRange = "[0.5.1,)"
ordering = "AFTER"
side = "BOTH"
"#;

    #[test]
    fn parses_forge_mods_toml() {
        let path = Path::new("/mods/jei.jar");
        let parsed = parse(path, SAMPLE, LoaderKind::Forge, ModFormat::ModsToml).expect("解析");
        assert_eq!(parsed.id, "jei");
        assert_eq!(parsed.name, "Just Enough Items");
        assert_eq!(parsed.version, "15.2.0.27");
        assert_eq!(parsed.loader, LoaderKind::Forge);
        assert_eq!(parsed.game_versions, vec!["1.20.1".to_owned()]);
        assert_eq!(parsed.dependencies.len(), 3);

        let forge = parsed
            .dependencies
            .iter()
            .find(|d| d.id == "forge")
            .expect("forge 依赖");
        assert_eq!(forge.kind, ModDepKind::Required);

        let create = parsed
            .dependencies
            .iter()
            .find(|d| d.id == "create")
            .expect("create 依赖");
        assert_eq!(create.kind, ModDepKind::Optional, "mandatory=false 是可选");
    }

    #[test]
    fn parses_multi_mod_aggregate_jar() {
        let text = r#"
modLoader = "javafml"

[[mods]]
modId = "aaa"
displayName = "A"

[[mods]]
modId = "bbb"
displayName = "B"
"#;
        let parsed = parse(
            Path::new("/mods/pack.jar"),
            text,
            LoaderKind::Forge,
            ModFormat::ModsToml,
        )
        .expect("解析");
        assert_eq!(parsed.id, "aaa", "顶层取第一个");
        assert_eq!(parsed.all_ids, vec!["aaa".to_owned(), "bbb".to_owned()]);
        assert_eq!(parsed.name, "A");
    }

    #[test]
    fn mandatory_as_string_still_counts() {
        let text = r#"
modLoader = "javafml"
[[mods]]
modId = "x"
[[dependencies.x]]
modId = "needed"
mandatory = "true"
versionRange = "*"
"#;
        let parsed = parse(
            Path::new("/mods/x.jar"),
            text,
            LoaderKind::Forge,
            ModFormat::ModsToml,
        )
        .expect("解析");
        assert_eq!(parsed.dependencies[0].kind, ModDepKind::Required);
    }

    #[test]
    fn missing_mods_table_is_an_error() {
        let text = r#"modLoader = "javafml""#;
        let err = parse(
            Path::new("/mods/bad.jar"),
            text,
            LoaderKind::Forge,
            ModFormat::ModsToml,
        )
        .expect_err("必须报错");
        assert!(matches!(
            err,
            ModError::MissingField {
                field: "[[mods]]",
                ..
            }
        ));
    }

    #[test]
    fn incompatible_type_is_detected() {
        let text = r#"
modLoader = "javafml"
[[mods]]
modId = "x"
[[dependencies.x]]
modId = "y"
mandatory = true
versionRange = "*"
type = "incompatible"
"#;
        let parsed = parse(
            Path::new("/mods/x.jar"),
            text,
            LoaderKind::Forge,
            ModFormat::ModsToml,
        )
        .expect("解析");
        assert_eq!(parsed.dependencies[0].kind, ModDepKind::Incompatible);
    }
}

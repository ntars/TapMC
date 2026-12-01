//! `mcmod.info` 解析（Forge 1.12.2 及以前）。
//!
//! 两种外层形状都见过：
//!
//! ```json
//! [{"modid": "jei", "name": "Just Enough Items", "version": "4.16.1.301", "mcversion": "1.12.2"}]
//! ```
//!
//! ```json
//! {"modListVersion": 2, "modList": [{"modid": "jei", ...}]}
//! ```
//!
//! 老 jar 里 `dependencies` 是自由文本数组（`"required-after:forge@[14.23,)"`），
//! 语法来自 Forge 的 `Loader` 依赖描述 DSL，这里只做能确定的那部分解析，
//! 解析不出来的条目按「可选」处理并保留原文——报缺失前置时把原文一起给用户看。

use std::path::Path;

use serde::Deserialize;
use tapmc_core::LoaderKind;

use crate::{ModDep, ModDepKind, ModError, ModFile, ModFormat};

#[derive(Debug, Deserialize)]
struct RawEntry {
    #[serde(default, alias = "modid")]
    modid_upper: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    mcversion: String,
    #[serde(default)]
    dependencies: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawWrapped {
    #[serde(default, rename = "modList")]
    mod_list: Vec<RawEntry>,
}

pub(crate) fn parse(path: &Path, text: &str, format: ModFormat) -> Result<ModFile, ModError> {
    // 先按数组试，再按包装对象试——两边的错误信息只有第二次才可信。
    let entries: Vec<RawEntry> = match serde_json::from_str::<Vec<RawEntry>>(text) {
        Ok(list) => list,
        Err(first) => match serde_json::from_str::<RawWrapped>(text) {
            Ok(wrapped) => wrapped.mod_list,
            Err(_) => {
                return Err(ModError::Json {
                    path: path.to_path_buf(),
                    what: format.label(),
                    source: first,
                });
            }
        },
    };

    let first = entries.first().ok_or_else(|| ModError::MissingField {
        path: path.to_path_buf(),
        what: format.label(),
        field: "modid",
    })?;
    if first.modid_upper.trim().is_empty() {
        return Err(ModError::MissingField {
            path: path.to_path_buf(),
            what: format.label(),
            field: "modid",
        });
    }

    let mut dependencies = Vec::new();
    for entry in &entries {
        for line in &entry.dependencies {
            if let Some(dep) = parse_dependency_line(line) {
                if dep.id != first.modid_upper {
                    dependencies.push(dep);
                }
            }
        }
    }

    let all_ids: Vec<String> = entries.iter().map(|e| e.modid_upper.clone()).collect();
    let game_versions = if first.mcversion.trim().is_empty() {
        Vec::new()
    } else {
        vec![first.mcversion.clone()]
    };

    Ok(ModFile {
        path: path.to_path_buf(),
        id: first.modid_upper.clone(),
        name: if first.name.trim().is_empty() {
            first.modid_upper.clone()
        } else {
            first.name.clone()
        },
        version: first.version.clone(),
        loader: LoaderKind::Forge,
        game_versions,
        dependencies,
        format,
        all_ids,
        nested: false,
        embedded: Vec::new(),
    })
}

/// 解析 Forge 老式依赖描述：`required-after:forge@[14.23,)`、`after:codechickenlib`、
/// `before:xyz`、`required-before:a@[1.0]`。
///
/// `after`/`before` 只表达加载顺序，不构成「必须存在」——按可选处理。
fn parse_dependency_line(line: &str) -> Option<ModDep> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (prefix, rest) = match line.split_once(':') {
        Some((prefix, rest)) => (prefix.trim().to_ascii_lowercase(), rest.trim()),
        None => (String::new(), line),
    };
    let (id, range) = match rest.split_once('@') {
        Some((id, range)) => (id.trim(), Some(range.trim().to_owned())),
        None => (rest.trim(), None),
    };
    if id.is_empty() {
        return None;
    }
    let kind = if prefix.contains("required") {
        if prefix.contains("after") || prefix.contains("before") {
            // `required-after` 表示「必须排在 X 之后」，X 不存在时 Forge 只会调整
            // 顺序不会拒绝启动，所以这里按可选算，避免误报缺失前置。
            ModDepKind::Optional
        } else {
            ModDepKind::Required
        }
    } else if prefix.contains("incompatible") {
        ModDepKind::Incompatible
    } else {
        ModDepKind::Optional
    };
    Some(ModDep {
        id: id.to_owned(),
        kind,
        version_range: range,
        reason: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARRAY: &str = r#"[{
  "modid": "jei",
  "name": "Just Enough Items",
  "description": "recipe viewer",
  "version": "4.16.1.301",
  "mcversion": "1.12.2",
  "dependencies": ["required-after:forge@[14.23.5.2859,)", "after:codechickenlib"]
}]"#;

    #[test]
    fn parses_array_form() {
        let parsed = parse(Path::new("/mods/jei.jar"), ARRAY, ModFormat::McModInfo).expect("解析");
        assert_eq!(parsed.id, "jei");
        assert_eq!(parsed.name, "Just Enough Items");
        assert_eq!(parsed.version, "4.16.1.301");
        assert_eq!(parsed.game_versions, vec!["1.12.2".to_owned()]);
        assert_eq!(parsed.loader, LoaderKind::Forge);
        assert_eq!(parsed.dependencies.len(), 2);
        // required-after 按可选算：Forge 只在排序时用，不强制存在。
        assert!(parsed
            .dependencies
            .iter()
            .all(|d| d.kind == ModDepKind::Optional));
        assert_eq!(parsed.dependencies[0].id, "forge");
        assert_eq!(
            parsed.dependencies[0].version_range.as_deref(),
            Some("[14.23.5.2859,)")
        );
    }

    #[test]
    fn parses_wrapped_form() {
        let text = r#"{"modListVersion": 2, "modList": [{"modid": "x", "version": "1.0", "mcversion": "1.12.2"}]}"#;
        let parsed = parse(Path::new("/mods/x.jar"), text, ModFormat::McModInfo).expect("解析");
        assert_eq!(parsed.id, "x");
        assert!(parsed.dependencies.is_empty());
    }

    #[test]
    fn required_without_order_is_required() {
        let dep = parse_dependency_line("required:anothermod@[1.0]").expect("解析");
        assert_eq!(dep.kind, ModDepKind::Required);
        assert_eq!(dep.id, "anothermod");
        assert_eq!(dep.version_range.as_deref(), Some("[1.0]"));
    }

    #[test]
    fn bare_after_line_is_optional() {
        let dep = parse_dependency_line("after:codechickenlib").expect("解析");
        assert_eq!(dep.kind, ModDepKind::Optional);
        assert_eq!(dep.id, "codechickenlib");
        assert!(dep.version_range.is_none());
    }

    #[test]
    fn empty_array_is_rejected() {
        let err =
            parse(Path::new("/mods/x.jar"), "[]", ModFormat::McModInfo).expect_err("必须报错");
        assert!(matches!(err, ModError::MissingField { field: "modid", .. }));
    }
}

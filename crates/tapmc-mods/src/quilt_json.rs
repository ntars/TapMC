//! `quilt.mod.json` 解析（Quilt 原生格式）。
//!
//! Quilt 为了兼容能读 `fabric.mod.json`，但原生模组只写这份文件——
//! 只认 fabric 的话，`dynamic-fps` 这类真 Quilt 模组会被判成「没有元数据」。
//!
//! 形状比 Fabric 再套一层：所有信息在 `quilt_loader` 下面，依赖是**对象数组**
//! （`[{"id": "minecraft", "versions": ">=1.20"}, ...]`），而不是 Fabric 的 map。
//! 还可能出现 `{"any": [{"id": "a"}, {"id": "b"}]}` 这种「任一满足」组，
//! 这种无法折成单一 id，直接跳过（宁可少报依赖，也不要在依赖图上造出假节点）。

use std::path::Path;

use serde::Deserialize;
use tapmc_core::LoaderKind;

use crate::{ModDep, ModDepKind, ModError, ModFile, ModFormat};

#[derive(Debug, Deserialize)]
struct RawQuilt {
    #[serde(default)]
    quilt_loader: QuiltLoader,
}

#[derive(Debug, Default, Deserialize)]
struct QuiltLoader {
    #[serde(default)]
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    metadata: QuiltMetadata,
    #[serde(default)]
    depends: Vec<serde_json::Value>,
    #[serde(default)]
    breaks: Vec<serde_json::Value>,
    #[serde(default)]
    provides: Vec<serde_json::Value>,
}

#[derive(Debug, Default, Deserialize)]
struct QuiltMetadata {
    #[serde(default)]
    name: String,
}

pub(crate) fn parse(path: &Path, text: &str, format: ModFormat) -> Result<ModFile, ModError> {
    let raw: RawQuilt = serde_json::from_str(text).map_err(|source| ModError::Json {
        path: path.to_path_buf(),
        what: format.label(),
        source,
    })?;
    let loader = raw.quilt_loader;
    if loader.id.trim().is_empty() {
        return Err(ModError::MissingField {
            path: path.to_path_buf(),
            what: format.label(),
            field: "quilt_loader.id",
        });
    }

    let mut dependencies = Vec::new();
    for (items, kind) in [
        (&loader.depends, ModDepKind::Required),
        (&loader.breaks, ModDepKind::Incompatible),
    ] {
        for item in items {
            let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            dependencies.push(ModDep {
                id: id.to_owned(),
                kind,
                version_range: item.get("versions").and_then(range_of),
                reason: item
                    .get("unless")
                    .and_then(|v| v.get("id"))
                    .and_then(|v| v.as_str())
                    .map(|unless| format!("除非装了 {unless}")),
            });
        }
    }

    // 游戏版本只能从 `depends.minecraft` 反推，和 Fabric 一样。
    let game_versions = dependencies
        .iter()
        .find(|dep| dep.id == "minecraft")
        .and_then(|dep| dep.version_range.as_deref())
        .and_then(single_version)
        .into_iter()
        .collect();

    let mut all_ids = vec![loader.id.clone()];
    for item in &loader.provides {
        match item {
            serde_json::Value::String(id) => all_ids.push(id.clone()),
            serde_json::Value::Object(map) => {
                if let Some(id) = map.get("id").and_then(|v| v.as_str()) {
                    all_ids.push(id.to_owned());
                }
            }
            _ => {}
        }
    }

    let name = if loader.metadata.name.trim().is_empty() {
        loader.id.clone()
    } else {
        loader.metadata.name.clone()
    };

    Ok(ModFile {
        path: path.to_path_buf(),
        id: loader.id,
        name,
        version: loader.version,
        loader: LoaderKind::Quilt,
        game_versions,
        dependencies,
        format,
        all_ids,
        nested: false,
        embedded: Vec::new(),
    })
}

/// Quilt 的 `versions` 允许字符串或字符串数组。
fn range_of(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()).filter(|t| !t.trim().is_empty()),
        serde_json::Value::Array(items) => {
            let parts: Vec<&str> = items.iter().filter_map(|v| v.as_str()).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" || "))
            }
        }
        _ => None,
    }
}

/// `"1.20.1"` → `Some("1.20.1")`；`>=1.20`、`[1.20,1.21)` 这种范围反推不出单一版本，给 `None`。
/// 与 `fabric_json.rs` 的判定保持一致，避免同一份依赖在两个格式里得到不同结果。
fn single_version(range: &str) -> Option<String> {
    let trimmed = range.trim();
    let body = trimmed
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(trimmed);
    if body.contains(',') || body.is_empty() || body == "*" {
        return None;
    }
    if body.starts_with(['>', '<', '=', '^', '~']) {
        return None;
    }
    Some(body.to_owned())
}

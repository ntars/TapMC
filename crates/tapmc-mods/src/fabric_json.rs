//! `fabric.mod.json` 解析（Fabric / Quilt / Legacy Fabric）。
//!
//! 形状简单但字段值很野：`depends` 的每个值可能是字符串、字符串数组，
//! 也可能直接是 `{"version": ">=1.20"}` 这种对象。全部用 `serde_json::Value` 兜住，
//! 只取「能当版本范围用」的那部分字符串。
//!
//! `environment` 字段（`client` / `server` / `*`）决定模组只在哪一端加载——
//! 客户端安装时 `server` 端模组应当提示，但不阻止。

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use tapmc_core::LoaderKind;

use crate::{ModDep, ModDepKind, ModError, ModFile, ModFormat};

#[derive(Debug, Deserialize)]
struct RawFabric {
    #[serde(default)]
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    depends: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    recommends: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    suggests: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    breaks: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    conflicts: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    jars: Vec<serde_json::Value>,
}

pub(crate) fn parse(path: &Path, text: &str, format: ModFormat) -> Result<ModFile, ModError> {
    let raw: RawFabric = parse_lenient(text).map_err(|source| ModError::Json {
        path: path.to_path_buf(),
        what: format.label(),
        source,
    })?;
    if raw.id.trim().is_empty() {
        return Err(ModError::MissingField {
            path: path.to_path_buf(),
            what: format.label(),
            field: "id",
        });
    }

    // Quilt 的 jar 也会带 `fabric.mod.json`，靠依赖里有 `quilt_loader` 区分。
    let loader = if raw.depends.contains_key("quilt_loader") {
        LoaderKind::Quilt
    } else {
        LoaderKind::Fabric
    };

    let mut dependencies = Vec::new();
    for (table, kind) in [
        (&raw.depends, ModDepKind::Required),
        (&raw.recommends, ModDepKind::Optional),
        (&raw.suggests, ModDepKind::Optional),
        (&raw.breaks, ModDepKind::Incompatible),
        (&raw.conflicts, ModDepKind::Incompatible),
    ] {
        for (id, value) in table {
            dependencies.push(ModDep {
                id: id.clone(),
                kind,
                version_range: extract_range(value),
                reason: None,
            });
        }
    }

    // 内嵌 jar（JiJ）：每个条目通常有 `id` 与 `version`。
    for jar in &raw.jars {
        let Some(id) = jar.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        dependencies.push(ModDep {
            id: id.to_owned(),
            kind: ModDepKind::Embedded,
            version_range: jar
                .get("version")
                .and_then(|v| v.as_str())
                .map(str::to_owned),
            reason: None,
        });
    }

    // 游戏版本：Fabric 没有独立字段，只能从 `depends.minecraft` 的范围反推。
    let game_versions = raw
        .depends
        .get("minecraft")
        .and_then(extract_range)
        .and_then(|range| single_version(&range))
        .into_iter()
        .collect();

    let name = if raw.name.trim().is_empty() {
        raw.id.clone()
    } else {
        raw.name.clone()
    };

    let mut all_ids = vec![raw.id.clone()];
    all_ids.extend(raw.provides.iter().cloned());

    Ok(ModFile {
        path: path.to_path_buf(),
        id: raw.id,
        name,
        version: raw.version,
        loader,
        game_versions,
        dependencies,
        format,
        all_ids,
        nested: false,
        embedded: Vec::new(),
    })
}

/// Fabric/Quilt 自己用 Gson 的宽松模式读元数据，作者写出来的 JSON 里有裸换行是常事
/// （`EuphoriaPatcher` 的 `description` 就是），严格模式会直接判死。
/// 这里先按原样试，失败再把字符串里的控制字符转义后重试——只做这一件事，不做别的猜测。
fn parse_lenient(text: &str) -> Result<RawFabric, serde_json::Error> {
    match serde_json::from_str(text) {
        Ok(raw) => Ok(raw),
        Err(_) => serde_json::from_str(&escape_control_chars(text)),
    }
}

/// 把 JSON 字符串字面量里的裸控制字符（换行、制表符等）转成合法转义。
fn escape_control_chars(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
                out.push(ch);
                continue;
            }
            match ch {
                '\\' => {
                    escaped = true;
                    out.push(ch);
                }
                '"' => {
                    in_string = false;
                    out.push(ch);
                }
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        } else {
            if ch == '"' {
                in_string = true;
            }
            out.push(ch);
        }
    }
    out
}

/// 从 `depends` 的值里抠出版本范围字符串。
///
/// 见过的形态：`">=1.20"`、`["1.20.1", "1.20.2"]`、`{"version": ">=1.20"}`、
/// `{"versions": [...]}`、`"*"`。都不匹配就返回 `None`（等价任意版本）。
fn extract_range(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()).filter(|t| !t.trim().is_empty()),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        }
        serde_json::Value::Object(map) => map
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .or_else(|| map.get("versions").and_then(extract_range)),
        _ => None,
    }
}

fn single_version(range: &str) -> Option<String> {
    let trimmed = range.trim();
    let body = trimmed
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(trimmed);
    if body.contains(',') || body.is_empty() || body == "*" {
        return None;
    }
    // `>=1.20` 这种也反推不出单一版本。
    if body.starts_with(['>', '<', '=', '^', '~']) {
        return None;
    }
    Some(body.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
  "schemaVersion": 1,
  "id": "jei",
  "version": "15.2.0.27",
  "name": "Just Enough Items",
  "environment": "client",
  "depends": {
    "fabricloader": ">=0.14.21",
    "minecraft": "~1.20.1",
    "java": ">=17",
    "fabric-api": "*"
  },
  "recommends": {
    "modmenu": "*"
  },
  "breaks": {
    "roughlyenoughitems": "*"
  }
}"#;

    #[test]
    fn parses_fabric_mod_json() {
        let path = Path::new("/mods/jei.jar");
        let parsed = parse(path, SAMPLE, ModFormat::FabricJson).expect("解析");
        assert_eq!(parsed.id, "jei");
        assert_eq!(parsed.name, "Just Enough Items");
        assert_eq!(parsed.loader, LoaderKind::Fabric);
        assert_eq!(
            parsed.dependencies.len(),
            6,
            "depends 4 + recommends 1 + breaks 1"
        );
        assert!(parsed
            .dependencies
            .iter()
            .any(|d| d.id == "fabric-api" && d.kind == ModDepKind::Required));
        assert!(parsed
            .dependencies
            .iter()
            .any(|d| d.id == "roughlyenoughitems" && d.kind == ModDepKind::Incompatible));
        assert!(parsed
            .dependencies
            .iter()
            .any(|d| d.id == "modmenu" && d.kind == ModDepKind::Optional));
    }

    #[test]
    fn array_and_object_dependency_values_are_flattened() {
        let text = r#"{
  "id": "multi",
  "version": "1.0",
  "depends": {
    "minecraft": ["1.20.1", "1.20.2"],
    "fabric-api": {"version": ">=0.90"},
    "other": {"versions": [">=1.0", "<2.0"]}
  }
}"#;
        let parsed =
            parse(Path::new("/mods/multi.jar"), text, ModFormat::FabricJson).expect("解析");
        let by_id = |id: &str| {
            parsed
                .dependencies
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.version_range.clone())
                .expect("依赖存在")
        };
        assert_eq!(by_id("minecraft").as_deref(), Some("1.20.1 1.20.2"));
        assert_eq!(by_id("fabric-api").as_deref(), Some(">=0.90"));
        assert_eq!(by_id("other").as_deref(), Some(">=1.0 <2.0"));
    }

    #[test]
    fn quilt_jar_is_detected_by_quilt_loader_dependency() {
        let text = r#"{"id": "qmod", "version": "1.0", "depends": {"quilt_loader": ">=0.20"}}"#;
        let parsed = parse(Path::new("/mods/q.jar"), text, ModFormat::FabricJson).expect("解析");
        assert_eq!(parsed.loader, LoaderKind::Quilt);
    }

    #[test]
    fn embedded_jars_become_embedded_deps() {
        let text =
            r#"{"id": "host", "version": "1.0", "jars": [{"id": "inner", "version": "2.0"}]}"#;
        let parsed = parse(Path::new("/mods/h.jar"), text, ModFormat::FabricJson).expect("解析");
        let embedded = parsed
            .dependencies
            .iter()
            .find(|d| d.id == "inner")
            .expect("内嵌");
        assert_eq!(embedded.kind, ModDepKind::Embedded);
    }

    #[test]
    fn empty_id_is_rejected() {
        let err = parse(
            Path::new("/mods/x.jar"),
            r#"{"version": "1"}"#,
            ModFormat::FabricJson,
        )
        .expect_err("必须报错");
        assert!(matches!(err, ModError::MissingField { field: "id", .. }));
    }
}

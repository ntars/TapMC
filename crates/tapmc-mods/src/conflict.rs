//! 依赖检查与冲突检测。
//!
//! 手册 T-26 的裁决写进类型里：**这里只产出报告，绝不改文件**。
//! 要不要禁用某个模组由 UI 决定，本模块连 `std::fs::rename` 都不出现。
//!
//! 依赖检查的判定口径（按真实加载器行为）：
//!
//! | 声明 | 缺了 | 在但不匹配版本 |
//! | --- | --- | --- |
//! | `Required` | 报 `MissingDep` | 报 `VersionMismatch` |
//! | `Optional` | 不报 | 不报 |
//! | `Incompatible` | — | 报 `Declared` |
//! | `Embedded` | 不报（已随 jar 分发） | — |
//!
//! `minecraft` / `forge` / `fabricloader` 这些由加载器本身提供，不算缺。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{version_matches, ModDepKind, ModFile};

/// 加载器或游戏自身提供的 id：任何模组都可以无条件依赖它们。
const PROVIDED_BY_LOADER: &[&str] = &[
    "minecraft",
    "java",
    "forge",
    "neoforge",
    "fabric",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt-loader",
    "liteloader",
    "optifine",
    "mcp",
];

/// 一条「缺前置」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingDep {
    /// 谁的依赖没满足（模组 id）。
    pub mod_id: String,
    /// 哪个 jar 声明的。
    pub mod_file: PathBuf,
    /// 缺的是什么（被依赖的 id）。
    pub missing: String,
    /// 要求的版本范围原文。
    pub version_range: Option<String>,
    /// 作者写的说明。
    pub reason: Option<String>,
}

impl MissingDep {
    /// 人话一行，直接进 UI。
    #[must_use]
    pub fn line(&self) -> String {
        let range = self
            .version_range
            .as_deref()
            .filter(|r| !r.trim().is_empty() && *r != "*")
            .map(|r| format!("（要求 {r}）"))
            .unwrap_or_default();
        format!("{} 缺少前置 {}{range}", self.mod_id, self.missing)
    }
}

/// 冲突原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConflictReason {
    /// 一方在元数据里声明了不兼容。
    Declared {
        /// 谁声明的。
        declared_by: String,
        /// 作者写的说明。
        reason: Option<String>,
    },
    /// 同一 id 装了两份。
    DuplicateId,
    /// 依赖方要求某范围，实际版本不在范围内。
    VersionMismatch {
        /// 要求范围。
        required_range: String,
        /// 实际版本。
        actual: String,
    },
}

impl ConflictReason {
    /// 人话名字。
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Declared { .. } => "声明不兼容",
            Self::DuplicateId => "重复安装",
            Self::VersionMismatch { .. } => "版本不匹配",
        }
    }

    /// 完整描述（含细节）。
    #[must_use]
    pub fn detail(&self) -> String {
        match self {
            Self::Declared {
                declared_by,
                reason,
            } => match reason {
                Some(text) if !text.trim().is_empty() => {
                    format!("{declared_by} 声明不兼容：{text}")
                }
                _ => format!("{declared_by} 声明不兼容"),
            },
            Self::DuplicateId => "同一个模组 id 出现两份，加载器只会认其中一个".to_owned(),
            Self::VersionMismatch {
                required_range,
                actual,
            } => format!("要求 {required_range}，实际 {actual}"),
        }
    }
}

/// 一条冲突。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    /// 一方（模组 id 或文件名）。
    pub a: String,
    /// 另一方。
    pub b: String,
    /// 原因。
    pub reason: ConflictReason,
}

impl Conflict {
    /// 人话一行。
    #[must_use]
    pub fn line(&self) -> String {
        format!("{} ↔ {}：{}", self.a, self.b, self.reason.detail())
    }
}

/// 一次依赖检查的报告。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyReport {
    /// 检查了多少个模组。
    pub checked: usize,
    /// 缺的前置。
    pub missing: Vec<MissingDep>,
    /// 检测到的冲突。
    pub conflicts: Vec<Conflict>,
}

impl DependencyReport {
    /// 没有任何问题。
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.missing.is_empty() && self.conflicts.is_empty()
    }

    /// 机器可读的一行摘要（CLI 与验收脚本都按这个格式 grep）。
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "checked={} missing={} conflicts={}",
            self.checked,
            self.missing.len(),
            self.conflicts.len()
        )
    }

    /// 缺的前置按「缺什么」聚合：用户真正要装的是 B，不是逐条看 A1、A2 都缺 B。
    #[must_use]
    pub fn missing_by_target(&self) -> Vec<(String, Vec<String>)> {
        let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for item in &self.missing {
            grouped
                .entry(item.missing.clone())
                .or_default()
                .push(item.mod_id.clone());
        }
        grouped
            .into_iter()
            .map(|(target, mut requesters)| {
                requesters.sort();
                requesters.dedup();
                (target, requesters)
            })
            .collect()
    }
}

/// 分析一批模组之间的依赖与冲突。
///
/// 输入是已解析的 `ModFile`（来自 `scan_dir`）。**禁用态也必须一起传进来**——
/// 禁用 ≠ 卸载，缺前置的判定要看得见它们。
#[must_use]
pub fn analyze(mods: &[ModFile]) -> DependencyReport {
    // 一个 id 可能被多个 jar 提供（聚合包 + `provides`），值保留首个提供者。
    let mut provided: BTreeMap<&str, &ModFile> = BTreeMap::new();
    let mut owners: BTreeMap<&str, Vec<&ModFile>> = BTreeMap::new();
    // 内嵌（JarJar / JIJ）的模组也算「已提供」：加载器会把它们当已安装，
    // 我们不这么算就会报出假缺失。但它们不是独立文件，不进 `owners`
    // （否则「同 id 两个 jar」会把内嵌的也算成一个）。
    let mut embedded: BTreeSet<&str> = BTreeSet::new();
    for item in mods {
        for id in item.all_ids.iter().map(String::as_str) {
            provided.entry(id).or_insert(item);
            owners.entry(id).or_default().push(item);
        }
        for id in item.embedded.iter().map(String::as_str) {
            embedded.insert(id);
            provided.entry(id).or_insert(item);
        }
    }

    let mut missing = Vec::new();
    let mut conflicts = Vec::new();
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();

    for item in mods {
        for dep in &item.dependencies {
            let target = dep.id.trim();
            if target.is_empty() || PROVIDED_BY_LOADER.contains(&target.to_lowercase().as_str()) {
                continue;
            }
            let present = provided.get(target).copied();
            match (dep.kind, present) {
                (ModDepKind::Required, None) => missing.push(MissingDep {
                    mod_id: item.id.clone(),
                    mod_file: item.path.clone(),
                    missing: target.to_owned(),
                    version_range: dep.version_range.clone(),
                    reason: dep.reason.clone(),
                }),
                (ModDepKind::Required, Some(found)) => {
                    if let Some(range) = dep.version_range.as_deref() {
                        if !range.trim().is_empty()
                            && range.trim() != "*"
                            && !version_matches(range, &found.version)
                        {
                            push_conflict(
                                &mut conflicts,
                                &mut seen,
                                Conflict {
                                    a: item.id.clone(),
                                    b: found.id.clone(),
                                    reason: ConflictReason::VersionMismatch {
                                        required_range: range.trim().to_owned(),
                                        actual: found.version.clone(),
                                    },
                                },
                            );
                        }
                    }
                }
                (ModDepKind::Incompatible, Some(found)) => push_conflict(
                    &mut conflicts,
                    &mut seen,
                    Conflict {
                        a: item.id.clone(),
                        b: found.id.clone(),
                        reason: ConflictReason::Declared {
                            declared_by: item.id.clone(),
                            reason: dep.reason.clone(),
                        },
                    },
                ),
                // 可选依赖与「不兼容但没装」都不报。
                _ => {}
            }
        }
    }

    // 重复 id：同一 id 出现在两个不同 jar 里。
    for (id, group) in &owners {
        let distinct: BTreeSet<&PathBuf> = group.iter().map(|item| &item.path).collect();
        if distinct.len() > 1 {
            let mut files: Vec<String> = distinct
                .iter()
                .map(|path| {
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string())
                })
                .collect();
            files.sort();
            push_conflict(
                &mut conflicts,
                &mut seen,
                Conflict {
                    a: files[0].clone(),
                    b: files[1].clone(),
                    reason: ConflictReason::DuplicateId,
                },
            );
            tracing::debug!(id = %id, count = distinct.len(), "同一模组 id 出现在多个 jar 中");
        }
    }

    missing
        .sort_by(|left, right| (&left.missing, &left.mod_id).cmp(&(&right.missing, &right.mod_id)));
    conflicts.sort_by(|left, right| (&left.a, &left.b).cmp(&(&right.a, &right.b)));

    DependencyReport {
        checked: mods.len(),
        missing,
        conflicts,
    }
}

fn push_conflict(
    conflicts: &mut Vec<Conflict>,
    seen: &mut BTreeSet<(String, String, String)>,
    conflict: Conflict,
) {
    let key = (
        conflict.a.clone(),
        conflict.b.clone(),
        conflict.reason.label().to_owned(),
    );
    if seen.insert(key) {
        conflicts.push(conflict);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModDep, ModFormat};
    use tapmc_core::LoaderKind;

    fn module(id: &str, version: &str) -> ModFile {
        ModFile {
            path: PathBuf::from(format!("/mods/{id}-{version}.jar")),
            id: id.to_owned(),
            name: id.to_owned(),
            version: version.to_owned(),
            loader: LoaderKind::Fabric,
            game_versions: vec!["1.20.1".to_owned()],
            dependencies: Vec::new(),
            format: ModFormat::FabricJson,
            all_ids: vec![id.to_owned()],
            nested: false,
            embedded: Vec::new(),
        }
    }

    fn dep(id: &str, kind: ModDepKind, range: Option<&str>) -> ModDep {
        ModDep {
            id: id.to_owned(),
            kind,
            version_range: range.map(str::to_owned),
            reason: None,
        }
    }

    #[test]
    fn missing_required_dependency_is_reported_by_target() {
        let mut jei = module("jei", "15.2.0");
        jei.dependencies
            .push(dep("architectury", ModDepKind::Required, Some(">=9.0")));
        let mut another = module("another", "1.0.0");
        another
            .dependencies
            .push(dep("architectury", ModDepKind::Required, None));
        let report = analyze(&[jei, another]);
        assert_eq!(report.missing.len(), 2);
        assert!(report.missing.iter().all(|m| m.missing == "architectury"));
        assert_eq!(
            report.missing_by_target(),
            vec![(
                "architectury".to_owned(),
                vec!["another".to_owned(), "jei".to_owned()]
            )]
        );
        assert!(report.missing[0].line().contains("缺少前置 architectury"));
    }

    #[test]
    fn optional_and_embedded_are_not_missing() {
        let mut item = module("modmenu", "7.0.0");
        item.dependencies
            .push(dep("cloth-config", ModDepKind::Optional, None));
        item.dependencies
            .push(dep("libembedded", ModDepKind::Embedded, None));
        let report = analyze(&[item]);
        assert!(report.is_ok(), "{report:?}");
        assert_eq!(report.summary(), "checked=1 missing=0 conflicts=0");
    }

    #[test]
    fn loader_provided_ids_never_count_as_missing() {
        let mut item = module("sodium", "0.5.8");
        item.dependencies.push(dep(
            "minecraft",
            ModDepKind::Required,
            Some("[1.20.1,1.21)"),
        ));
        item.dependencies
            .push(dep("fabricloader", ModDepKind::Required, Some(">=0.15")));
        item.dependencies
            .push(dep("java", ModDepKind::Required, None));
        let report = analyze(&[item]);
        assert!(report.missing.is_empty(), "{report:?}");
    }

    #[test]
    fn incompatible_and_duplicates_become_conflicts() {
        let mut a = module("a", "1.0.0");
        a.dependencies
            .push(dep("b", ModDepKind::Incompatible, None));
        let b = module("b", "2.0.0");
        let duplicate = module("b", "2.1.0");
        let report = analyze(&[a, b, duplicate]);
        assert_eq!(report.conflicts.len(), 2, "{report:?}");
        assert!(report
            .conflicts
            .iter()
            .any(|c| matches!(c.reason, ConflictReason::Declared { .. })));
        assert!(report
            .conflicts
            .iter()
            .any(|c| c.reason == ConflictReason::DuplicateId));
    }

    #[test]
    fn version_mismatch_is_a_conflict_not_a_missing() {
        let mut lib = module("cloth-config", "8.0.0");
        lib.dependencies
            .push(dep("fabric-api", ModDepKind::Required, Some(">=0.90")));
        let mut api = module("fabric-api", "0.83.0");
        api.all_ids.push("fabric".to_owned());
        let report = analyze(&[lib, api]);
        assert_eq!(report.missing.len(), 0);
        assert_eq!(report.conflicts.len(), 1);
        assert!(report.conflicts[0]
            .line()
            .contains("要求 >=0.90，实际 0.83.0"));
    }

    #[test]
    fn same_jar_satisfying_two_dependants_is_not_duplicate() {
        let mut one = module("one", "1.0.0");
        one.dependencies
            .push(dep("lib", ModDepKind::Required, None));
        let mut two = module("two", "1.0.0");
        two.dependencies
            .push(dep("lib", ModDepKind::Required, None));
        let lib = module("lib", "1.0.0");
        let report = analyze(&[one, two, lib]);
        assert!(report.is_ok(), "{report:?}");
    }
}

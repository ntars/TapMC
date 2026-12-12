//! 手机电脑数据互导（清单六）。
//!
//! 传输载体可插拔：zip 文件 / 局域网 HTTP / 扫码（QR 指向 http 下载链接）。
//! 本 crate 只负责**包格式 + 粒度 + 冲突 + 校验**，HTTP 服务由调用方
//! （`tapmc-remote` / 启动器设置页）负责，扫码由 Flutter 侧负责。
//!
//! 三条红线：
//! 1. 每个条目带 SHA-256，导入前逐条校验（清单六.4 校验续传）。
//! 2. 冲突不静默覆盖：同名实例/世界按 `ConflictPolicy` 决定（询问 / 改名 / 跳过）。
//! 3. 导出粒度到世界级：用户只带想带的那个世界，不连累整个实例。

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// 导出包格式版本。
pub const EXPORT_PACKAGE_VERSION: u32 = 1;

/// 冲突处理策略（清单六.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    /// 询问用户（UI 弹框逐个确认）。
    Ask,
    /// 自动改名导入（`<name> (导入)`、`<name> (导入 2)`…）。
    Rename,
    /// 跳过该条目。
    Skip,
}

/// 导出包条目类型（清单六.2 粒度）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryKind {
    /// 实例元数据（`instance.json`）。
    InstanceMeta,
    /// 整个 `minecraft/` 目录（重，仅「全部」粒度用）。
    InstanceDir,
    /// 单个世界（`saves/<world>/`，世界级粒度）。
    World,
    /// 模组文件（`mods/<file>`，可选勾选）。
    Mod,
    /// 资源包（`resourcepacks/<file>`）。
    ResourcePack,
    /// 配置目录（`config/`，部分世界依赖它，按勾选）。
    Config,
}

/// 导出包中的一个条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportEntry {
    /// 条目类型。
    pub kind: EntryKind,
    /// 源相对路径（相对实例 `minecraft/` 目录）。
    pub source_rel: String,
    /// 展示名（冲突询问时用）。
    pub display_name: String,
    /// 所属实例 id（`InstanceMeta` / `World` 等按实例分组）。
    pub instance_id: String,
    /// SHA-256 十六进制（校验续传依据）。
    pub sha256: String,
    /// 字节数（UI 显示进度用）。
    pub size: u64,
}

/// 导出包清单（zip 内的 `manifest.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPackage {
    /// 包格式版本。
    pub version: u32,
    /// 导出时间（RFC 3339）。
    pub exported_at: String,
    /// 导出端平台标识（`windows` / `macos` / `linux` / `android`…）。
    pub source_platform: String,
    /// TapMC 版本（导入端版本差异提示用）。
    pub source_version: String,
    /// 条目列表。
    pub entries: Vec<ExportEntry>,
}

/// 导入冲突（清单六.3）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conflict {
    /// 条目在 manifest 中的下标。
    pub entry_index: usize,
    /// 条目展示名。
    pub display_name: String,
    /// 本地已存在的同名条目路径。
    pub existing_path: PathBuf,
}

/// 导入结果。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportOutcome {
    /// 成功导入的条目下标。
    pub imported: Vec<usize>,
    /// 被跳过的条目下标（冲突选 Skip 或校验失败）。
    pub skipped: Vec<usize>,
    /// 因冲突改名的条目（下标 → 新展示名）。
    pub renamed: Vec<(usize, String)>,
}

/// 互导错误。
#[derive(Debug, Error)]
pub enum TransferError {
    #[error("IO: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("校验失败：{name} 的 SHA-256 不匹配")]
    ChecksumMismatch { name: String },
    #[error("包版本 {got} 高于当前支持版本 {max}，拒绝导入")]
    VersionTooNew { got: u32, max: u32 },
}

/// 校验一个包文件里的 zip：清单存在、版本兼容、每条目哈希对得上。
///
/// 返回 manifest。任何一条校验不过即整体失败（清单六.4：校验续传的前提
/// 是「要么全对，要么重来」，半坏包不能落盘）。
pub fn verify_package(path: &Path) -> Result<ExportPackage, TransferError> {
    let mut archive =
        zip::ZipArchive::new(std::fs::File::open(path)?).map_err(TransferError::Zip)?;
    let raw = {
        let mut manifest_reader = archive
            .by_name("manifest.json")
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "manifest.json 缺失"))?;
        let mut raw = String::new();
        std::io::Read::read_to_string(&mut manifest_reader, &mut raw)?;
        raw
    };
    let manifest: ExportPackage = serde_json::from_str(&raw)?;
    if manifest.version > EXPORT_PACKAGE_VERSION {
        return Err(TransferError::VersionTooNew {
            got: manifest.version,
            max: EXPORT_PACKAGE_VERSION,
        });
    }
    // 逐条校验 SHA-256。
    for entry in &manifest.entries {
        let mut buf = Vec::new();
        {
            let reader = archive
                .by_name(&entry.source_rel)
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "条目缺失"))?;
            let mut reader = std::io::BufReader::new(reader);
            std::io::Read::read_to_end(&mut reader, &mut buf)?;
        }
        let mut hasher = Sha256::new();
        hasher.update(&buf);
        let actual = format!("{:x}", hasher.finalize());
        if actual != entry.sha256 {
            return Err(TransferError::ChecksumMismatch {
                name: entry.display_name.clone(),
            });
        }
    }
    Ok(manifest)
}

/// 建一个导出包：按 manifest 里的条目把文件收进 zip。
pub fn build_package(
    out_path: &Path,
    manifest: &ExportPackage,
    base_dir: &Path,
) -> Result<(), TransferError> {
    let file = std::fs::File::create(out_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("manifest.json", options)?;
    std::io::Write::write_all(&mut zip, serde_json::to_string_pretty(manifest)?.as_bytes())?;
    for entry in &manifest.entries {
        let full = base_dir.join(&entry.source_rel);
        let bytes = std::fs::read(&full)?;
        zip.start_file(&entry.source_rel, options)?;
        std::io::Write::write_all(&mut zip, &bytes)?;
    }
    zip.finish()?;
    Ok(())
}

/// 把包解压到 `target`（base 目录），先过 `verify_package`。
/// 冲突处理在调用方（UI）按 `ConflictPolicy` 决定；这里只做落盘。
pub fn extract_package(package_path: &Path, target: &Path) -> Result<ExportPackage, TransferError> {
    let manifest = verify_package(package_path)?;
    let mut archive =
        zip::ZipArchive::new(std::fs::File::open(package_path)?).map_err(TransferError::Zip)?;
    for entry in &manifest.entries {
        let dest = target.join(&entry.source_rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        {
            let reader = archive
                .by_name(&entry.source_rel)
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "条目缺失"))?;
            let mut reader = std::io::BufReader::new(reader);
            let mut out = std::fs::File::create(&dest)?;
            std::io::copy(&mut reader, &mut out)?;
        }
    }
    Ok(manifest)
}

/// 对一个文件计算 SHA-256（导出时填 manifest 用）。
pub fn sha256_file(path: &Path) -> Result<String, TransferError> {
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path)?;
    let mut buf = [0u8; 65536];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// 同名条目改名：`name` → `name (导入)` / `name (导入 2)`…
pub fn rename_on_conflict(name: &str, existing: &[String]) -> String {
    if !existing.iter().any(|e| e == name) {
        return name.to_string();
    }
    let mut n = 1;
    loop {
        let candidate = format!("{name} (导入{n})");
        if !existing.iter().any(|e| e == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 模拟传输损坏：重建 zip，替换 manifest（条目内容保持原样，哈希对不上）。
    fn corrupt_manifest(src: &Path, manifest: ExportPackage) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
            let options = zip::write::SimpleFileOptions::default();
            w.start_file("manifest.json", options).unwrap();
            std::io::Write::write_all(
                &mut w,
                serde_json::to_string_pretty(&manifest).unwrap().as_bytes(),
            )
            .unwrap();
            let mut archive = zip::ZipArchive::new(std::fs::File::open(src).unwrap()).unwrap();
            for i in 0..archive.len() {
                let entry = archive.by_index(i).unwrap();
                let name = entry.name().to_string();
                if name == "manifest.json" {
                    continue;
                }
                let mut buf = Vec::new();
                let mut reader = std::io::BufReader::new(entry);
                std::io::Read::read_to_end(&mut reader, &mut buf).unwrap();
                w.start_file(&name, options).unwrap();
                std::io::Write::write_all(&mut w, &buf).unwrap();
            }
            w.finish().unwrap();
        }
        out
    }

    fn temp_dir(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("tapmc-transfer-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_manifest(entries: Vec<EntryKind>) -> ExportPackage {
        ExportPackage {
            version: EXPORT_PACKAGE_VERSION,
            exported_at: "2026-12-12T12:00:00Z".to_string(),
            source_platform: "macos".to_string(),
            source_version: "1.0.0".to_string(),
            entries: entries
                .into_iter()
                .enumerate()
                .map(|(i, kind)| ExportEntry {
                    kind,
                    source_rel: format!("saves/world{i}.mca").replace(".mca", ""),
                    display_name: format!("世界{i}"),
                    instance_id: "test".to_string(),
                    sha256: String::new(),
                    size: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn rename_on_conflict_appends_suffix() {
        let existing = vec!["世界1".to_string()];
        assert_eq!(rename_on_conflict("世界1", &existing), "世界1 (导入1)");
        let mut existing = vec!["世界1".to_string(), "世界1 (导入1)".to_string()];
        let renamed = rename_on_conflict("世界1", &existing);
        assert_eq!(renamed, "世界1 (导入2)");
        existing.push(renamed);
        let renamed = rename_on_conflict("世界1", &existing);
        assert_eq!(renamed, "世界1 (导入3)");
        assert_eq!(
            rename_on_conflict("不存在的名字", &existing),
            "不存在的名字"
        );
    }

    #[test]
    fn build_verify_extract_round_trip() {
        let dir = temp_dir("roundtrip");
        let base = dir.join("minecraft");
        std::fs::create_dir_all(base.join("saves")).unwrap();

        let mut file = std::fs::File::create(base.join("saves/world0")).unwrap();
        file.write_all(b"hello world").unwrap();

        let mut manifest = sample_manifest(vec![EntryKind::World; 1]);
        manifest
            .entries
            .iter_mut()
            .for_each(|e| e.sha256 = sha256_file(&base.join(&e.source_rel)).unwrap());

        let zip_path = dir.join("export.zip");
        build_package(&zip_path, &manifest, &base).unwrap();

        let verified = verify_package(&zip_path).unwrap();
        assert_eq!(verified.entries.len(), 1);

        let target = dir.join("imported");
        extract_package(&zip_path, &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(target.join("saves/world0")).unwrap(),
            "hello world"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_rejects_corrupted_entry() {
        let dir = temp_dir("corrupt");
        let base = dir.join("minecraft");
        std::fs::create_dir_all(base.join("saves")).unwrap();
        std::fs::write(base.join("saves/world0"), b"original").unwrap();

        let mut manifest = sample_manifest(vec![EntryKind::World; 1]);
        manifest
            .entries
            .iter_mut()
            .for_each(|e| e.sha256 = sha256_file(&base.join(&e.source_rel)).unwrap());

        let zip_path = dir.join("export.zip");
        build_package(&zip_path, &manifest, &base).unwrap();

        // 模拟传输损坏：manifest 里的哈希对不上实际内容。
        let corrupted = ExportPackage {
            entries: vec![ExportEntry {
                kind: EntryKind::World,
                source_rel: "saves/world0".to_string(),
                display_name: "世界0".to_string(),
                instance_id: "test".to_string(),
                sha256: "0".repeat(64),
                size: 0,
            }],
            ..manifest
        };
        std::fs::write(&zip_path, corrupt_manifest(&zip_path, corrupted)).unwrap();

        assert!(verify_package(&zip_path).is_err(), "哈希不匹配应拒绝");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_rejects_future_version() {
        let dir = temp_dir("future");
        let zip_path = dir.join("future.zip");
        let manifest = ExportPackage {
            version: EXPORT_PACKAGE_VERSION + 1,
            ..sample_manifest(Vec::new())
        };
        build_package(&zip_path, &manifest, &dir).unwrap();
        assert!(matches!(
            verify_package(&zip_path),
            Err(TransferError::VersionTooNew { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn package_format_round_trips_through_json() {
        let manifest = sample_manifest(vec![
            EntryKind::InstanceMeta,
            EntryKind::World,
            EntryKind::Mod,
        ]);
        let json = serde_json::to_string(&manifest).unwrap();
        let back: ExportPackage = serde_json::from_str(&json).unwrap();
        assert_eq!(back.entries.len(), 3);
        assert_eq!(back.version, EXPORT_PACKAGE_VERSION);
    }
}

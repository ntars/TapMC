//! AI 门禁（R-TAP-06）。
//!
//! 门禁关时，任何 AI 代码路径**不得执行**。不是「执行了但结果不用」——
//! 那个区别看起来小，实际上是「有没有联网」的区别。
//!
//! 曾经出过的实现是「先调模型，再把结果丢弃」：日志里能看到请求，
//! 门禁形同虚设。所以这里的设计是：`AiGate` 是**所有** AI 调用的
//! 必经之路，且判据可以机验（见 `tests/gate.rs`）。

use serde::{Deserialize, Serialize};

/// 六项能力（手册 §6.10.1）。**对外只有这六个名字**。
///
/// 为什么六项各自独立、而不是一个总开关：六项的后果完全不同——
/// 崩溃分析只读日志，写完整模组会落磁盘并跑 gradle，接管操作会动用户实例。
/// 一个总开关把「读日志」和「改文件」捆在一起授权，等于没有授权粒度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiFeature {
    /// 崩溃分析：读日志、匹配本地规则库，未命中时才问模型。
    CrashAnalysis,
    /// 写数据包：生成 `datapack/` 下的 JSON 并落盘。
    WriteDatapack,
    /// 写脚本：生成 KubeJS / CraftTweaker 脚本并落盘。
    WriteScript,
    /// 写完整模组：生成完整模组工程并执行 `gradle build`。
    WriteFullMod,
    /// 接管操作：下载 / 改设置 / 启动 / 开服 / 执行命令，逐动作授权。
    Takeover,
    /// 陪玩：`azalea` 协议机器人连服务器，按行为白名单行动。
    Companion,
}

impl AiFeature {
    /// 六项全表。UI 遍历用，顺序即展示顺序。
    pub const ALL: [AiFeature; 6] = [
        AiFeature::CrashAnalysis,
        AiFeature::WriteDatapack,
        AiFeature::WriteScript,
        AiFeature::WriteFullMod,
        AiFeature::Takeover,
        AiFeature::Companion,
    ];

    /// 展示名。与手册、README、CLI `--help` 必须完全一致。
    pub fn label(self) -> &'static str {
        match self {
            AiFeature::CrashAnalysis => "崩溃分析",
            AiFeature::WriteDatapack => "写数据包",
            AiFeature::WriteScript => "写脚本",
            AiFeature::WriteFullMod => "写完整模组",
            AiFeature::Takeover => "接管操作",
            AiFeature::Companion => "陪玩",
        }
    }

    /// 是否写磁盘。三项写入能力必须在授权弹窗里单独标出来。
    pub fn writes_disk(self) -> bool {
        matches!(
            self,
            AiFeature::WriteDatapack | AiFeature::WriteScript | AiFeature::WriteFullMod
        )
    }

    /// 是否需要逐动作二次确认（只有接管操作）。
    pub fn needs_per_action_confirm(self) -> bool {
        self == AiFeature::Takeover
    }
}

/// 权限位（R-TAP-07）。工具声明自己需要哪一位，门禁按位比对。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// 读日志。
    ReadLogs,
    /// 写实例目录。
    WriteInstance,
    /// 执行构建（gradle 等）。
    RunBuild,
    /// 下载模组。
    DownloadMods,
    /// 改设置文件。
    ModifySettings,
    /// 启动 / 停止游戏。
    LaunchGame,
    /// 起 / 停服务端。
    StartServer,
    /// 执行任意命令。**默认禁用**。
    ExecuteCommand,
    /// 陪玩动作。
    PlayBot,
    /// 出网拉取（只读元数据）。
    NetFetch,
}

impl Permission {
    /// 权限归属哪一项能力。用于门禁判定：能力没授权 → 权限位不成立。
    pub fn owned_by(self) -> AiFeature {
        match self {
            Permission::ReadLogs | Permission::NetFetch => AiFeature::CrashAnalysis,
            Permission::WriteInstance => AiFeature::WriteDatapack,
            Permission::RunBuild => AiFeature::WriteFullMod,
            Permission::DownloadMods
            | Permission::ModifySettings
            | Permission::LaunchGame
            | Permission::StartServer
            | Permission::ExecuteCommand => AiFeature::Takeover,
            Permission::PlayBot => AiFeature::Companion,
        }
    }
}

/// 门禁。持有总闸与已授权能力，是所有 AI 调用的唯一入口。
#[derive(Debug, Clone, Default)]
pub struct AiGate {
    enabled: bool,
    granted: Vec<AiFeature>,
}

impl AiGate {
    /// 构造一个全关的门禁。默认值就是全关——默认开是错的。
    pub fn new() -> Self {
        Self {
            enabled: false,
            granted: Vec::new(),
        }
    }

    /// 总闸状态。
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 开 / 关总闸。**关总闸同时清空已授权项**——
    /// 如果只关总闸留着授权，下次一开总闸等于「全部默许」，
    /// 用户以为自己关过，实际从来没关干净。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.granted.clear();
        }
    }

    /// 授权一项。
    ///
    /// 总闸关着时授权**不会**顺手打开总闸：那是两个动作，
    /// 合并会让「点了一个开关」变成「开了两件事」。
    pub fn grant(&mut self, feature: AiFeature) {
        if !self.granted.contains(&feature) {
            self.granted.push(feature);
        }
    }

    /// 撤销一项。
    pub fn revoke(&mut self, feature: AiFeature) {
        self.granted.retain(|f| *f != feature);
    }

    /// 撤销全部。
    pub fn revoke_all(&mut self) {
        self.granted.clear();
    }

    /// 某项是否已授权。总闸关时恒为 false。
    pub fn allows(&self, feature: AiFeature) -> bool {
        self.enabled && self.granted.contains(&feature)
    }

    /// 某个权限位是否成立。工具执行前必须过这一关。
    pub fn allows_permission(&self, perm: Permission) -> bool {
        self.allows(perm.owned_by())
    }

    /// 已授权能力列表（快照）。
    pub fn granted(&self) -> &[AiFeature] {
        &self.granted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_fully_off() {
        let gate = AiGate::new();
        assert!(!gate.is_enabled());
        for f in AiFeature::ALL {
            assert!(!gate.allows(f), "{f:?} 默认必须关闭");
        }
    }

    #[test]
    fn grant_without_master_switch_stays_off() {
        let mut gate = AiGate::new();
        gate.grant(AiFeature::CrashAnalysis);
        // 授权了，但总闸没开，仍然不允许。
        assert!(!gate.allows(AiFeature::CrashAnalysis));
        assert!(!gate.is_enabled(), "授权不该顺手打开总闸");
    }

    #[test]
    fn turning_off_master_revokes_everything() {
        let mut gate = AiGate::new();
        gate.set_enabled(true);
        for f in AiFeature::ALL {
            gate.grant(f);
        }
        assert_eq!(gate.granted().len(), 6);

        gate.set_enabled(false);
        assert!(gate.granted().is_empty(), "关总闸必须清空全部授权");
    }

    #[test]
    fn permission_follows_feature() {
        let mut gate = AiGate::new();
        gate.set_enabled(true);
        gate.grant(AiFeature::CrashAnalysis);

        assert!(gate.allows_permission(Permission::ReadLogs));
        // 只授权了崩溃分析，写实例不应该放行。
        assert!(!gate.allows_permission(Permission::WriteInstance));
        assert!(!gate.allows_permission(Permission::ExecuteCommand));
    }

    #[test]
    fn six_features_are_all_distinct() {
        let mut seen = Vec::new();
        for f in AiFeature::ALL {
            assert!(!seen.contains(&f), "六项不能重复");
            seen.push(f);
        }
        assert_eq!(seen.len(), 6);
    }
}

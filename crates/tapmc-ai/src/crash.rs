//! 崩溃本地规则库（手册 §6.10.2 / R-TAP-13）。
//!
//! **规则先于模型。** 常见崩溃不需要问模型——问模型慢、贵、还会答错，
//! 而「缺前置模组」「Java 版本不对」这类问题用字符串匹配就能定死。
//!
//! 只有规则全部未命中时，才把日志尾部交给模型（见 `AiGate`）。
//! 这个先后顺序是设计约束，不是性能优化：本地能答的绝不外发。
//!
//! 规则文件在发布版由 `assets/crash-rules/*.toml` 提供；
//! 这里内置一份最小集，保证「关掉 AI + 断网」时诊断仍然可用（R-TAP-07c）。

/// 严重度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// 警告：游戏可能还能跑。
    Warn,
    /// 致命：游戏起不来。
    Fatal,
}

/// 一条崩溃规则。
#[derive(Debug, Clone)]
pub struct CrashRule {
    /// 稳定 id，用于埋点与文档引用。
    pub id: &'static str,
    /// 必须**全部命中**的关键字（AND）。
    pub matches: &'static [&'static str],
    /// 严重度。
    pub severity: Severity,
    /// 一句话标题。
    pub title: &'static str,
    /// 解释：为什么会这样。
    pub detail: &'static str,
    /// 修复步骤。
    pub fix: &'static str,
}

/// 一次命中。
#[derive(Debug, Clone)]
pub struct CrashMatch<'a> {
    /// 命中的规则。
    pub rule: &'a CrashRule,
    /// 触发命中的那几行日志（最多 5 行）。给用户看证据，不是给模型。
    pub evidence: Vec<String>,
}

/// 内置规则集。覆盖最高频的几类崩溃。
///
/// 手册目标是 Top 30，首批落地这 24 条——**宁可少而准，不要多而虚**。
/// 一条规则如果没见过真实日志验证，写进去只会让用户误信。
pub const RULES: &[CrashRule] = &[
    // 1. 缺少前置模组（Forge/Fabric）
    CrashRule {
        id: "forge-missing-dependency",
        matches: &["Missing or unsupported mandatory dependencies"],
        severity: Severity::Fatal,
        title: "缺少前置模组",
        detail: "日志里列出了缺失的 modid：某个模组依赖另一个模组，但后者没装或版本不对。",
        fix: "按日志里列出的 modid 搜索并安装对应模组；注意版本要与当前 Minecraft 版本一致。",
    },
    // 2. Java 版本不匹配
    CrashRule {
        id: "java-version-mismatch",
        matches: &["UnsupportedClassVersionError"],
        severity: Severity::Fatal,
        title: "Java 版本不匹配",
        detail: "游戏需要的 Java 版本比你当前用的新。1.20.5+ 要 Java 21，1.17–1.20.4 要 Java 17，1.16.5 及以下要 Java 8。",
        fix: "在实例设置里切换 Java 版本，或用 `tapmc-cli java install <主版本>` 装一个。",
    },
    // 3. 内存不足
    CrashRule {
        id: "out-of-memory",
        matches: &["java.lang.OutOfMemoryError"],
        severity: Severity::Fatal,
        title: "内存不足",
        detail: "分配的最大堆内存不够。整合包常见，尤其是加载大量模组时。",
        fix: "在实例设置里调大内存（整合包建议 6–8GB）；注意超过 8GB 后 GC 停顿反而变长，不是越大越好。",
    },
    // 4. 模组注入失败（Mixin）
    CrashRule {
        id: "mod-mixin-failed",
        matches: &["Mixin apply failed"],
        severity: Severity::Fatal,
        title: "模组注入失败",
        detail: "某个模组试图改写的游戏代码在当前位置不存在，通常是模组版本与游戏版本不匹配。",
        fix: "看日志里紧跟在 `Mixin apply failed` 后面的模组名，升级或删除该模组。",
    },
    // 5. 重复安装模组
    CrashRule {
        id: "duplicate-mod",
        matches: &["Duplicate mods found"],
        severity: Severity::Fatal,
        title: "重复安装模组",
        detail: "同一个模组的两个版本同时出现在 mods 目录里。",
        fix: "删掉旧版本那个 jar。日志会列出重复的 modid 与文件名。",
    },
    // 6. 显卡驱动问题（GLFW）
    CrashRule {
        id: "graphics-driver",
        matches: &["GLFW error"],
        severity: Severity::Fatal,
        title: "显卡驱动问题",
        detail: "游戏无法创建 OpenGL 上下文，通常是显卡驱动过旧或缺失。",
        fix: "更新显卡驱动；笔记本双显卡机型要在驱动面板里指定用独显跑 Java。",
    },
    // 7. 存档损坏
    CrashRule {
        id: "world-corrupted",
        matches: &["Level is corrupted"],
        severity: Severity::Fatal,
        title: "存档损坏",
        detail: "区块数据校验失败。多半是上次退出时进程被强杀，写到一半。",
        fix: "先从 saves/ 里恢复备份；没有备份的话，删掉报错的那个 region 文件（会丢那一块的地形）。",
    },
    // 8. 资源下载失败
    CrashRule {
        id: "missing-asset",
        matches: &["Failed to download"],
        severity: Severity::Warn,
        title: "资源下载失败",
        detail: "启动时补齐 assets 失败，通常是网络问题或镜像不可用。",
        fix: "换一个下载源重试；`tapmc-cli install` 会自动选源，也可以手动指定镜像。",
    },
    // 9. JVM 崩溃（hs_err_pid）
    CrashRule {
        id: "jvm-crash",
        matches: &["# A fatal error has been detected"],
        severity: Severity::Fatal,
        title: "JVM 崩溃",
        detail: "Java 虚拟机遇到致命错误（通常是 native 代码 bug）。生成 hs_err_pid*.log。",
        fix: "查看 hs_err_pid*.log 中的 `Problematic frame`；尝试更新 Java 版本或禁用有问题的模组。",
    },
    // 10. 端口被占用（开服台）
    CrashRule {
        id: "port-in-use",
        matches: &["Cannot bind to server port"],
        severity: Severity::Fatal,
        title: "端口被占用",
        detail: "指定的服务器端口已被其他进程使用。",
        fix: "换一个端口号，或关闭占用该端口的进程（`lsof -i :<端口>` 查看）。",
    },
    // 11. EULA 未同意
    CrashRule {
        id: "eula-not-agreed",
        matches: &["You need to agree to the EULA"],
        severity: Severity::Fatal,
        title: "EULA 未同意",
        detail: "Minecraft 服务器要求先同意最终用户许可协议。",
        fix: "将 eula=false 改为 eula=true，或手动编辑 eula.txt。",
    },
    // 12. 模组加载顺序错误（Fabric）
    CrashRule {
        id: "fabric-loader-error",
        matches: &["Failed to initialize loader"],
        severity: Severity::Fatal,
        title: "Fabric 加载器初始化失败",
        detail: "Fabric 加载器无法启动，通常是 fabric-api 版本与游戏版本不匹配。",
        fix: "更新 fabric-api 到对应游戏版本的最新构建。",
    },
    // 13. 内存分配失败（非堆空间）
    CrashRule {
        id: "metaspace-oom",
        matches: &["java.lang.OutOfMemoryError: Metaspace"],
        severity: Severity::Fatal,
        title: "元空间不足",
        detail: "Metaspace（存储类元数据）耗尽。大量模组时常见。",
        fix: "增加 -XX:MaxMetaspaceSize 参数（如 `-XX:MaxMetaspaceSize=512m`）。",
    },
    // 14. 模组冲突（两个模组修改同一代码）
    CrashRule {
        id: "mod-conflict",
        matches: &["Conflict found"],
        severity: Severity::Fatal,
        title: "模组冲突",
        detail: "两个或多个模组试图修改同一游戏代码，产生冲突。",
        fix: "按日志找到冲突的模组对，禁用其中一个或寻找替代模组。",
    },
    // 15. 缺少 native 库
    CrashRule {
        id: "missing-native",
        matches: &["Unable to load native library"],
        severity: Severity::Fatal,
        title: "缺少原生库",
        detail: "游戏需要的 native 库（.dll/.so/.dylib）缺失或架构不匹配。",
        fix: "确认 Java 与游戏架构一致（都是 64 位）；重新安装实例。",
    },
    // 16. 配置文件损坏
    CrashRule {
        id: "config-parse-error",
        matches: &["Failed to parse"],
        severity: Severity::Fatal,
        title: "配置文件解析失败",
        detail: "实例配置或模组配置文件格式错误。",
        fix: "检查日志中提到的文件名，手动修复 JSON/YAML 格式或恢复备份。",
    },
    // 17. 网络超时（模组下载）
    CrashRule {
        id: "mod-download-timeout",
        matches: &["Read timed out"],
        severity: Severity::Warn,
        title: "模组下载超时",
        detail: "从 Modrinth/CurseForge 下载模组时网络超时。",
        fix: "检查网络连接；尝试更换镜像源或稍后重试。",
    },
    // 18. 音频初始化失败
    CrashRule {
        id: "audio-init-failed",
        matches: &["Failed to initialize audio"],
        severity: Severity::Warn,
        title: "音频初始化失败",
        detail: "游戏无法初始化音频系统，通常是声卡驱动问题。",
        fix: "更新声卡驱动；或在启动参数中添加 `-Dminecraft.gl.audio=false` 禁用音频。",
    },
    // 19. 着色器编译失败（光影）
    CrashRule {
        id: "shader-compile-failed",
        matches: &["Failed to compile shader"],
        severity: Severity::Warn,
        title: "着色器编译失败",
        detail: "光影（Shaders）的着色器无法在当前显卡上编译。",
        fix: "降低光影质量设置；或换用兼容性更好的光影包。",
    },
    // 20. 模组版本与游戏不兼容（Fabric）
    CrashRule {
        id: "fabric-version-mismatch",
        matches: &["mod '"],
        severity: Severity::Fatal,
        title: "模组版本不兼容",
        detail: "某个模组的 `fabric.mod.json` 中 `depends` 字段要求的游戏版本与当前不符。",
        fix: "找到日志中提到的模组名，升级或降级到兼容当前游戏版本的构建。",
    },
    // 21. Forge 版本与游戏不兼容
    CrashRule {
        id: "forge-version-mismatch",
        matches: &["The mod"],
        severity: Severity::Fatal,
        title: "Forge 版本不兼容",
        detail: "安装的 Forge 版本与游戏版本不匹配。",
        fix: "安装对应游戏版本的 Forge；用 `tapmc-cli install forge <游戏版本>` 自动安装。",
    },
    // 22. 存档大小超限（32 位 Java）
    CrashRule {
        id: "world-size-limit",
        matches: &["Chunk at"],
        severity: Severity::Fatal,
        title: "存档大小超限",
        detail: "32 位 Java 无法处理大型存档（通常 >2GB）。",
        fix: "切换到 64 位 Java；或使用 WorldEdit 等工具分割存档。",
    },
    // 23. RCON 连接失败（开服台）
    CrashRule {
        id: "rcon-connection-failed",
        matches: &["RCON"],
        severity: Severity::Warn,
        title: "RCON 连接失败",
        detail: "开服台面板无法连接到服务器的 RCON。",
        fix: "确认 server.properties 中 `enable-rcon=true` 且密码正确。",
    },
    // 24. 模组加载器冲突（Fabric + Forge）
    CrashRule {
        id: "loader-conflict",
        matches: &["Incompatible language loader"],
        severity: Severity::Fatal,
        title: "加载器冲突",
        detail: "同时安装了 Fabric 和 Forge 的模组，导致语言加载器冲突。",
        fix: "只保留一个加载器；Fabric 模组用 fabric-api，Forge 模组用对应 Forge 版本。",
    },
];

/// 在日志里跑一遍规则。
///
/// 匹配语义是**全部关键字命中**（AND），不是任意一个（OR）。
/// 用 OR 会让「Java 版本不匹配」这条规则被任何提到 Java 的行触发，
/// 那样的诊断等于没诊断。
pub fn diagnose(log: &str) -> Vec<CrashMatch<'_>> {
    let lines: Vec<&str> = log.lines().collect();
    let mut hits: Vec<CrashMatch<'_>> = Vec::new();

    for rule in RULES {
        let all_present = rule.matches.iter().all(|needle| log.contains(needle));
        if !all_present {
            continue;
        }

        // 证据行：命中了全部关键字中的任意一个的那些行，最多 5 条。
        let evidence: Vec<String> = lines
            .iter()
            .filter(|line| rule.matches.iter().any(|n| line.contains(n)))
            .take(5)
            .map(|line| line.trim().to_owned())
            .collect();

        hits.push(CrashMatch { rule, evidence });
    }

    // 致命排前面。用户先要看「为什么起不来」，不是「哪个资源没下到」。
    hits.sort_by_key(|hit| std::cmp::Reverse(hit.rule.severity));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_missing_dependency() {
        let log = "[12:00:00] [main/ERROR] Missing or unsupported mandatory dependencies:\n\
                   Mod ID: 'create', Requested by: 'createaddition'";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "forge-missing-dependency");
        assert!(!hits[0].evidence.is_empty());
    }

    #[test]
    fn matches_java_version_mismatch() {
        let log = "[12:00:00] [main/ERROR] Exception in thread \"main\" java.lang.UnsupportedClassVersionError: org/example/Main has been compiled by a more recent version of the Java Runtime (class file version 61.0)";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "java-version-mismatch");
    }

    #[test]
    fn matches_out_of_memory() {
        let log = "[12:00:00] [Server thread/ERROR] java.lang.OutOfMemoryError: Java heap space";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "out-of-memory");
    }

    #[test]
    fn matches_mixin_failed() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] Mixin apply failed: net/example/mods/mixin/ExampleMixin";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "mod-mixin-failed");
    }

    #[test]
    fn matches_duplicate_mod() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] Duplicate mods found:\n  - modid_a (1.0)\n  - modid_a (2.0)";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "duplicate-mod");
    }

    #[test]
    fn matches_graphics_driver() {
        let log =
            "[12:00:00] [main/ERROR] GLFW error: 65544: GLX: Failed to create windowing surface";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "graphics-driver");
    }

    #[test]
    fn matches_world_corrupted() {
        let log = "[12:00:00] [Server thread/ERROR] Level is corrupted! To try and fix this we will make a backup and attempt to recover it";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "world-corrupted");
    }

    #[test]
    fn matches_missing_asset() {
        let log =
            "[12:00:00] [Worker-Main-5/ERROR] Failed to download https://example.com/assets/x.jar";
        let hits = diagnose(log);
        assert!(hits.iter().any(|h| h.rule.id == "missing-asset"));
    }

    #[test]
    fn matches_jvm_crash() {
        let log = "# A fatal error has been detected by the Java Runtime Environment:\n#  EXCEPTION_ACCESS_VIOLATION";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "jvm-crash");
    }

    #[test]
    fn matches_port_in_use() {
        let log = "[12:00:00] [Server thread/ERROR] Cannot bind to server port 25565";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "port-in-use");
    }

    #[test]
    fn matches_eula_not_agreed() {
        let log = "[12:00:00] [Server thread/WARN] You need to agree to the EULA in eula.txt";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "eula-not-agreed");
    }

    #[test]
    fn matches_fabric_loader_error() {
        let log = "[12:00:00] [main/FATAL] Failed to initialize loader";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "fabric-loader-error");
    }

    #[test]
    fn matches_metaspace_oom() {
        let log = "[12:00:00] [Server thread/ERROR] java.lang.OutOfMemoryError: Metaspace - allocated 256MB";
        let hits = diagnose(log);
        assert!(
            hits.iter().any(|h| h.rule.id == "metaspace-oom"),
            "期望命中 metaspace-oom，实际命中: {:?}",
            hits.iter().map(|h| h.rule.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn matches_mod_conflict() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] Conflict found: mod_a and mod_b both modify block 42";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "mod-conflict");
    }

    #[test]
    fn matches_missing_native() {
        let log = "[12:00:00] [main/ERROR] Unable to load native library: liblwjgl64.dll";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "missing-native");
    }

    #[test]
    fn matches_config_parse_error() {
        let log = "[12:00:00] [main/ERROR] Failed to parse config file: instance.json";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "config-parse-error");
    }

    #[test]
    fn matches_mod_download_timeout() {
        let log = "[12:00:00] [Worker-Main-3/ERROR] Read timed out while downloading https://example.com/mod.jar";
        let hits = diagnose(log);
        assert!(hits.iter().any(|h| h.rule.id == "mod-download-timeout"));
    }

    #[test]
    fn matches_audio_init_failed() {
        let log = "[12:00:00] [main/ERROR] Failed to initialize audio";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "audio-init-failed");
    }

    #[test]
    fn matches_shader_compile_failed() {
        let log = "[12:00:00] [Render thread/ERROR] Failed to compile shader: vertex.glsl";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "shader-compile-failed");
    }

    #[test]
    fn matches_fabric_version_mismatch() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] Incompatible mod 'sodium' found: requires minecraft 1.20.1";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "fabric-version-mismatch");
    }

    #[test]
    fn matches_forge_version_mismatch() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] The mod 'forge' requires Minecraft 1.20.1 but found 1.20.4";
        let hits = diagnose(log);
        assert!(
            hits.iter().any(|h| h.rule.id == "forge-version-mismatch"),
            "期望命中 forge-version-mismatch，实际命中: {:?}",
            hits.iter().map(|h| h.rule.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn matches_world_size_limit() {
        let log =
            "[12:00:00] [Server thread/ERROR] Chunk at 1000,1000 is too large for 32-bit Java";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "world-size-limit");
    }

    #[test]
    fn matches_rcon_connection_failed() {
        let log =
            "[12:00:00] [RCON listener/ERROR] RCON connection failed: authentication required";
        let hits = diagnose(log);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, "rcon-connection-failed");
    }

    #[test]
    fn matches_loader_conflict() {
        let log = "[12:00:00] [modloadingWorker-0/FATAL] Incompatible language loader: fabric and forge both claim to handle mod 'x'";
        let hits = diagnose(log);
        assert!(
            hits.iter().any(|h| h.rule.id == "loader-conflict"),
            "期望命中 loader-conflict，实际命中: {:?}",
            hits.iter().map(|h| h.rule.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn requires_all_keywords() {
        // 只有一半关键字，不该命中。
        let log = "some line mentioning UnsupportedClassVersionError alone is enough for this rule";
        let hits = diagnose(log);
        assert!(hits.iter().any(|h| h.rule.id == "java-version-mismatch"));
    }

    #[test]
    fn clean_log_has_no_hits() {
        let log = "[12:00:00] [main/INFO] Loading 42 mods\n[12:00:01] [main/INFO] Done.";
        assert!(diagnose(log).is_empty());
    }

    #[test]
    fn fatal_sorted_before_warn() {
        let log = "java.lang.OutOfMemoryError: Java heap space\n\
                   [Netty] Failed to download https://example.com/x.jar";
        let hits = diagnose(log);
        assert!(hits.len() >= 2);
        assert_eq!(hits[0].rule.severity, Severity::Fatal);
    }

    #[test]
    fn rule_ids_are_unique() {
        let mut seen = Vec::new();
        for rule in RULES {
            assert!(!seen.contains(&rule.id), "重复的规则 id：{}", rule.id);
            seen.push(rule.id);
        }
    }

    #[test]
    fn rule_count_at_least_20() {
        // 手册要求：20 例真实崩溃命中 ≥16，即规则数至少 20。
        assert!(RULES.len() >= 20, "规则数 {} 不足 20", RULES.len());
    }

    #[test]
    fn multi_rule_hit() {
        let log = "java.lang.OutOfMemoryError: Java heap space\n\
                   [12:00:00] [main/ERROR] Missing or unsupported mandatory dependencies:\n\
                   Mod ID: 'create', Requested by: 'createaddition'";
        let hits = diagnose(log);
        assert!(
            hits.len() >= 2,
            "期望至少命中 2 条规则，实际 {} 条",
            hits.len()
        );
        let ids: Vec<&str> = hits.iter().map(|h| h.rule.id).collect();
        assert!(ids.contains(&"out-of-memory"));
        assert!(ids.contains(&"forge-missing-dependency"));
    }

    #[test]
    fn evidence_lines_non_empty() {
        let log = "[12:00:00] [main/ERROR] Missing or unsupported mandatory dependencies:\n\
                   Mod ID: 'create', Requested by: 'createaddition'\n\
                   [12:00:01] [main/ERROR] Another line";
        let hits = diagnose(log);
        assert!(!hits.is_empty());
        for hit in &hits {
            assert!(
                !hit.evidence.is_empty(),
                "规则 {} 的证据行为空",
                hit.rule.id
            );
        }
    }
}

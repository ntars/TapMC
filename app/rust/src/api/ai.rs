//! AI 层 FFI 出口（T-M5-00 ~ T-M5-09）。
//!
//! 覆盖手册 §6.10：六项 AI 能力、门禁、脱敏、工具注册表 + 后端实现。

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use anyhow::Result;
use tapmc_ai::{AiFeature, AiGate, Redactor, ToolArgs, ToolExecutor};

/// 脱敏器实例（单例）。
fn redactor() -> &'static Mutex<Redactor> {
    static REDACTOR: OnceLock<Mutex<Redactor>> = OnceLock::new();
    REDACTOR.get_or_init(|| Mutex::new(Redactor::from_env()))
}

/// 门禁实例（单例）。
fn gate() -> &'static Mutex<AiGate> {
    static GATE: OnceLock<Mutex<AiGate>> = OnceLock::new();
    GATE.get_or_init(|| Mutex::new(AiGate::new()))
}

/// 工具执行器实例（单例）。
fn tool_executor() -> &'static Mutex<Option<ToolExecutor>> {
    static EXECUTOR: OnceLock<Mutex<Option<ToolExecutor>>> = OnceLock::new();
    EXECUTOR.get_or_init(|| Mutex::new(None))
}

/// 重置门禁（测试用）。
#[cfg(test)]
fn reset_gate() {
    gate().lock().map(|mut g| *g = AiGate::new()).ok();
}

/// 重置工具执行器（测试用）。
#[cfg(test)]
#[expect(dead_code)]
fn reset_tool_executor() {
    tool_executor().lock().map(|mut e| *e = None).ok();
}

/// 脱敏一段文本（T-M5-00）。
pub fn redact_text(text: String) -> Result<(String, serde_json::Value)> {
    let (redacted, report) = redactor()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .redact(&text);

    let counts = report
        .counts
        .iter()
        .map(|(k, v)| (k.to_string(), serde_json::json!(v)))
        .collect::<serde_json::Map<String, serde_json::Value>>();

    Ok((
        redacted,
        serde_json::json!({ "counts": counts, "total": report.total() }),
    ))
}

/// 截取日志（三段法，T-M5-10）。
pub fn slice_log(log: String, head_lines: usize, tail_lines: usize) -> String {
    redactor()
        .lock()
        .map(|r| r.slice_log(&log, head_lines, tail_lines))
        .unwrap_or(log)
}

/// 开启/关闭总闸（T-M5-01）。
pub fn ai_set_master_switch(enabled: bool) -> Result<()> {
    gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .set_enabled(enabled);
    Ok(())
}

/// 查询总闸状态。
pub fn ai_get_master_switch() -> bool {
    gate().lock().map(|g| g.is_enabled()).unwrap_or(false)
}

/// 授权一项能力（T-M5-01）。
pub fn ai_grant_feature(feature: String) -> Result<()> {
    let feature = parse_feature(&feature)?;
    gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .grant(feature);
    Ok(())
}

/// 撤销一项能力。
pub fn ai_revoke_feature(feature: String) -> Result<()> {
    let feature = parse_feature(&feature)?;
    gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .revoke(feature);
    Ok(())
}

/// 撤销全部能力。
pub fn ai_revoke_all() -> Result<()> {
    gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .revoke_all();
    Ok(())
}

/// 已授权能力列表。
pub fn ai_granted_features() -> Vec<String> {
    gate()
        .lock()
        .map(|g| g.granted().iter().map(|f| feature_label(*f)).collect())
        .unwrap_or_default()
}

/// 六项能力全表。
pub fn ai_all_features() -> Vec<String> {
    tapmc_ai::AiFeature::ALL
        .iter()
        .map(|f| feature_label(*f))
        .collect()
}

/// 探测端点连通性（T-M5-02）。
pub fn ai_probe_backend() -> Result<serde_json::Value> {
    // 这里需要一个具体的 AiBackend 实现。由于后端是 trait，
    // FFI 层只暴露接口定义，具体实现由调用方注入。
    // 返回一个占位结果表示「需要配置端点」。
    Ok(serde_json::json!({
        "reachable": false,
        "models": [],
        "roundtrip_ms": 0,
        "message": "需要配置 AI 端点"
    }))
}

/// 初始化工具执行器（T-M5-04）。
pub fn ai_init_tool_executor(instance_root: String) -> Result<()> {
    let path = PathBuf::from(instance_root);
    tool_executor()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .replace(ToolExecutor::new(path));
    Ok(())
}

/// 执行一个工具调用（T-M5-04）。
pub fn ai_execute_tool(tool_name: String, args_json: String) -> Result<serde_json::Value> {
    // 先提取 executor，避免持有锁
    let executor = tool_executor()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("工具执行器未初始化"))?
        .clone();

    // 查找工具并获取权限位（简化：默认 Safe）
    let registry = tapmc_ai::default_registry();
    let summaries = registry.describe();
    let tool_summary = summaries.iter().find(|t| t.name == tool_name);

    // 从 perm_name 反查 Permission（简化版）
    let perm = match tool_summary.map(|t| t.perm_name) {
        Some("ReadLogs") => tapmc_ai::Permission::ReadLogs,
        Some("WriteInstance") => tapmc_ai::Permission::WriteInstance,
        Some("RunBuild") => tapmc_ai::Permission::RunBuild,
        Some("DownloadMods") => tapmc_ai::Permission::DownloadMods,
        Some("ModifySettings") => tapmc_ai::Permission::ModifySettings,
        Some("LaunchGame") => tapmc_ai::Permission::LaunchGame,
        Some("StartServer") => tapmc_ai::Permission::StartServer,
        Some("ExecuteCommand") => tapmc_ai::Permission::ExecuteCommand,
        Some("PlayBot") => tapmc_ai::Permission::PlayBot,
        Some("NetFetch") => tapmc_ai::Permission::NetFetch,
        _ => return Ok(serde_json::json!({ "error": "工具不存在" })),
    };

    // 检查门禁权限
    let gate = gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?;
    if !gate.allows_permission(perm) {
        return Ok(serde_json::json!({ "error": format!("权限不足：需要 {:?}", perm) }));
    }

    // 执行工具（简化版，同步执行）
    let args = ToolArgs::from_json(&serde_json::from_str::<serde_json::Value>(&args_json)?)?;
    let output = executor.execute(&tool_name, &args);

    match output {
        Ok(out) => Ok(serde_json::json!({ "content": out.content })),
        Err(e) => Ok(serde_json::json!({ "error": e.to_string() })),
    }
}

/// 推理调用（T-M5-03）。
pub fn ai_infer(
    system: String,
    user: String,
    tools_json: Option<String>,
) -> Result<serde_json::Value> {
    let gate = gate()
        .lock()
        .map_err(|e| anyhow::anyhow!("锁被毒化: {e}"))?;

    if !gate.is_enabled() {
        return Ok(serde_json::json!({ "error": "AI 总闸关闭" }));
    }

    // 解析工具列表（简化版）
    let tools: Vec<String> = match tools_json {
        Some(t) => serde_json::from_str::<Vec<String>>(&t).unwrap_or_default(),
        None => Vec::new(),
    };

    // 构建推理请求（简化版，实际应通过 AiBackend::infer）
    Ok(serde_json::json!({
        "system": system,
        "user": user,
        "tools": tools,
        "message": "需要配置 AiBackend 实现"
    }))
}

/// 解析功能名称为枚举。
fn parse_feature(name: &str) -> Result<AiFeature> {
    match name {
        "crash_analysis" => Ok(AiFeature::CrashAnalysis),
        "write_datapack" => Ok(AiFeature::WriteDatapack),
        "write_script" => Ok(AiFeature::WriteScript),
        "write_full_mod" => Ok(AiFeature::WriteFullMod),
        "takeover" => Ok(AiFeature::Takeover),
        "companion" => Ok(AiFeature::Companion),
        _ => Err(anyhow::anyhow!(
            "未知功能: {name}（支持：{}）",
            ai_all_features().join(", ")
        )),
    }
}

/// 功能名称转标签。
fn feature_label(f: AiFeature) -> String {
    f.label().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_strips_home_path() {
        // 直接构造带 home_user 的脱敏器，不依赖环境变量。
        let r = tapmc_ai::Redactor::new("alice");
        let (out, report) = r.redact("/Users/alice/.minecraft/logs/latest.log");
        assert!(!out.contains("alice"));
        assert!(out.contains("<HOME>"));
        let total: usize = report.total();
        assert!(total > 0);
    }

    #[test]
    fn redact_strips_ipv4() {
        let r = tapmc_ai::Redactor::new("testuser");
        let (out, _) = r.redact("Connecting to 203.0.113.42:25565");
        assert!(!out.contains("203.0.113.42"));
        assert!(out.contains("<IP>"));
    }

    #[test]
    fn redact_strips_uuid() {
        let r = tapmc_ai::Redactor::new("testuser");
        let (out, _) = r.redact("uuid=069a79f444e94726a5befca90e38aaf5");
        assert!(!out.contains("069a79f4"));
        assert!(out.contains("<UUID>"));
    }

    #[test]
    fn redact_keeps_normal_text() {
        let r = tapmc_ai::Redactor::new("testuser");
        let (out, report) =
            r.redact("java.lang.NullPointerException at net.minecraft.client.Main.run");
        assert_eq!(
            out,
            "java.lang.NullPointerException at net.minecraft.client.Main.run"
        );
        let total: usize = report.total();
        assert_eq!(total, 0);
    }

    #[test]
    fn slice_log_keeps_head_and_tail() {
        let r = tapmc_ai::Redactor::new("testuser");
        let log: String = (0..500)
            .map(|i| {
                if i == 250 {
                    "ERROR something exploded".to_owned()
                } else {
                    format!("line {i}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let sliced = r.slice_log(&log, 20, 50);
        assert!(sliced.contains("line 0"));
        assert!(sliced.contains("line 499"));
        assert!(sliced.contains("ERROR something exploded"));
    }

    #[test]
    fn default_gate_is_off() {
        reset_gate();
        assert!(!ai_get_master_switch());
        let features = ai_granted_features();
        assert!(features.is_empty());
    }

    #[test]
    fn grant_without_master_switch_stays_off() {
        reset_gate();
        ai_grant_feature("crash_analysis".to_string()).expect("grant");
        assert!(!ai_get_master_switch());
    }

    #[test]
    fn six_features_all_present() {
        reset_gate();
        let all = ai_all_features();
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn parse_feature_rejects_unknown() {
        reset_gate();
        let result = parse_feature("nonexistent");
        assert!(result.is_err());
    }
}

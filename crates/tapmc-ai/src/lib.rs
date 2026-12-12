//! # tapmc-ai
//!
//! AI 层（手册 §6.10）。六项能力：崩溃分析 / 写数据包 / 写脚本 / 写完整模组 /
//! 接管操作 / 陪玩。六项各自独立开关，默认全关。
//!
//! ## 这个 crate 的核心不是「让 AI 做事」，是「AI 做错时谁兜底」
//!
//! 三条设计红线，任何改动不许绕过：
//!
//! 1. **`AiGate` 是唯一入口**（R-TAP-06）。门禁关时不是「调了不用」，是**根本不调**。
//! 2. **AI 只能调用注册表里的工具**（R-TAP-07b）。`Forbidden` 级工具不进模型可见列表——
//!    看不见的东西无法被提示注入利用。
//! 3. **出网前必须过 `redact`**（R-TAP-07a）。脱敏点在 `AiBackend::infer` 内部，
//!    不在调用方。放在调用方等于给每个调用点一次忘记的机会。
//!
//! ## 为什么 `AiBackend` 是 trait 而不是 enum
//!
//! 为了在测试里塞 mock transport——门禁测试要断言「关掉 AI 时 hit_count == 0」，
//! 没有 mock 就断不了。这条判据不能靠自觉，必须能机验。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod backend;
pub mod crash;
pub mod gate;
pub mod redact;
pub mod tools;
pub mod tools_exec;

use std::future::Future;
use std::pin::Pin;

pub use backend::{GatewayBackend, LlamaBackend};
pub use crash::{diagnose, CrashMatch, CrashRule, Severity};
pub use gate::{AiFeature, AiGate, Permission};
pub use redact::{RedactionReport, Redactor};
pub use tools::{
    default_registry, Danger, Tool, ToolArgs, ToolError, ToolOutput, ToolRegistry, ToolSummary,
};
pub use tools_exec::ToolExecutor;

/// 一次推理请求。字段刻意做得窄——请求体每多一个字段，
/// 就多一个可能把用户信息带出去的口子。
#[derive(Debug, Clone)]
pub struct InferRequest {
    /// 系统提示。由本 crate 固定生成，不接受调用方传入（防止调用方塞用户输入）。
    pub system: String,
    /// 用户消息。**必须已经过 `Redactor`**。
    pub user: String,
    /// 本次允许调用的工具名。只能来自 `ToolRegistry::visible_tools()`。
    pub tools: Vec<&'static str>,
    /// 采样温度。诊断与写码都用 0.2，不要在这里放开。
    pub temperature: f32,
}

impl InferRequest {
    /// 构造一个请求。`user` 必须是已脱敏内容。
    pub fn new(system: impl Into<String>, user: impl Into<String>) -> Self {
        Self {
            system: system.into(),
            user: user.into(),
            tools: Vec::new(),
            // 0.2 不是随手取的：诊断要可复现（同一份日志问两次得同一个结论），
            // 写代码要少发散。0.7 会让「同一崩溃给出五个答案」，用户会认为不可靠。
            temperature: 0.2,
        }
    }

    /// 挂上可见工具。**只能传 `ToolRegistry::visible_tools()` 的结果**，
    /// 传别的等于绕过了 `Forbidden` 过滤。
    pub fn with_tools(mut self, tools: Vec<&'static str>) -> Self {
        self.tools = tools;
        self
    }
}

/// 一次推理的产出。
#[derive(Debug, Clone)]
pub struct InferResponse {
    /// 模型说的话。未做任何可信性校验，展示前由 UI 标注「AI 生成」。
    pub text: String,
    /// 模型请求调用的工具。**每一条都必须再走一遍注册表校验**。
    pub calls: Vec<ToolCall>,
    /// 用量，用于成本提示。
    pub usage: Usage,
}

/// 模型请求的一次工具调用。
#[derive(Debug, Clone)]
pub struct ToolCall {
    /// 工具名。可能不在可见列表里（模型幻觉），执行前必须查表。
    pub name: String,
    /// 原始 JSON 参数。执行前必须过 schema。
    pub args: serde_json::Value,
}

/// token 用量。
#[derive(Debug, Clone, Copy, Default)]
pub struct Usage {
    /// 提示 token 数。
    pub prompt_tokens: u32,
    /// 生成 token 数。
    pub completion_tokens: u32,
}

/// AI 层错误。每个变体对应一类最常见的配置错误，
/// 因为「只说 AI 不可用」会让用户无从下手。
#[derive(Debug, thiserror::Error)]
pub enum AiError {
    /// 门禁关着（R-TAP-06）。
    #[error("AI 未启用")]
    Disabled,

    /// 端点连不上。
    #[error("连不上 {endpoint}：{source}")]
    Unreachable {
        /// 用户配置的端点。
        endpoint: String,
        /// 底层错误。
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    /// 认证失败。
    #[error("端点拒绝了这个 Key（HTTP {status}）")]
    Unauthorized {
        /// HTTP 状态码。
        status: u16,
    },

    /// 端点没返回可用模型。最常见原因是 URL 少了 `/v1`。
    #[error("端点没有返回可用模型，检查 URL 是否带 /v1")]
    NoModel,

    /// 超时。本地小模型首 token 慢，提示里要给出「调大超时」的下一步。
    #[error("模型 {seconds} 秒内没有回应")]
    Timeout {
        /// 配置的超时秒数。
        seconds: u64,
    },

    /// 模型输出了不合法的 JSON。
    #[error("模型输出不是合法 JSON：{0}")]
    BadJson(String),
}

/// AI 后端。所有能力都经由它，不许各处自己拼 HTTP。
pub trait AiBackend: Send + Sync {
    /// 唯一对外入口。**脱敏在这里做，不在调用方**（R-TAP-07a）。
    fn infer(
        &self,
        req: InferRequest,
    ) -> Pin<Box<dyn Future<Output = Result<InferResponse, AiError>> + Send + '_>>;

    /// 能力探测：`/models` 能通 + 一次最简 completion 能回。
    /// UI 用它决定「已连接」那个绿灯。
    fn probe(&self) -> Pin<Box<dyn Future<Output = Result<ProbeReport, AiError>> + Send + '_>>;
}

/// 探测结果。三段信息，对应三类最常见的配置错误。
#[derive(Debug, Clone)]
pub struct ProbeReport {
    /// 端点可达。
    pub reachable: bool,
    /// 拉到的模型名。空 = 端点没返回模型（通常是 URL 少 `/v1`）。
    pub models: Vec<String>,
    /// 一次最简 completion 的往返耗时（毫秒）。
    pub roundtrip_ms: u64,
}

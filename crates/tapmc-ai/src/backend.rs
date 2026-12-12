//! 后端实现：本地 llama-server 与 OpenAI 兼容网关（清单五.2/五.3）。
//!
//! 两条路径都走 `AiBackend` trait，调用方不知道底下是本地还是云端。
//! 脱敏在 `infer` 内部做（R-TAP-07a），两条路径共用同一个脱敏器。

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{
    AiBackend, AiError, InferRequest, InferResponse, ProbeReport, Redactor, ToolCall, Usage,
};

/// 本地 llama-server 后端。
///
/// 默认端口 8080，OpenAI 兼容 API（`/v1/chat/completions` + `/v1/models`）。
/// 运行时按需下载 llama-server 可执行文件（清单五.2），这个后端只负责 HTTP 调用。
pub struct LlamaBackend {
    base_url: String,
    redactor: Redactor,
    client: reqwest::Client,
}

impl LlamaBackend {
    /// 创建。`base_url` 形如 `http://127.0.0.1:8080`。
    /// 创建网关后端。`base_url` 带 /v1 前缀的根（如 `https://api.deepseek.com/v1`）。
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            redactor: Redactor::from_env(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .unwrap_or_default(),
        }
    }

    /// 允许注入脱敏器（测试用）。
    pub fn with_redactor(mut self, redactor: Redactor) -> Self {
        self.redactor = redactor;
        self
    }

    /// 底层 client（测试 mock 用）。
    #[allow(dead_code)]
    fn client(&self) -> &reqwest::Client {
        &self.client
    }
}

impl AiBackend for LlamaBackend {
    fn infer(
        &self,
        req: InferRequest,
    ) -> Pin<Box<dyn Future<Output = Result<InferResponse, AiError>> + Send + '_>> {
        Box::pin(async move {
            // R-TAP-07a：脱敏在 infer 内部，不在调用方。
            let redacted_user = self.redactor.redact(&req.user).0;
            let body = ChatCompletionRequest {
                model: "local".to_string(),
                messages: vec![
                    ChatMessage {
                        role: "system".into(),
                        content: req.system,
                    },
                    ChatMessage {
                        role: "user".into(),
                        content: redacted_user,
                    },
                ],
                temperature: req.temperature,
                stream: false,
            };
            let url = format!("{}/v1/chat/completions", self.base_url);
            let resp = self
                .client
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| AiError::Unreachable {
                    endpoint: url.clone(),
                    source: Box::new(e),
                })?;
            if !resp.status().is_success() {
                let status = resp.status().as_u16();
                let text = resp.text().await.unwrap_or_default();
                return Err(AiError::BadJson(format!("{status}: {text}")));
            }
            let parsed: ChatCompletionResponse = resp
                .json()
                .await
                .map_err(|e| AiError::BadJson(e.to_string()))?;
            Ok(InferResponse {
                text: parsed
                    .choices
                    .first()
                    .map(|c| c.message.content.clone())
                    .unwrap_or_default(),
                calls: Vec::new(),
                usage: Usage {
                    prompt_tokens: parsed
                        .usage
                        .as_ref()
                        .map(|u| u.prompt_tokens as u32)
                        .unwrap_or(0),
                    completion_tokens: parsed
                        .usage
                        .as_ref()
                        .map(|u| u.completion_tokens as u32)
                        .unwrap_or(0),
                },
            })
        })
    }

    fn probe(&self) -> Pin<Box<dyn Future<Output = Result<ProbeReport, AiError>> + Send + '_>> {
        Box::pin(async move {
            let start = Instant::now();
            let models_url = format!("{}/v1/models", self.base_url);
            let models = match self.client.get(&models_url).send().await {
                Ok(r) if r.status().is_success() => r
                    .json::<ModelsResponse>()
                    .await
                    .map(|m| m.data.iter().map(|d| d.id.clone()).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let roundtrip_ms = start.elapsed().as_millis() as u64;
            Ok(ProbeReport {
                reachable: !models.is_empty(),
                models,
                roundtrip_ms,
            })
        })
    }
}

/// OpenAI 兼容网关后端（清单五.3）。
///
/// 支持 OpenAI / 智谱 / DeepSeek / Moonshot 等任何兼容 `/v1/chat/completions` 的服务。
pub struct GatewayBackend {
    base_url: String,
    api_key: String,
    model: String,
    redactor: Redactor,
    client: reqwest::Client,
}

impl GatewayBackend {
    /// 创建网关后端。`base_url` 带 /v1 前缀的根（如 `https://api.deepseek.com/v1`）。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: api_key.into(),
            model: model.into(),
            redactor: Redactor::from_env(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .unwrap_or_default(),
        }
    }

    /// 注入脱敏器（测试用）。
    pub fn with_redactor(mut self, redactor: Redactor) -> Self {
        self.redactor = redactor;
        self
    }
}

impl AiBackend for GatewayBackend {
    fn infer(
        &self,
        req: InferRequest,
    ) -> Pin<Box<dyn Future<Output = Result<InferResponse, AiError>> + Send + '_>> {
        Box::pin(async move {
            if self.api_key.is_empty() {
                return Err(AiError::Unauthorized { status: 0 });
            }
            let redacted_user = self.redactor.redact(&req.user).0;
            let body = ChatCompletionRequest {
                model: self.model.clone(),
                messages: vec![
                    ChatMessage {
                        role: "system".into(),
                        content: req.system,
                    },
                    ChatMessage {
                        role: "user".into(),
                        content: redacted_user,
                    },
                ],
                temperature: req.temperature,
                stream: false,
            };
            let url = format!("{}/v1/chat/completions", self.base_url);
            let resp = self
                .client
                .post(&url)
                .bearer_auth(&self.api_key)
                .json(&body)
                .send()
                .await
                .map_err(|e| AiError::Unreachable {
                    endpoint: url.clone(),
                    source: Box::new(e),
                })?;
            let status = resp.status().as_u16();
            if !resp.status().is_success() {
                if status == 401 || status == 403 {
                    return Err(AiError::Unauthorized { status });
                }
                let text = resp.text().await.unwrap_or_default();
                return Err(AiError::BadJson(format!("{status}: {text}")));
            }
            let parsed: ChatCompletionResponse = resp
                .json()
                .await
                .map_err(|e| AiError::BadJson(e.to_string()))?;
            Ok(InferResponse {
                text: parsed
                    .choices
                    .first()
                    .map(|c| c.message.content.clone())
                    .unwrap_or_default(),
                calls: parsed
                    .choices
                    .first()
                    .and_then(|c| c.tool_calls())
                    .unwrap_or_default(),
                usage: Usage {
                    prompt_tokens: parsed
                        .usage
                        .as_ref()
                        .map(|u| u.prompt_tokens as u32)
                        .unwrap_or(0),
                    completion_tokens: parsed
                        .usage
                        .as_ref()
                        .map(|u| u.completion_tokens as u32)
                        .unwrap_or(0),
                },
            })
        })
    }

    fn probe(&self) -> Pin<Box<dyn Future<Output = Result<ProbeReport, AiError>> + Send + '_>> {
        Box::pin(async move {
            let start = Instant::now();
            let models_url = format!("{}/v1/models", self.base_url);
            let models = match self
                .client
                .get(&models_url)
                .bearer_auth(&self.api_key)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r
                    .json::<ModelsResponse>()
                    .await
                    .map(|m| m.data.iter().map(|d| d.id.clone()).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let roundtrip_ms = start.elapsed().as_millis() as u64;
            let report = ProbeReport {
                reachable: !models.is_empty(),
                models,
                roundtrip_ms,
            };
            if report.reachable {
                Ok(report)
            } else {
                Err(AiError::NoModel)
            }
        })
    }
}

// ---- OpenAI 兼容 API 请求/响应结构 ----

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f32,
    stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatCompletionResponse {
    #[serde(default)]
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: Option<RawUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
    /// 模型请求调用的工具（OpenAI 兼容）。
    #[serde(default, rename = "tool_calls")]
    tool_calls: Option<Vec<RawToolCall>>,
}

impl ChatChoice {
    fn tool_calls(&self) -> Option<Vec<ToolCall>> {
        self.tool_calls.as_ref().map(|raws| {
            raws.iter()
                .map(|raw| ToolCall {
                    name: raw.function.name.clone(),
                    args: serde_json::from_str(&raw.function.arguments)
                        .unwrap_or(serde_json::Value::Null),
                })
                .collect()
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawToolCall {
    #[serde(default)]
    id: String,
    #[serde(default)]
    r#type: String,
    function: RawFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawFunction {
    name: String,
    arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ModelEntry {
    id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn llama_backend_probe_unreachable_reports_false() {
        // 127.0.0.1:1 上没有任何服务。
        let backend = LlamaBackend::new("http://127.0.0.1:1");
        let report = backend.probe().await.expect("probe 不应 panic");
        assert!(!report.reachable);
        assert!(report.models.is_empty());
    }

    #[tokio::test]
    async fn gateway_backend_rejects_empty_key() {
        let backend = GatewayBackend::new("http://127.0.0.1:1", "", "gpt-4o-mini");
        let req = InferRequest::new("test", "hello");
        let err = backend.infer(req).await.unwrap_err();
        assert!(err.to_string().contains("Key"));
    }

    #[test]
    fn chat_completion_request_serializes() {
        let req = ChatCompletionRequest {
            model: "test".into(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "hi".into(),
            }],
            temperature: 0.2,
            stream: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"model\":\"test\""));
        assert!(json.contains("\"stream\":false"));
    }

    #[test]
    fn usage_defaults_to_zero() {
        let usage = Usage::default();
        assert_eq!(usage.prompt_tokens, 0);
        assert_eq!(usage.completion_tokens, 0);
    }
}

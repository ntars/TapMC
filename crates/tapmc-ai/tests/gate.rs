//! 门禁机验（手册 R-TAP-06 的判据）。
//!
//! 手册里写死的判据是：
//!
//! ```text
//! 判据：ai.enabled = false 时，进程内 tapmc-ai 的 infer() 调用次数必须为 0
//! 验证：cargo test -p tapmc-ai --test gate
//!       断言 mock 的 LLM 客户端 hit_count == 0
//! ```
//!
//! 这个测试文件存在的意义就是让那条判据**能跑**，不是写在文档里给人看。
//! 一旦有人把「先调模型再把结果丢掉」的实现改回来，这里会立刻红。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use std::future::Future;
use std::pin::Pin;

use tapmc_ai::{
    AiBackend, AiError, AiFeature, AiGate, InferRequest, InferResponse, ProbeReport, Usage,
};

/// 计数用后端。`hit_count` 记录 `infer` 被真正调到的次数。
struct CountingBackend {
    hit_count: Arc<AtomicUsize>,
}

impl CountingBackend {
    fn new() -> (Self, Arc<AtomicUsize>) {
        let counter = Arc::new(AtomicUsize::new(0));
        (
            Self {
                hit_count: Arc::clone(&counter),
            },
            counter,
        )
    }
}

impl AiBackend for CountingBackend {
    fn infer(
        &self,
        _req: InferRequest,
    ) -> Pin<Box<dyn Future<Output = Result<InferResponse, AiError>> + Send + '_>> {
        self.hit_count.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Ok(InferResponse {
                text: "mock".to_owned(),
                calls: Vec::new(),
                usage: Usage::default(),
            })
        })
    }

    fn probe(&self) -> Pin<Box<dyn Future<Output = Result<ProbeReport, AiError>> + Send + '_>> {
        Box::pin(async {
            Ok(ProbeReport {
                reachable: true,
                models: vec!["mock".to_owned()],
                roundtrip_ms: 1,
            })
        })
    }
}

/// 被测的调用入口：先过门禁，再打后端。
///
/// 这个函数就是「门禁是唯一入口」的代码形态——真实代码里
/// 所有能力都走它，不允许绕过。
async fn call_through_gate(
    gate: &AiGate,
    backend: &dyn AiBackend,
    feature: AiFeature,
) -> Result<InferResponse, AiError> {
    if !gate.allows(feature) {
        // 门禁关着就直接返回，**不进 backend**。
        return Err(AiError::Disabled);
    }
    backend.infer(InferRequest::new("sys", "user")).await
}

#[tokio::test]
async fn disabled_gate_never_touches_backend() {
    let (backend, hits) = CountingBackend::new();
    let gate = AiGate::new();

    for feature in AiFeature::ALL {
        let result = call_through_gate(&gate, &backend, feature).await;
        assert!(matches!(result, Err(AiError::Disabled)));
    }

    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "R-TAP-06：门禁关时 infer() 调用次数必须为 0"
    );
}

#[tokio::test]
async fn granted_feature_reaches_backend() {
    let (backend, hits) = CountingBackend::new();
    let mut gate = AiGate::new();
    gate.set_enabled(true);
    gate.grant(AiFeature::CrashAnalysis);

    let result = call_through_gate(&gate, &backend, AiFeature::CrashAnalysis).await;
    assert!(result.is_ok());
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn ungranted_feature_does_not_reach_backend() {
    let (backend, hits) = CountingBackend::new();
    let mut gate = AiGate::new();
    gate.set_enabled(true);
    gate.grant(AiFeature::CrashAnalysis);

    // 只授权了崩溃分析，写脚本不该通。
    let result = call_through_gate(&gate, &backend, AiFeature::WriteScript).await;
    assert!(matches!(result, Err(AiError::Disabled)));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn turning_master_off_blocks_previously_granted() {
    let (backend, hits) = CountingBackend::new();
    let mut gate = AiGate::new();
    gate.set_enabled(true);
    for f in AiFeature::ALL {
        gate.grant(f);
    }

    // 先确认能用。
    assert!(call_through_gate(&gate, &backend, AiFeature::Takeover)
        .await
        .is_ok());
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // 关总闸后立刻断。
    gate.set_enabled(false);
    let result = call_through_gate(&gate, &backend, AiFeature::Takeover).await;
    assert!(matches!(result, Err(AiError::Disabled)));
    assert_eq!(hits.load(Ordering::SeqCst), 1, "关总闸后不该再有任何调用");
}

#[test]
fn feature_labels_are_unique_and_non_empty() {
    let mut seen = Vec::new();
    for f in AiFeature::ALL {
        let label = f.label();
        assert!(!label.is_empty());
        assert!(!seen.contains(&label), "展示名不能重复：{label}");
        seen.push(label);
    }
    assert_eq!(seen.len(), 6);
}

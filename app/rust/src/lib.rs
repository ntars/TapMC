//! tapmc_ffi — Flutter 与 Rust 核心之间的唯一门面。
//!
//! 这里没有业务逻辑：只有 `pub mod api` 与 codegen 生成的胶水。
//! 加新接口的流程固定为「在 `src/api/*.rs` 写 pub fn → 跑
//! `flutter_rust_bridge_codegen generate` → 提交 `app/lib/rust/`」。

pub mod api;
mod frb_generated;

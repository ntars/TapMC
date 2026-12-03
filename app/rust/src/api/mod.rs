//! FFI 门面（flutter_rust_bridge 的 `crate::api` 入口）。
//!
//! 这一层**只做三件事**：拼路径、调核心 crate、把结果摊平成 Dart 能吃的形状。
//! 任何业务规则都不许写在这里——写在这里的逻辑没有 Rust 侧单测能覆盖，
//! 只能靠 Flutter 端跑一遍才发现（§3.3：Rust 核心不知道 Flutter 存在）。

pub mod auth;
pub mod catalog;
pub mod game;
pub mod install;
pub mod instance;
pub mod mods;
pub mod settings;

/// AI 层 FFI（T-M5-00 / T-M5-01）。
pub mod ai;

/// 遥控协议 FFI（T-M6-01）。
pub mod remote;

/// 自动更新 FFI（T-M7-03）。
pub mod update;

/// 崩溃上报 FFI（T-M7-05）。
pub mod crash_report;

/// 开服台 FFI（T-M3-07 ~ T-M3-13）。
pub mod server;

/// 定时任务 FFI（T-M3-13）。
pub mod scheduler;

/// 测试专用的进程级环境锁。
///
/// `TAPMC_ROOT` 是进程级变量，而 `cargo test` 默认多线程跑；两个测试文件
/// 各自声明一把 `static ENV_LOCK` 会形成两把锁——锁不住对方。统一放在这里，
/// 全 crate 的用例共用同一把（返回的 guard 活到用例结束）。
#[cfg(test)]
pub(crate) fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

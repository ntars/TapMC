# lib/rust/ — 生成物目录（禁止手改）

本目录存放 `flutter_rust_bridge` 生成的 Dart 绑定：

- `frb_generated.dart` — 入口，包含 `RustLib.init()`
- `frb_generated.io.dart` / `frb_generated.web.dart` — 平台分支
- `api/` — 由 `#[frb]` 标注的 Rust 函数/结构体镜像

**重新生成**（改完 `crates/tapmc-*/src/api.rs` 之后）：

```bash
flutter_rust_bridge_codegen generate
```

规则：

1. 本目录的内容全部由生成器写，`analysis_options.yaml` 已把它排除出 lint。
2. 不允许手工编辑；要改接口就改 Rust 侧并重新生成。
3. 生成物入库（CI 不装 `flutter_rust_bridge_codegen`，避免版本漂移导致产物不一致）。

M0 阶段为空：Rust ↔ Dart 的桥在 M1（`tapmc-cli` 打通后）接第一根。

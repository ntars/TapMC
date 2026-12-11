# 更新日志

本文档记录 TapMC 的所有重要变更，格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。

版本唯一真源是根目录 [`VERSION`](./VERSION)；本文件顶部与它一致，README 徽章只作展示。

## [1.0.0] - 2026-12-11

首个正式发布版。

### 这个产品是什么

TapMC 是一个《我的世界》**Java 版**启动器，覆盖七个平台：Android、iOS、Windows、macOS、Linux、Web、HarmonyOS。Rust 核心负责下载、解压与进程管理，Flutter 负责七端一致的界面——同一套业务逻辑编译到七端，而不是七个各写一遍的客户端。

它**不**内置游戏本体、**不**分发 Mojang 素材、**不**做账号交易：玩家用自己的正版账号登录，启动器只负责把游戏装好并起起来。

### 首次发布包含的能力

- **安装与启动链路**：版本清单解析（官方 / BMCLAPI / 陈旧缓存四级降级）、8 并发下载与 Range 续传、SHA1/SHA256 校验、库与原生库解压落位、`instance.json` 实例描述、`LaunchSpec` 与 `build_argv` 拼装、子进程组整体终止。
- **八种安装路径（原版 + 七种加载器）**：Vanilla、Forge、NeoForge、Fabric、Quilt、Legacy Fabric、LiteLoader、OptiFine。前七种由 TapMC 调官方 installer 静默完成；OptiFine 闭源且安装器带 GUI，只做「下载 → 引导用户跑一次 → 装完扫描结果」，不伪装成静默安装（`LoaderKind::needs_guided_install`）。
- **模组管理**：模组元数据解析、依赖与冲突检查、Modrinth 源检索、启用 / 停用 / 删除。
- **Java 运行时**：三平台 Java 探测与版本选择；Adoptium 下载、解压、登记。
- **桌面界面**：七区布局（实例、版本、模组、下载、日志、设置、账户），账户与设置落盘。
- **AI 层**：本机模型调用前的日志脱敏、按能力逐项授权、崩溃规则库——AI 只能看到被脱敏后的日志切片。
- **服务端与遥控**：服务端启停管理、遥控协议与配对码（M6 端到端仍待环境验收，见下）。

### 平台覆盖的真实状态

| 平台 | 状态 |
|---|---|
| Windows / macOS / Linux | 桌面端可运行，界面与核心链路完整 |
| Android / iOS | 界面与核心链路完整；M4 的底层注入与移动端细节待真机验收 |
| Web | 界面可运行，受浏览器文件系统限制，安装链路为受限形态 |
| HarmonyOS | 代码与构建入口就位，实机验收未做 |

### 本版明确未完成（不写入「已具备」）

- M4 移动端底层与输入注入、M5 部分 AI 工具、M6 遥控端到端、M7 签名 / 发布 / 性能基线，均待环境或人工验收。
- CurseForge 带 Key 的检索路径待人工验证（无 Key 时走降级）。

这些项在 `docs/` 与待做清单中逐条挂着，不以「门禁全绿」代替验收。

### 实测（本版发布时现场跑出）

- `cargo test --workspace` → **397 passed / 0 failed / 6 ignored**
- `flutter test` → **38 passed / 11 skipped**（前提：先跑 `cargo build -p tapmc_ffi`，否则 FFI 用例在 `setUpAll` 因缺 `libtapmc_ffi.dylib` 直接失败）
- `cargo run -q -p tapmc-xtask -- gate` → **ALL PASS**
- 规模：Cargo workspace **19 个 package**（18 个 `tapmc-*` 业务 crate + `tapmc-xtask`）；Rust **79 文件 / 31901 行**（`crates/` 63 + `app/rust` FFI 16）；Dart **21211 行**（`app/lib` + `app/test`，79 文件）

### 许可

MIT。不含游戏本体与 Mojang 素材；《我的世界》为 Mojang Studios 商标，本项目与其无隶属关系。

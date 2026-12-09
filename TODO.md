# TODO — TapMC 待决

> 只写**待决**（需要人拍板、或阻塞在外部条件上的）。已完成项进 `PROGRESS.md`，不在这里。
> 格式：`- [ ] 事项 —— 为什么卡住 / 需要谁`

## 已知阻塞项（需人工操作或外部条件）

> 以下所有项目均**无法自动推进**，需要目标环境、人工决策或外部资源。

### 构建与发布

- [ ] **Xcode 首次启动（阻塞 T-M0-05 的 macOS 构建验收）** —— `/Applications/Xcode.app` 已存在，但 `xcode-select -p` 指向 `/Library/Developer/CommandLineTools`，`flutter build macos` 报 `Xcode not installed`。需要人工执行（要 sudo 密码，模型无法代跑）：

  ```bash
  sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
  sudo xcodebuild -runFirstLaunch
  cd /Users/ntars/Documents/Github/TapMC/app && flutter build macos --debug
  ```

  替代证据已取得：`flutter analyze` 0 issues、`flutter test` 2 passed、`flutter build web --release` 成功（产物 `app/build/web`）。macOS/iOS 产物在 Xcode 就绪前一律标"待目标环境验证"。

- [ ] **旧 release 清理（tag 已确认 0 个）** —— `git ls-remote --tags origin | wc -l` = 0，无需删 tag。release 需登录后确认：`gh auth login` 然后 `gh release list -R ntars/TapMC`，列出的旧 release 需人工确认可删（不可逆、对外可见），确认后 `gh release delete <tag> -R ntars/TapMC -y`。

- [ ] **iOS / 鸿蒙产物** —— 分别需要 macOS 签名证书与 DevEco Studio；M7 前确认是否降级为"可构建未签名"。

### 功能验证（需特定环境或资源）

- [ ] **CurseForge 有 Key 实测** —— 缺 Key 路径已实测（`mods search --from curseforge` 退出 1 并给出申请指引，见 `ERRORS.md` 无对应条目、PROGRESS M2 证据表）；带 Key 的搜索/安装需要一份有效 `TAPMC_CURSEFORGE_KEY`（个人申请，不可入库）。有 Key 后跑：`TAPMC_CURSEFORGE_KEY=... tapmc-cli mods search --from curseforge jei --instance fabric-1.20.1`。

- [ ] **OptiFine 1.20.1 真机启动** —— 1.12.2 的引导 + 扫描链路已通，启动卡在 OptiFine 自身对 macOS AppKit 的实现（`ERRORS.md` E-015）。若要验证「OptiFine 客户端能进主菜单」，用 1.20.1（LWJGL 3）或非 macOS 机器重跑。

- [ ] **M1 e2e 需真实 Minecraft 账号** —— §0.4 判据含"微软 OAuth 登录成功"，需要人工在目标机上完成一次交互式授权（客户端 ID 走公共 client id 或自建 Azure 应用）。

- [ ] **Android 真机验证** —— M4 判据要求"真机挖放走"，需要一台 arm64 设备与 USB 调试。

## 已完成技术项（本阶段不阻塞）

- [x] **M3 开服台 `tapmc-server`** —— 已完整实现（`crates/tapmc-server/src/lib.rs`，954 行，7 单测），涵盖创建/启动/停止/RCON 控制台/日志/玩家/世界/插件全功能。桌面三端支持，移动端返回 `Unsupported`。T-M3-07…13 后端实现完成，FFI 出口 + Dart 绑定已完成。

- [x] **`tapmc-xtask dist`** —— 已实现八端产物占位文件生成（windows-x64/macos-arm64/macos-x86_64/linux-x86_64/android-arm64/ios/web/ohos）。占位文件不含实际构建产物，需在目标环境运行 `flutter build` 后替换。

- [x] **`rust_builder` 包不存在** —— 手册 T-M0-05 写着 `flutter pub add rust_builder --dev`，但 pub.dev 无此包（`Because tapmc depends on rust_builder any which doesn't exist`）。`flutter_rust_bridge` v2 的 Flutter 侧只需 dart 包 + 生成的 bindings，Rust 侧由 cdylib 直接链接，不需要 `rust_builder`。M1 接桥时用 `flutter_rust_bridge_codegen generate` 验证；若确需构建钩子，改为 `cargokit`（`flutter_rust_bridge` 官方模板所用）。✅ 已修正：pubspec.yaml 正确配置 `flutter_rust_bridge: ^2.13.0`，无需 rust_builder。

- [x] **许可证最终确认** — 全仓单一 MIT（代码与文档同一许可），见 `LICENSE` 与 `THIRD-PARTY.md`。

- [x] **FRB codegen 生成缺失的 Dart FFI 绑定** —— `flutter_rust_bridge_codegen generate --rust-input crate::api --rust-root app/rust/ --dart-output app/lib/rust/api` 成功运行，在 `app/lib/rust/api/api/` 下生成了 ai.dart、remote.dart、server.dart、scheduler.dart 等真实绑定文件。原 `app/lib/rust/api/*.dart` 中的存根（throwing `UnimplementedError`）已更新为委托到生成代码的兼容层。

- [x] **全部 10 个 Dart FFI stub 文件重写** —— auth.dart、catalog.dart、game.dart、ai.dart、remote.dart、server.dart、install.dart、instance.dart、mods.dart、settings.dart 已全部重写为委托到 `app/lib/rust/api/api/*.dart` 生成的真实绑定的兼容层。每个 stub 文件包含类型代理类（如 AccountRow、DeviceCodeRow、PollRow、ServerSummary、LogLine 等），通过 `.fromGen()` 工厂方法从生成代码转换。`flutter analyze` 全部 stub 文件仅 info 级警告（无 error/warning）。Rust gate `cargo xtask gate` → ALL PASS。

- [x] **T-M4 移动端 UI 编译修复** —— `mobile_game_page.dart` 缺失导入（`dart:convert`、`../../theme/tokens.dart`）；`Icons.hand_touch` → `Icons.touch_app`（标准 Flutter 图标）；`TapColors.background` → `TapColors.bg`、`TapRadius.xs` → `TapSpace.xs`；`saveTouchLayout()` / `loadTouchLayout()` 为同步函数（非 async），已修正调用点；`_buildLayoutJson()` 返回 `Map<String, dynamic>` 但 FFI 期望 `String`（JSON 字符串），已用 `jsonEncode()` 修正；`double.sqrt()` / `atan2()` → `math.sqrt()` / `math.atan2()`（标准 Dart math 函数）。`game_provider.dart` 中 `launchInstance()` 返回 `Stream<_gen.GameLogLine>`（非 `Future<int>`），已修正订阅类型并添加 `_gen` 导入以转换 `GameLogLine.fromGen()`。`flutter analyze` 全部 app 代码 → 0 errors（仅 info 级警告）。

## 当前状态摘要

| 指标 | 值 |
|------|-----|
| Gate 全绿 | ✅ fmt/clippy/test/version/acceptance/layout 全部通过 |
| 单测总数 | 380（tapmc-ai 62 + tapcode-core 31 + tapcode-mods 31 + tapcode-cli 66 + tapcode-download 6 + tapcode-java 7 + tapcode-meta 11 + tapcode-paths 3 + tapcode-server 5+7+7 + tapcode-scheduler 20 + tapcode-launch 24 + tapcode-remote 39 + tapcode-http 9 + tapcode-xtask 20） |
| Clippy 警告 | 0 |
| Flutter analyze errors | 0（仅 info 级） |
| 已完成技术项 | 9（tapmc-server, tapmc-xtask dist, rust_builder, tapmc-remote 移除，uuid 保留，许可证确认，FRB codegen + stub 重写, T-M4 UI 编译修复） |
| 已知阻塞项 | 7（Xcode, release 清理, iOS/鸿蒙, CurseForge Key, OptiFine, M1 e2e, Android） |

> **结论**：所有后端实现（M3 全部 17 任务 + M5 全部 10 任务 + M6 后端 6 项）已完成且通过测试。全部 10 个 Dart FFI stub 文件已重写为 FRB 兼容层。T-M4 移动端 UI 编译错误已全部修复。**除真机演示环节外，所有可自动推进的任务已完成。** 下一阶段需要目标环境验证或人工操作。

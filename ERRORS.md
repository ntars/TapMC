# ERRORS — TapMC 返工登记

> 规则：同一件事第二次出现，先在此登记“规则 ID → 根因 → 正确做法”，再动手。
> 不记流水账，只记会再犯的。

## E-001 工具链组件冲突（T-M0-01 前置）

- **规则 ID**：环境类（非手册规则）
- **现象**：`rustc --version` 报 `error: failed to install component: 'clippy-preview-aarch64-apple-darwin', detected conflict: 'bin/cargo-clippy'`
- **根因**：`~/.rustup/toolchains/stable-aarch64-apple-darwin` 目录里混入了 1.100.0 与 1.100.1 两代组件（`rustfmt` 时间戳 11-28、`cargo` 11-30 04:26），rustup 认为该 toolchain 处于半升级状态，拒绝再装组件。
- **正确做法**：删掉整个 toolchain 目录重装最小集，再在仓库内跑一次 `rustc --version` 由 `rust-toolchain.toml` 补齐组件与 target：

```bash
rustup toolchain uninstall stable-aarch64-apple-darwin
rustup toolchain install stable --profile minimal
cd /Users/ntars/Documents/Github/TapMC && rustc --version   # 触发 rust-toolchain.toml 安装
rustup target list --installed
```

- **判据**：`rustup target list --installed` 列出 6 个 target；`cargo clippy --version` 正常输出。

## E-002 gate 首跑 fmt FAIL（T-M0-03）

- **规则 ID**：0A.5 D 段（实测退出码对账）
- **现象**：`[fmt] FAIL: cargo fmt --all -- --check exited Some(1)`，差异全是长 `say(&format!(...))` 行折行。
- **根因**：手写 Rust 未跑 `cargo fmt`，`--check` 直接失败。不是逻辑错误。
- **正确做法**：写完全部 `.rs` 后先 `cargo fmt --all`，再 `cargo xtask gate`。门禁里 fmt 排第一，就是为了在 clippy 之前暴露这类问题。
- **判据**：`cargo fmt --all -- --check` 退出 0。

## E-003 workspace 未使用依赖警告（T-M0-03 遗留）

- **规则 ID**：0A.5（构建输出必须干净可对账）
- **现象**：`cargo build --workspace` 输出 `workspace (manifest) generated 14 warnings ... consider removing the workspace dependency 'zip'`。
- **根因**：`[workspace.dependencies]` 预先声明了 M2–M5 才用到的 crate（`zip`、`reqwest` 等），当前 crate 尚未引用。
- **正确做法**：M0 阶段保留声明（手册 §3 已规划），在 M1/M2 落地使用后自然消失；若到 M2 仍有未用项，从 `[workspace.dependencies]` 删除。`cargo xtask gate` 不受影响（clippy `-D warnings` 只作用于代码）。
- **判据**：`cargo build --workspace 2>&1 | grep -c "unused"` = 0。

## E-004 M0 退出判据 ② 与 T-M0-05 互相冲突

- **规则 ID**：M0 退出判据 ② `git ls-files | wc -l < 100`
- **现象**：实测 192，判据 FAIL；但判据 ⑤ 要求 `ls app` ≥ 8 项（六端 Flutter 骨架），`flutter create` 单次就写出 131 个文件（`app/ios` 40、`app/macos` 28、`app/android` 19 …），两条判据不可能同时满足。
- **根因**：判据 ② 的真实意图是“旧的 345 文件代码不得回流”，写成“文件总数 < 100”把 Flutter 平台模板也算进去了，属手册表述缺陷。
- **正确做法**：保留判据 ⑤ 的六端骨架，判据 ② 改用等价强判据——旧项目特征零命中：

```bash
git ls-files | grep -c '\.java$'      # 期望 0
git ls-files | grep -c 'backend/'     # 期望 0
git ls-files | wc -l                  # 192 < 旧仓库 345
```

- **判据**：三条命令依次输出 `0`、`0`、`192`（或新数值，但必须显著小于 345）。

## E-005 `git push --force` 被 CC Safety Net 拦截

- **规则 ID**：G-1（强推覆盖旧历史）
- **现象**：`Error: BLOCKED by CC Safety Net / Reason: git push --force destroys remote history. Use --force-with-lease for safer force push.`
- **根因**：宿主安全网禁止裸 `--force`。手册要求“强推覆盖”，安全网要求“带租约”，二者可调和。
- **正确做法**：显式带远端 sha 的租约，效果等同强推且不会覆盖别人的新提交：

```bash
git ls-remote origin main                       # 取远端 sha
git push --force-with-lease=main:<远端sha> origin main
```

- **判据**：输出含 `(forced update)` 且 `git ls-remote origin main` 等于本地 HEAD；本地 `git log --oneline | wc -l` 仍为 1。

## E-006 手册要求的 `rust_builder` 包在 pub.dev 不存在

- **规则 ID**：T-M0-05（Flutter 依赖安装）
- **现象**：`flutter pub add rust_builder --dev` → `Because tapmc depends on rust_builder any which doesn't exist (could not find package rust_builder at https://pub.dev), version solving failed.`
- **根因**：手册写错包名。`flutter_rust_bridge` v2 的官方模板用 `cargokit` 做构建钩子，Flutter 侧只需 `flutter_rust_bridge` dart 包 + 生成的 bindings。
- **正确做法**：不装 `rust_builder`；M1 接桥时用 `flutter_rust_bridge_codegen generate` 生成 bindings；若确需构建钩子，引入 `cargokit`（git 依赖）而非编造包名。
- **判据**：`cd app && flutter pub get` 退出 0；`flutter analyze` 0 issue。
- **状态**：✅ 已解决。pubspec.yaml 已正确配置 `flutter_rust_bridge: ^2.13.0`（不含 rust_builder）。`flutter pub get` 和 `flutter analyze` 均通过。

## E-007 1.19+ 的原生库不再是 `natives` map，首装 `natives=0`

- **规则 ID**：T-M1-05（Vanilla 安装）
- **现象**：`tapmc-cli install --version 1.20.1` 退出 0、末行 `libraries=58 natives=0 assets=3577`，`instances/<id>/natives/` 是空目录。启动时会在 `Loader.load` 阶段 `UnsatisfiedLinkError`（`liblwjgl.dylib` 找不到）。
- **根因**：`vanilla::plan` 只按 1.18 及以前的形态找原生库——`library.natives["osx"]` 指向 `downloads.classifiers` 里的构件。但 1.20.1 的版本 JSON 里 `natives` 与 `classifiers` 都是空 `{}`，原生库被拆成**独立库条目**，classifier 直接写在库名里（`org.lwjgl:lwjgl-glfw:3.3.1:natives-macos`），靠 `rules: [{allow, os:{name:"osx"}}]` 限平台。
- **正确做法**：双路识别。老式走 `pick_legacy_native`（先试 `natives-<os>-<arch>` 再退 `natives-<os>`，Apple Silicon 才不会去解 x86_64 的 dylib）；新式走 `named_native`（`Coordinate::parse(name)?.classifier` 以 `natives` 开头即判定，解压 `downloads.artifact`）。两条路都要把 jar 同时加进 `library_tasks`（要下载）和 `native_jars`（要解压）。
- **判据**：`natives=16`；`ls instances/<id>/natives | head` 出现 `liblwjgl.dylib libglfw.dylib`；`cargo test -p tapmc-install plan_picks_named_natives_for_modern_versions` 通过。

## E-008 `-XX:G1NewSizePercent` 让 JVM 直接拒绝启动

- **规则 ID**：T-M1-06（启动参数）
- **现象**：`tapmc-cli launch` 立刻退出码 1，日志三行：
  `Error: VM option 'G1NewSizePercent' is experimental and must be enabled via -XX:+UnlockExperimentalVMOptions.` /
  `Error: The unlock option must precede 'G1NewSizePercent'.` / `Error: Could not create the Java Virtual Machine.`
- **根因**：手写 JVM 调参时抄了 `-XX:G1NewSizePercent=20`。它是 experimental flag，必须由 `-XX:+UnlockExperimentalVMOptions` 解锁且顺序在前——两个条件少一个 JVM 就拒绝启动。
- **正确做法**：不加这两个 flag。JVM 默认的 G1 参数对 1.20.1 已经够用，需要调参的用户可以走实例的 `jvm_args`。只保留 `-XX:+UseG1GC`（Java 9+）与 `-XX:MaxGCPauseMillis=50`。
- **判据**：`tapmc-cli launch --instance <id> --offline` 日志出现 `OpenAL initialized` 与 `Sound engine started`。

## E-009 实例名直接当用户名 → 带空格的中文 profile name

- **规则 ID**：T-M1-06（启动参数）
- **现象**：日志 `Setting user: 1.20.1 原版`。单人游戏能进，连服务器会被踢且服务端日志只有一句 `Invalid username`。
- **根因**：`LaunchSpec::assemble` 用 `instance.name`（允许中文与空格，如 `1.20.1 原版`）当 `${auth_player_name}`。Minecraft 用户名只能是 `[A-Za-z0-9_]`、3–16 字符。
- **正确做法**：`clean_username()` 把非 `[A-Za-z0-9_]` 全替换成 `_`、截到 16 字符、短于 3 字符回退 `Player`；离线 UUID 用清洗后的名字算 `md5("OfflinePlayer:<name>")`，否则同一玩家每次上线都被当成新人（背包全丢）。
- **判据**：日志 `Setting user: 1_20_1___`；`cargo test -p tapmc-launch username_is_sanitized_for_chinese_instance_names` 通过。

## E-010 Forge installer 要求目录里先有 `launcher_profiles.json`

- **规则 ID**：T-M2-02（Forge 现代版）
- **现象**：`java -jar forge-1.20.1-47.2.0-installer.jar --installClient <dir>` 退出 1，输出
  `There is no minecraft launcher profile in "<dir>", you need to run the launcher first!` / `There was an error during installation`。
- **根因**：installer 复用了 Mojang 启动器的目录约定，安装前会检查 `launcher_profiles.json`（新版官方启动器写的是 `launcher_profiles_microsoft_store.json`）。TapMC 的根目录是自建布局，从来没写过这个文件。
- **正确做法**：`forge::ensure_launcher_profiles` 在跑 installer 前写入 `{"profiles":{},"settings":{},"version":3}`；两个文件名都写，一来 Forge 各版本认的不一样，二来别的老工具（OptiFine、LiteLoader、旧版 Forge）也读这两个文件。已存在则不动——用户可能在里面有真实档案。
- **判据**：installer 退出 0 且输出 `Successfully installed client into launcher.`；`ls versions/` 出现 `1.20.1-forge-47.2.0/`。

## E-011 Forge 1.17+ 的 classpath 不能放原版 jar（模块冲突）

- **规则 ID**：T-M2-02（Forge 现代版）
- **现象**：ModLauncher 起来了，紧接着
  `java.lang.module.ResolutionException: Module minecraft contains package com.mojang.blaze3d.systems, module _1._20._1 exports package com.mojang.blaze3d.systems to minecraft`，退出 1。
- **根因**：Forge 1.17+ 改成 BootstrapLauncher + JPMS 模块路径。classpath 上的 `1.20.1.jar` 会被自动模块化成 `_1._20._1`，而 Forge 自己提供的 `minecraft` 模块导出同一批包，两个模块抢同一个 package，解析阶段直接失败。官方启动器不会把原版 jar 放进 Forge 实例的 classpath。
- **正确做法**：`LaunchSpec::assemble` 里按主类分支——`main_class` 以 `cpw.mods.` 开头（BootstrapLauncher 系：Forge / NeoForge）就**不**追加任何版本 jar；Fabric/Quilt 这类 jar 内加载器仍然要父版本 jar（它们靠它提供游戏本体）。
- **判据**：日志出现 `Forge mod loading, version 47.2.0, for MC 1.20.1` 与 `Sound engine started`。

## E-012 加载器版本只写增量 JSON，启动层必须自己摊平 `inheritsFrom`

- **规则 ID**：T-M2-01 / T-M2-02（加载器启动）
- **现象**：装完 Forge 直接 `launch`，启动行 `cp=30`，classpath 只有加载器自己那 29 个库，缺少全部原版库，游戏在 `BootstrapLauncher` 阶段就找不到类；Fabric 则是 `cp=8`。
- **根因**：Forge installer 与 Fabric meta 给的版本 JSON 都是**增量**（`inheritsFrom: "1.20.1"` + 自己的库）。`LaunchSpec::assemble` 只读这一份 JSON，没有回溯父版本。
- **正确做法**：`assemble` 开头遇到 `inherits_from` 就 `merge_versions(&parent, version)`；classpath 用 `HashSet` 按路径去重，保证「安装期已摊平」和「启动期才摊平」两种 JSON 都幂等。父版本 JSON 缺失时只 warn 并按增量启动，别硬失败。
- **判据**：Fabric 实例 `cp=67`、Forge 实例 `cp=88`；两者都能到 `Sound engine started`。

## E-013 Forge 1.12.2 在 Apple Silicon 上卡在 GL 上下文（Rosetta 限制，非代码缺陷）

- **规则 ID**：T-M2-03（Forge 1.7.10–1.12.2）
- **现象**：`install --version 1.12.2 --loader forge --loader-version 14.23.5.2859` 成功（`libraries=62`），`launch` 打完整套 tweak class、`MinecraftForge v14.23.5.2859 Initialized`、`Sound engine started`，随后
  `java.lang.IllegalStateException: glGenLists returned an ID of 0 for a count of 1, GL error (0)`，
  崩溃报告里 `OpenGL: null GL version null, null`，退出码 255。
- **根因**：1.12.2 的 LWJGL 2.9.2 natives 只有 x86_64 版本，Apple Silicon 上只能用 Rosetta 转译的 x64 JVM（`temurin-8-x86_64`）。macOS 26+ 的 Rosetta 不再为 x64 进程提供 OpenGL 硬件上下文，`Display.create()` 拿不到 GL version。给实例加 `-XstartOnFirstThread`（已改为 macOS 自动补）只解决线程亲和性，救不了上下文本身。
- **正确做法**：代码侧不变。已做两件事：① `args::expand` 在 macOS 上自动补 `-XstartOnFirstThread`（1.12 及以前的老 JSON 没有这条带 `osx` 规则的参数）；② 崩溃归因写进台账。真机验证 1.12.2 需要 Intel Mac 或 Linux/Windows x64。
- **判据**：启动日志出现 `Forge Mod Loader version 14.23.5.2859 for Minecraft 1.12.2 loading` 与 `MinecraftForge v14.23.5.2859 Initialized` 即为「加载器链路通」；进主菜单一项在本机记为环境不满足。
- **更正（后续实测推翻本条根因）**：Rosetta 下的 OpenGL 是好的——崩溃来自给 **LWJGL 2** 补 `-XstartOnFirstThread`：该模式下 LWJGL2 拿到 core profile 上下文，display list 不可用（`glGenLists` 返回 0）。`build_argv` 改成「仅 macOS + classpath 含 LWJGL 3 才补这个 flag」之后，1.12.2 Forge 稳定到 `Forge Mod Loader has successfully loaded 4 mods`、`Sound engine started`、`Created: 512x512 textures-atlas`，退出码 0；原版 1.12.2、LiteLoader 1.12.2 同样进主菜单。**「Apple Silicon 没有 GL 上下文」这个结论作废**，别按它去限制老版本实例。

## E-014 Java 8 在 mac/aarch64 上无 Adoptium 包

- **规则 ID**：T-M2-03（老版本 Java 匹配）
- **现象**：`tapmc-cli java install 8` → `Adoptium 没有适用于 8 / mac / aarch64 的 JDK 包`。
- **根因**：Adoptium 从没发布过 `mac/aarch64` 的 Java 8（`/v3/assets/latest/8/hotspot?os=mac&architecture=aarch64` 返回 `[]`），只有 `mac/x64`（8u514，108MB）。
- **正确做法**：`adoptium::latest_release` 在 `NoRelease` 且 `cfg!(target_os = "macos") && arch == Aarch64` 时回退 `X86_64` 并 warn；x64 也失败时把**原始**错误报出来（用户要看到自己平台的真实空洞）。其它平台不做回退——Linux/Windows 的 arm64 没有 Rosetta 兜底。
- **判据**：`java install 8` 末行 `installed java temurin-8-x86_64 …`；`java scan` 列出 `temurin-8-x86_64`。

## E-015 OptiFine 1.12.2 在 macOS 上被 AppKit 线程断言打死（上游，非启动器缺陷）

- **规则 ID**：T-M2-05（OptiFine 检测 + 引导 + 扫描）
- **现象**：扫描识别成功、`verify` 通过、OptiFine 完整加载（`OptiFine_1.12.2_HD_U_G5` / `OpenGL: Apple M5 Max, version 2.1 Metal`），随后
  `*** Terminating app due to uncaught exception 'NSInternalInconsistencyException', reason: 'NSWindow geometry should only be modified on the main thread!'`，
  栈顶为 `liblwjgl.dylib Java_org_lwjgl_opengl_MacOSXDisplay_nSetResizable → -[NSWindow setStyleMask:]`，退出码 -1。
- **根因**：OptiFine 用 xdelta 在内存里改写 `Main`，改写后的窗口初始化在 AWT 兜底模式下调用 `Display.setResizable`，而 LWJGL 2 的 `nSetResizable` 直接碰 AppKit，触发「必须在主线程」断言。加 `-XstartOnFirstThread` 能绕开断言，但 LWJGL2 该模式下拿到的是 core profile 上下文，随后死在 `glGenLists returned an ID of 0`（与 E-013 同一族症状）。同一台机器、同一 JVM 上原版 1.12.2、Forge 1.12.2、LiteLoader 1.12.2 都能到 `Sound engine started`，只有 OptiFine 的内存补丁客户端触发。
- **正确做法**：TapMC 侧**不改**（OptiFine 本来只做「下载 + 引导 + 扫描」，手册 §4.3 明确不自动化安装）。验收只认「手动装完能被识别」：`versions/<game>-OptiFine_<ver>/` 存在即 `detected=`。本机启动项记为环境不满足，与 E-013 同源，换 Intel Mac 或 Linux 再验。
- **判据**：`install --loader optifine` 输出 `detected=1.12.2-OptiFine_HD_U_G5` 且 `verify` 退出 0 即为卡片通过；启动日志出现上述 AppKit 断言不算 TapMC 回归。

## E-016 `LoaderKind` 默认 snake_case 和 CLI 字符串不是一回事

- **规则 ID**：手册 §4.3 `LoaderKind`
- **现象**：`install --loader optifine` 写出的 `instance.json` 是 `"loader": "opti_fine"`，下一次 `verify` 直接报
  `unknown variant 'opti_fine', expected one of vanilla, forge, neo_forge, neoforge, …`。
- **根因**：`#[serde(rename_all = "snake_case")]` 按驼峰拆词，`OptiFine`→`opti_fine`、`NeoForge`→`neo_forge`、`LiteLoader`→`lite_loader`；而 `as_str()`、`version_id_for`、CLI 的 `--loader` 值和用户手改的实例文件都用 `optifine` / `neoforge` / `liteloader`。两套名字并存，写盘用一种、读盘按另一种就炸。
- **正确做法**：这四个变体（含 `LegacyFabric`，CLI 用连字符 `legacy-fabric`）显式 `#[serde(rename = "…", alias = "旧蛇形名")]`——写盘用 CLI 那套名字，旧文件仍读得回来。`LegacyFabric::as_str()` 也改成 `legacy-fabric`；CLI 的 `--loader` 同时接受 `legacy-fabric` 与 `legacy_fabric`。加 `crates/tapmc-core/src/lib.rs` 的 `loader_kind_serde_names_match_disk_and_cli` 把 8 个名字逐一钉死，改枚举就会红。
- **判据**：`cargo test -p tapmc-core loader_kind_serde_names` 通过；`instance.json` 里出现 `opti_fine` 视为回归。

## E-017 Quilt 的 meta 没有 `stable` 字段，按 stable 选版本必然空

- **规则 ID**：T-M2-01（Fabric/Quilt 安装）
- **现象**：`install --version 1.20.1 --loader quilt` → 背景装完原版后报
  `失败：选择加载器版本：1.20.1 没有任何稳定版加载器`。
- **根因**：`pick_loader` 只认 `loader.stable == true`。Fabric（以及 Legacy Fabric）的 v3 meta 有该字段，**Quilt 没有**——`https://meta.quiltmc.org/v3/versions/loader/1.20.1` 的 310 条里 `stable` 全是 `null`，`#[serde(default)]` 一律变 `false`。而且它的顺序不是纯倒序（实测开头是 `0.20.0-beta.9, beta.7, beta.8, beta.1, beta.2, 0.24.0`），所以「取第一个」会拿到 beta。
- **正确做法**：抽 `choose_loader(entries)`：① 有 `stable` 就取它；② 没有就在**不带 `-` 的版本号**里按 `(major, minor, patch)` 取最大；③ 全是预发布才退回第一条。三个分支各一个测试（`choose_loader_*`），Quilt 实测选到 `0.30.2`。
- **判据**：`install --loader quilt` 输出里 `loader_version` 不含 `beta`（实测 `0.30.2`）；`verify` 3647/0/0；启动日志 `Loading Minecraft 1.20.1 with Quilt Loader 0.30.2`。

## E-018 工具链升级后，既有代码突然多了两条 clippy 错（环境漂移）

- **规则 ID**：手册 §3.1「提交前必跑 `cargo xtask gate`」
- **现象**：M2 收口时 `gate: ALL PASS` 的同一份代码，本轮再跑报两条：
  `error: this call to sort_by() can be written more simply (crates/tapmc-ai/src/crash.rs:145)` 与
  `error: literal with an empty format string (crates/tapmc-cli/src/main.rs:1013)`。
- **根因**：不是代码变了，是 clippy 变了。`unnecessary_sort_by` 的新建议（`sort_by_key(Reverse(..))`）与
  `write_literal` 对多行 `writeln!` 参数的判定在 1.100 工具链上收紧了。`-D warnings` 把新的 info 级 lint
  直接升成 error，于是「昨天绿的仓今天红」。
- **正确做法**：按建议改写法，不 `#[allow]`：`hits.sort_by_key(|hit| std::cmp::Reverse(hit.rule.severity))`；
  表头合并成 `writeln!(stdout, "  {:<18} {:<16} 危险级", "工具", "权限")`。改完 `gate` 回到 ALL PASS。
  以后遇到「没动代码但 gate 红」，先 `rustc --version` 看工具链，再判断是回归还是漂移。
- **判据**：`cargo clippy --workspace --all-targets -- -D warnings` 退出 0 且无输出。

## E-019 共享骨架的 header 在 390dp 溢出，页面自己怎么改都没用

- **规则 ID**：手册 §6.1.1「三断点导航」+ §12「不做假入口」
- **现象**：`flutter test` 报 `A RenderFlex overflowed by N pixels on the right`，creator 链是
  `Row ← Column ← Padding ← SectionScaffold ← LaunchPage ← … IndexedStack`，
  constraints `BoxConstraints(w=342.0, 0.0<=h<=Infinity)`、size `342.0×178.0`。
  先把 `LaunchPage` 内部改成 `LayoutBuilder` 窄屏单列后，报错**原样复现**，宽度还是 342。
- **根因**：溢出不发生在页面里，而在 `SectionScaffold` 自己的 header `Row`（标题 `Expanded` + `...actions`）。
  `IndexedStack` 会布局**所有**子页，所以哪怕手机上没切到启动页，这个 Row 也已经按 342dp 排过一次。
  页面内布局再自适应也救不了骨架层。
- **正确做法**：在 `SectionScaffold` 里 `LayoutBuilder` 判宽：`maxWidth < 560` 时标题独占一行、
  actions 用 `Wrap(spacing: TapSpace.sm, runSpacing: TapSpace.sm)` 落到下一行；宽屏才保留 `Row`。
  判据不是「某个页面不溢出」，而是「任何页面挂上去都不溢出」——骨架是所有页面共用的。
- **判据**：`cd app && flutter test` 在 390dp 用例下无 overflow 异常（`+15 ~4` 全绿）。

## E-020 Riverpod 3 与 2.x 的三处签名差异（都在同一轮里踩到）

- **规则 ID**：手册 §3.3「依赖版本钉死，不靠记忆」
- **现象**：① `ref.read(instancesProvider.notifier)` → `The getter 'notifier' isn't defined for the type
  'FutureProvider<List<InstanceSummary>>'`；② `.valueOrNull` → `undefined_getter`；
  ③ `overrides: <Override>[ ... ]` → `Error: 'Override' isn't a type`（整个测试文件加载失败）。
- **根因**：`FutureProvider` 本来就没有 notifier（只有 `AsyncNotifierProvider` 有），我按 `NotifierProvider`
  的习惯写了；`valueOrNull` 在 Riverpod 3 里并入 `.value`（可空返回）；`Override` 不再是公开类型名，
  `overrides` 靠推断即可，显式标注反而编译不过。
- **正确做法**：`FutureProvider` 只 `ref.invalidate(p)` 重新取数，不写 `.state`；取已加载值用 `.value?.x ?? fallback`；
  `ProviderScope(overrides: [p.overrideWith((Ref ref) async => ...)])` 不写元素类型。
- **判据**：`cd app && flutter analyze` 退出 0 且 `No issues found!`。

## E-021 clippy `items_after_test_module`：新加的 pub 函数落在 test 模块后面

- **规则 ID**：手册 §3.1「`cargo clippy --all-targets -- -D warnings`」
- **现象**：`cargo xtask gate` 报 `error: items after a test module` →
  `crates/tapmc-launch/src/process.rs:241`，`gate: 2 项 FAIL`。
- **根因**：`kill_tree_by_pid` / `kill_group` 是收尾时追加到文件末尾的，而文件末尾已经是
  `#[cfg(test)] mod tests { … }`。lint 只看「test 模块之后还有没有 item」，不管它多小。
- **正确做法**：把两个函数整体挪到 `mod tests` **之前**（不 `#[allow]`）；再用 `cargo fmt --all` 修一次缩进。
- **判据**：`cargo xtask gate` → `[fmt][clippy][test][version][acceptance][layout]` 全 PASS。

## E-022 FRB 把 `u64` 映射成 Dart `BigInt`，生成的入口也不是 `rust/lib.dart`

- **规则 ID**：手册 §3.3「FFI 边界：改 Rust 的 `pub fn` 后必须 codegen，并提交生成物」
- **现象**：① `lib/ui/download/download_page.dart` 里 `_compactNumber(hit.downloads)` 报
  `The argument type 'BigInt' can't be assigned to the parameter type 'int'`；
  ② 测试里 `import 'package:tapmc/rust/lib.dart';` → `Error when reading 'lib/rust/lib.dart': No such file
  or directory`，连带 `Undefined name 'RustLib'`。
- **根因**：① `SearchHit.downloads` 是 `u64`，frb 的 Dart 侧映射为 `BigInt`（超过 2^53 也安全），
  不是 `int`；② `dart_output: lib/rust` 下的入口文件是 `frb_generated.dart`（`class RustLib`），
  没有 `lib.dart`——那是我按「Dart 包惯例」想当然写出来的路径。
- **正确做法**：数值字段先看 `lib/rust/api/*.dart` 的实际类型再写 Dart（`u64`→`BigInt`、`u32`→`int`、
  `Option<u32>`→`int?`）；初始化一律
  `import 'package:tapmc/rust/frb_generated.dart';` + `RustLib.init(externalLibrary: ExternalLibrary.open(path))`，
  `ExternalLibrary` 来自 `package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart`。
- **判据**：`cd app && flutter analyze` 退出 0；`flutter test test/catalog_flow_test.dart` 在
  `TAPMC_ROOT=… TAPMC_NET=1` 下 `+3: All tests passed!`。

## E-023 Riverpod 3 的 family 没有 `FutureProviderFamily` 类型名；页面「默认实例」不能只靠 Notifier 的初值

- **规则 ID**：手册 §3.3「依赖版本钉死，不靠记忆」
- **现象**：① `final FutureProviderFamily<ModListing, String> p = FutureProvider.family(...)` →
  `Undefined class 'FutureProviderFamily'`；② 模组页首次 build 全空白（widget 测试里
  `find.text('Sodium')` 命中 0 个），没有任何异常抛出。
- **根因**：① Riverpod 3 的 family 返回类型是内部实现类，公开 API 里没有 `FutureProviderFamily` 这个名字，
  显式标注只会编译不过；② `Notifier.build()` 里 `ref.watch(selectedIdProvider)` 初值是 `null`，
  页面拿到 `instanceId == null` 就直接走「没选中实例」分支，`modsListingProvider` 根本没被请求——
  不是渲染 bug，是数据源没开。
- **正确做法**：family provider 一律写 `final xProvider = FutureProvider.family<T, Arg>((ref, arg) => ...)`
  让类型推断；「默认用第一个实例」这种回落写在**页面**里
  （`picked ?? (instances.value?.isEmpty ?? true ? null : instances.value!.first.id)`），
  Notifier 只存用户手选的值。
- **判据**：`cd app && flutter analyze` 0 issue；`flutter test test/mods_test.dart` → `+7: All tests passed!`。

## E-024 codegen 之后必须重编 dylib；`Override` 不是可写类型名；ListView 懒构建让 byKey 找不到控件

- **规则 ID**：手册 §3.3「生成物与运行时成对」
- **现象**：① 重新 `flutter_rust_bridge_codegen generate` 后跑 `flutter test`，`test/ffi_test.dart` 的 `setUpAll` 抛
  `Bad state: Content hash on Dart side (-879757698) is different from Rust side (1797662589)`；
  ② `ProviderScope(overrides: <Override>[...])` 报 `The name 'Override' isn't a type`；
  ③ 给设置页的开关加了 `Key('ai-master-switch')`，测试里 `find.byKey` 命中 0 个。
- **根因**：① 生成物与 `libtapmc_ffi.dylib` 的内容哈希绑死，Dart 侧重新生成后旧 dylib 就过期；
  ② Riverpod 3 的 `Override` 是内部 `sealed class`，没有导出到公开 API；
  ③ 设置页用 `ListView`，视口外的项根本没 build（默认测试视口 800×600，AI 组在 3000px 以下）。
- **正确做法**：① codegen 之后立刻 `cargo build -p tapmc_ffi`；
  ② `overrides:` 直接写列表字面量，不标类型；
  ③ 测试里先放大视口（`tester.view.physicalSize = const Size(1600, 7200)` + `devicePixelRatio = 1` + `addTearDown(tester.view.reset)`），
  或者用 `scrollUntilVisible`。定位重型页面里的单个开关时给该控件一个 `Key` 仍然值得——按类型数序号会随页面结构变。
- **补充坑**：用 Python 脚本对 Dart 源码做字符串替换时，改完 `dart format` 会重排缩进，**下一次替换的 old_string 就对不上了**，
  而且脚本静默成功——表现为「改了但没生效」。改完必须 `grep` 验证目标字符串真的在文件里。
- **判据**：`cd app && flutter test test/settings_test.dart` → `+8: All tests passed!`。

## E-025 clippy `if-same-then-else` 与 `unnecessary-lazy-evaluations`：两边分支完全相同时直接 return；`ok_or_else` 里错误值不含动态计算时改用 `ok_or`

- **规则 ID**：手册 §3.3「零成本抽象，不写无谓闭包」
- **现象**：`cargo clippy --workspace --all-targets -- -D warnings` 报 `if_same_then_else`（yggdrasil.rs:231-234）和 `unnecessary_lazy_evaluations`（yggdrasil.rs:117-119、service.rs:156）。
- **根因**：① `if body.contains("Invalid credentials") || body.contains("密码") { AuthError::BadCredentials } else { AuthError::BadCredentials }` 两个分支完全相同，clippy 直接报 `if-same-then-else`；② `.ok_or_else(|| AuthError::RefreshExpired)` 中 `AuthError::RefreshExpired` 是常量构造，不需要闭包延迟求值。
- **正确做法**：① 两边相同时直接 `return AuthError::BadCredentials`；② `.ok_or(AuthError::RefreshExpired)` 代替 `.ok_or_else(|| AuthError::RefreshExpired)`。
- **判据**：`cargo xtask gate` 中 `[clippy] PASS`。

## E-026 material_ui 不提供 Widget/BuildContext 等基础类型；StatelessWidget 不能调用 setState

- **规则 ID**：手册 §3.3「依赖版本钉死，不靠记忆」
- **现象**：① 重写 `server_page.dart` 时只导入 `material_ui`，报 `Undefined class 'Widget'` / `Undefined class 'BuildContext'`；② `_CoreSelectionStep` 和 `_VersionStep` 是 StatelessWidget 但调用 `setState(() {})`，报 `The method 'setState' isn't defined for the type '_CoreSelectionStep'`。
- **根因**：① `material_ui` 只提供 UI 组件（TextButton、Icon、Column 等），不提供 Flutter 基础类型（Widget、BuildContext、VoidCallback）；② StatelessWidget 没有 setState，只有 StatefulWidget 有。
- **正确做法**：① 如需 Widget/BuildContext 等基础类型，显式导入 `package:flutter/widgets.dart`（或 `package:flutter/material.dart`）；② 如果子组件不需要管理状态，让父组件管理（如 `_CreateServerWizardState` 管理 `_selectedCore`/`_selectedVersion`），子组件只展示；③ 如果子组件需要管理状态，改为 StatefulWidget。
- **判据**：`cd app && flutter analyze` 无 error（info 级告警可接受）；`flutter test` 全绿。

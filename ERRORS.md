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

## E-014 Java 8 在 mac/aarch64 上无 Adoptium 包

- **规则 ID**：T-M2-03（老版本 Java 匹配）
- **现象**：`tapmc-cli java install 8` → `Adoptium 没有适用于 8 / mac / aarch64 的 JDK 包`。
- **根因**：Adoptium 从没发布过 `mac/aarch64` 的 Java 8（`/v3/assets/latest/8/hotspot?os=mac&architecture=aarch64` 返回 `[]`），只有 `mac/x64`（8u514，108MB）。
- **正确做法**：`adoptium::latest_release` 在 `NoRelease` 且 `cfg!(target_os = "macos") && arch == Aarch64` 时回退 `X86_64` 并 warn；x64 也失败时把**原始**错误报出来（用户要看到自己平台的真实空洞）。其它平台不做回退——Linux/Windows 的 arm64 没有 Rosetta 兜底。
- **判据**：`java install 8` 末行 `installed java temurin-8-x86_64 …`；`java scan` 列出 `temurin-8-x86_64`。

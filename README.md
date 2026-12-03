[简体中文](README.md) | [English](README_EN.md)

# TapMC

**面向七端的《我的世界》Java 版启动器：Rust 核心负责下载、解压与进程管理，Flutter 负责七端一致的界面。**

> **仓库描述 / Description**：`TapMC：一个面向七端（Android、iOS、Windows、macOS、Linux、Web、HarmonyOS）的《我的世界》Java 版启动器——Rust 核心负责下载、解压与进程管理，Flutter 负责七端一致的界面。 | TapMC: a Minecraft Java Edition launcher on seven platforms — a Rust core with a Flutter UI across desktop and mobile.`
>
> **话题标签 / Topics**（20 个，仅英文）：`minecraft`、`minecraft-launcher`、`minecraft-java-edition`、`launcher`、`game-launcher`、`mod-manager`、`modpack`、`modding`、`instance-manager`、`rust`、`dart`、`flutter`、`java`、`cross-platform`、`android`、`ios`、`windows`、`macos`、`linux`、`harmonyos`

![Status](https://img.shields.io/badge/status-M6-M7%20partial-blue?style=flat-square)
[![License](https://img.shields.io/badge/license-Apache--2.0%20%7C%20MIT-blue?style=flat-square)](./LICENSING.md)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Flutter](https://img.shields.io/badge/Flutter-3.24%2B-02569B?style=flat-square&logo=flutter&logoColor=white)](https://flutter.dev/)

> **当前状态：`0.0.1`，M6–M7 推进中。** 当前 Cargo workspace 共 **19 个 package**：18 个 `tapmc-*` 业务 crate 加 `tapmc-xtask`；Rust **75 文件 / 28827 行**、Dart **14245 行**（`app/lib` + `app/test`）。Rust 测试 **324 passed**，Flutter 测试 **38 passed / 11 skipped**，`cargo run -q -p tapmc-xtask -- gate` 输出 **ALL PASS**。
>
> **已完成**：M0–M3 收口，包含安装 / 启动 / 校验、八种加载器安装、模组元数据与依赖、桌面 Flutter 七区界面、账户与设置落盘、AI FFI 权限与脱敏、日志崩溃规则库。
>
> **仍待环境或人工验收**：M4 移动端底层与输入注入、M5 部分 AI 工具、M6 遥控端到端、M7 签名 / 发布 / 性能基线。CurseForge 带 Key 路径亦待人工验证。
>
> 门禁：`cargo run -q -p tapmc-xtask -- gate` → **ALL PASS**。

---

## 一、项目名称与定位

**是什么**：一个《我的世界》Java 版启动器，覆盖七个平台——Android、iOS、Windows、macOS、Linux、Web、HarmonyOS。

| 维度 | 定位 |
|---|---|
| **对象** | 《我的世界》Java 版的安装、启动与实例管理 |
| **形态** | Rust 核心（下载 / 解压 / 进程）+ Flutter 界面（七端一致） |
| **技术栈** | Rust 2021 + Flutter 3.24+ |
| **解决** | 现有启动器覆盖不到七端，尤其 HarmonyOS 与 Web 无成熟方案 |
| **不产出** | 不内置游戏本体、不分发 Mojang 素材、不做账号交易 |

**一句话定位**：一个在手机上也能正常玩的 Java 版启动器，七端共用同一套核心逻辑。

**当前版本**：`0.0.1`｜**阶段**：M6–M7 推进中｜**许可**：Apache-2.0 OR MIT

### 1.1 名字

`TapMC` = Tap + MC，指「点一下就能进 MC」。

### 1.2 18 个业务 crate + `tapmc-xtask`

| crate | 职责 |
|---|---|
| `tapmc-paths` | 19 项标准目录、实例 / 资源 / 版本 / Java 路径、平台根 |
| `tapmc-meta` | 版本清单 JSON 解析 + 四级降级缓存（新 → 官方 → BMCLAPI → 陈旧） |
| `tapmc-download` | 8 并发、Range 续传、SHA1/SHA256 校验、镜像回退 |
| `tapmc-java` | 三平台 Java 探测 + Adoptium 下载解压 + 版本选择 |
| `tapmc-install` | 安装事务：库 / 原生 / 资源 / client + `instance.json` |
| `tapmc-launch` | `LaunchSpec` 构造、`build_argv`、进程组杀 |
| `tapmc-mods` | 模组元数据、依赖 / 冲突检查、Modrinth 源、启停与删除 |
| `tapmc-remote` | 遥控协议与配对码 |
| `tapmc-server` | 服务端管理 |
| `tapmc-ai` | AI 层：脱敏、能力授权、日志切片、崩溃规则库 |
| `tapmc-core` | 共享类型与错误 |
| `tapmc-cli` | 命令行门面：`install` / `launch` / `verify` / `list` / `java` / `mods` / `ai` |
| `tapmc-auth` | 离线、微软设备码、authlib-injector 账户 |
| `tapmc-settings` | `settings.json` 读写、坏文件保护、原子写 |
| `tapmc-import` | PCL2 / HMCL / BakaXL / MultiMC·Prism / 官方启动器实例导入 |
| `tapmc-backup` | 实例与存档备份、恢复、列表 |
| `tapmc-http` | 统一 HTTP 客户端、IPv4-first DNS、UA / timeout 单点收束 |
| `tapmc-xtask` | 门禁与八端产物脚本（非业务 crate） |

---

## 二、项目简介

### 2.1 背景

《我的世界》Java 版启动器已有 PCL2、HMCL、MultiMC 等多个成熟选择。它们的问题不在功能，而在**平台覆盖**：绝大多数只做 Windows，少数做 macOS/Linux，**没有一个是七端可用的**。

想在同一台设备的手机上玩同一个实例、想在浏览器里给朋友看一眼存档、想在鸿蒙平板上继续——现有启动器给不出答案。

### 2.2 要解决的问题

| 问题 | 现状 | 本项目的答案 |
|---|---|---|
| 七个平台七套实现 | 每端重写一遍业务逻辑，行为不一致 | **一份 Rust 核心 + 七套 Flutter UI**，业务逻辑只写一次 |
| 手机端「能启动」但「不能用」 | 触控层缺失、虚拟摇杆不跟手、无法装模组 | 专门的 Android 原生层（JNI + EGL + GL4ES） |
| 实例目录结构各家不同 | 换启动器等于重建实例 | 严格固定的实例目录规范（R-TAP-11），可被其他工具读取 |
| 下载中断就重来 | 无断点续传、无并发、无校验 | SHA1/SHA256 校验 + 8 路并发 + 事务文件落地 |

### 2.3 核心思路

```text
┌─────────────────────────────────────────────┐
│  Flutter UI（七端各一套，行为一致）           │
│  Android / iOS / Windows / macOS / Linux     │
│  / Web / HarmonyOS                           │
└──────────────────┬──────────────────────────┘
                   │ FFI（flutter_rust_bridge）
┌──────────────────▼──────────────────────────┐
│  Rust 核心（18 个业务 crate，只写一次）        │
│  core paths meta download java install       │
│  mods launch server ai auth settings import   │
│  backup http remote xtask                     │
└─────────────────────────────────────────────┘
```

**为什么是 Rust + Flutter 组合**：下载、解压、进程管理、文件校验是 IO 与系统调用密集型，Rust 的零成本抽象与 `tokio` 生态成熟；七端 UI 一致性只有 Flutter 做得到。代价是 FFI 边界必须严格（见第五章）。

### 2.4 适用场景

- 需要在多个平台（尤其含 Android 与鸿蒙）上玩同一个 Java 版实例；
- 需要启动器本身可被脚本与 AI 驱动（`tapmc-cli` 提供顶层命令行入口，UI 操作尚未全部映射）；
- 需要实例目录结构稳定、可被其他工具读取。

### 2.5 不适用场景

| 场景 | 原因 |
|---|---|
| 只玩 Windows 且只要官方启动器功能 | 用 PCL2 更省事，本项目七端抽象对单端是负担 |
| 需要基岩版（Bedrock） | 本项目只做 Java 版 |
| 需要 1.17+ 的 Android 原生渲染 | **GL4ES 在 1.17+ 上大概率跑不起来**，M4 范围锁在 1.16.5 及以下 |
| 需要商业分发 | 本项目不处理 Mojang 的 EULA 与商业授权 |

### 2.6 优势与局限

**优势**

| 优势 | 说明 | 验证方式 |
|---|---|---|
| 七端一份业务逻辑 | 18 个业务 crate 共用核心，平台差异收敛在 `tapmc-paths` 与 `tapmc-launch` | `grep -rn 'cfg(target_os' crates/` 只命中两处 |
| 实例目录可互操作 | 目录结构与 PCL2/HMCL 兼容，可互相读取 | `cargo xtask check-layout` 退出 0 |
| 启动参数单一构造点 | 命令行只在 `tapmc-launch::build_argv` 拼装 | `grep -rn '"-cp"' crates/` 只命中 launch |
| 命令行入口 | 七个顶层子命令覆盖安装、启动、校验、Java、模组与 AI 基础操作 | `tapmc-cli --help` 列出 7 个子命令；UI 操作尚未全部映射 |

**局限**

| 局限 | 影响范围 | 临时规避方式 |
|---|---|---|
| Android 1.17+ 无法原生渲染 | Android 端只能玩 1.16.5 及以下 | 用远程串流（`tapmc-remote`）连桌面端 |
| 鸿蒙端为遥控形态，非真启动 | 鸿蒙上只能控制其他设备的实例 | 无 |
| Web 端为遥控形态 | 浏览器里不能真启动游戏 | 无 |
| 当前 `0.0.1`，M4–M7 仍有环境 / 人工项 | 移动端、签名发布、性能基线 | 按 `PROGRESS.md` 逐卡推进 |

---

## 三、核心功能

### 3.1 实例管理

- **创建实例**：选择游戏版本 + 加载器（原版 / Forge / Fabric / NeoForge / Quilt / LiteLoader）→ 生成独立实例目录，`instance.json` 记录全部元数据。
- **隔离模式**：每个实例可有独立的 `mods/` `config/` `saves/`，也可共享 `<root>/shared/` 下的公共资源。
- **导入导出**：`tapmc-cli export <instance>` 打包为 `.tapmcpack`，含实例元数据与全部模组。

### 3.2 下载与安装

- **版本清单**：从 Mojang 官方 `version_manifest_v2.json` 拉取，本地缓存 24 小时。
- **并发下载**：默认 8 路（范围 1–32），SHA1 校验，失败重下最多 3 次。
- **事务落地**：先写 `<target>.tmp`，校验通过后 `rename` 原子替换，中断不留半个文件。

### 3.3 Java 运行时

- **自动匹配**：从版本 JSON 的 `javaVersion.majorVersion` 读取所需主版本，与已安装运行时比对。
- **自动下载**：缺失时从 Adoptium / Zulu 下载对应平台的 JRE。
- **多版本共存**：`<root>/java/<major>/` 各自独立，切换实例自动切换运行时。

### 3.4 模组管理

- **依赖解析**：读取模组 JAR 的 `fabric.mod.json` / `META-INF/mods.toml`，解析依赖与冲突。
- **启用禁用**：重命名为 `.disabled` 后缀，不改文件内容。
- **更新检查**：按 Modrinth / CurseForge 的 project ID 查询新版本。

### 3.5 启动与进程管理

- **参数构造**：`tapmc-launch::build_argv` 单一函数产出完整命令行，含 classpath、native 路径、JVM 参数、游戏参数。
- **进程树回收**：Unix 用 `killpg`、Windows 用 Job Object，确保 Java 的子进程一起退出。
- **崩溃分析**：读取 `logs/latest.log` 与 `crash-reports/`，按规则库匹配已知崩溃模式并给出处置建议。

### 3.6 开服台

- **七区布局**：概览、控制台、玩家、白名单、属性、备份、定时任务。
- **RCON**：通过 RCON 协议发送命令，不依赖服务器控制台。
- **备份**：定时打包世界目录，保留 N 份。
- **仅桌面三端**：Android / iOS / Web / 鸿蒙为**占位页**，不是「受限」也不是「隐藏」。原因不是做不出来，是**做出来会损坏存档**——服务端是常驻 JVM 进程，手机后台会被系统回收，被杀时正在写 `region/*.mca` 就是坏档。占位页固定四段（本端不提供 / 为什么 / 现在怎么办 / 以后会不会做），页底跳「多端遥控」，把「不能做」转成「有替代路径」。

### 3.7 显示形态与移动端交互

游戏画面「怎么摆在屏幕上」是一等能力，不是设置项里的一个开关。三类形态的实现路径完全不同，混在一起写必然互相踩。

- **画中画（PiP）**：游戏画面浮在启动器界面之上，可拖动、可缩放、可缩到角落，主界面仍可操作。硬要求四条——不抢焦点、不阻塞主线程（主窗口掉帧 ≤5%）、可恢复（还原不重启游戏）、位置尺寸置顶按实例持久化。仅对「已启动且窗口化运行」的实例生效；独占全屏不支持。
- **多标签页**：一个窗口内多个标签，每标签一个实例或一个页面（实例 / 开服台 / 日志 / AI）。**关标签 ≠ 关实例**——关标签只卸载 UI，进程继续跑（否则误关就把挂机几小时的世界关了）。停止实例是独立动作，必须二次确认。
- **全屏 / 铺满**：全屏独占屏幕并隐藏菜单栏 / 任务栏 / Dock；铺满贴合工作区、保留标题栏。两者快捷键可切，切换后游戏分辨率跟随，**不许出现黑边、拉伸或「退不出全屏」**。
- **手机侧拉菜单**：进入游戏后从屏幕左右边缘向内滑，呼出侧拉面板，交互对齐系统游戏侧边栏（数百万用户已有的肌肉记忆，重新发明只会让人学不会）。12dp 热区、24dp 触发、开启前无视觉反馈；面板**不暂停游戏**（挂机场景下暂停会掉线）；项固定六项（返回启动器 / 实例切换 / 触控布局 / 日志 / 截图 / 设置），不增不减——一旦允许加项，它就退化成第二个主界面。
- **与系统手势的冲突必须处理**：侧拉热区只在游戏运行时启用，且提供「左 / 右 / 关闭」三选一让用户避开系统返回手势；检测到系统侧边栏时首次进入提示，**不静默退出**（用户可能就要用我们这一个）。

### 3.8 AI 层（可选，默认关闭）

**AI 层不是「加个聊天框」。** 一个启动器接 AI 只有两种做法：要么做成悬浮对话框让用户自己粘日志（没有存在价值），要么让 AI 真的能读文件、改配置、装模组、启进程（有真实风险）。本项目只做后者，因此这一节的重点不是「AI 能做什么」，是**它做错时谁兜底**。

- **六项能力**（各自独立开关，默认全关）：崩溃分析、写数据包、写脚本、写完整模组、接管操作（逐项授权）、陪玩（基于 `azalea` 的协议机器人）。
- **用户自备模型端点**：只支持 OpenAI 兼容的 `/chat/completions`。不内置任何模型、不内置 API Key、不代付费用。默认推荐本地推理（`http://127.0.0.1:1234/v1`），日志不出本机。
- **逐项授权**：每个动作必须单独授权，授权记录持久化，可一键撤销全部（R-TAP-07）。
- **工具白名单**：AI 只能调用注册表里登记过的工具；`run_command`（执行任意命令）默认**不出现在模型可见的工具列表里**——看不见的东西无法被提示注入利用（R-TAP-07b）。
- **出网脱敏**：用户名、内网 IP、token、UUID 永不发出，脱敏统一在 `AiBackend::infer` 内做，不依赖调用方自觉（R-TAP-07a）。
- **失败必须降级，且 AI 挂了产品照用**：端点不通退回纯本地规则库；Key 失效降为只读。关掉 AI + 断网，装模组、启动游戏、开服台七区、崩溃本地规则分析全部照常可用（R-TAP-07c）。
- **成本可见**：常驻显示请求数 / 输入 token / 输出 token；单次任务默认 50 次请求硬上限，防止陪玩跑一夜账单爆炸。

### 3.9 远程遥控

- **三端**：iOS / Web / 鸿蒙只做遥控，通过 `tapmc-remote` 的 WebSocket 协议连到桌面端。
- **协议**：JSON-RPC over WebSocket，含鉴权、心跳、断线重连。

---

## 四、核心特性

### 4.1 七端一份业务逻辑

- **价值**：七个平台的实例、下载、模组、Java 逻辑只写一次，行为完全一致。不这样做就要维护七份等价代码，任一处修 bug 都要改七遍。
- **实现方式**：18 个业务 crate 共享核心类型与路径约束，平台差异通过 `#[cfg(target_os)]` 收敛到两处。关键文件：`crates/tapmc-core/src/`、`crates/tapmc-paths/src/lib.rs`。
- **差异化**：PCL2 只有 Windows 实现；HMCL 有 Java 跨平台但 UI 是 Swing，移动端体验差；MultiMC 只有桌面三端。本项目是唯一在 Android 上真启动、在鸿蒙/Web 上遥控的方案。
- **证据**：`grep -rn 'cfg(target_os' crates/` 仅命中 `tapmc-paths` 与 `tapmc-launch`，见 `PROGRESS.md` 硬门禁记录。

### 4.2 实例目录规范

- **价值**：实例目录可被其他启动器读取与写入，换工具不重建。不固定结构的话每个启动器一套布局，用户被锁死。
- **实现方式**：`<root>/instances/<id>/{instance.json, .minecraft/, natives/}` 固定三层；共享资源在 `<root>/shared/`。规范定义在 `crates/tapmc-paths/src/lib.rs`。
- **差异化**：PCL2 用 `.minecraft/versions/<ver>/` 平铺，多实例靠命名区分；本项目每个实例独立目录，天然隔离。
- **证据**：`cargo xtask check-layout` 对所有实例目录做结构校验，退出 0。

### 4.3 事务文件落地

- **价值**：下载中断、磁盘满、进程被杀，都不留半个损坏文件。不做事务的话，一个 `.jar` 下到 90% 被中断，下次启动直接 `ClassFormatError`。
- **实现方式**：`crates/tapmc-download/src/transaction.rs` 的 `Transaction` 类型：写 `.tmp` → 校验 SHA → `fs::rename`。`Drop` 时自动清理未提交的临时文件。
- **差异化**：HMCL 用「先下到临时目录再移动」，跨文件系统时 `rename` 会退化为拷贝；本项目在目标目录内建临时文件，保证 `rename` 原子。
- **证据（验收目标，M1 落地）**：`cargo test transaction` 覆盖 5 种中断场景（写一半、校验失败、重名、磁盘满、进程被杀）。

### 4.4 启动参数单一构造点

- **价值**：命令行参数错一个字符游戏就起不来，而参数组合有 40+ 项。散落在多处必然不一致。
- **实现方式**：`crates/tapmc-launch/src/argv.rs` 的 `build_argv(&Instance, &JavaRuntime, &LaunchOptions) -> Vec<String>` 是唯一构造点。
- **差异化**：多数启动器在多个地方拼 `-cp`（启动、调试、导出各一份），本项目只有一个。
- **证据（验收目标，M1 落地）**：`grep -rn '"-cp"' crates/` 只命中 `tapmc-launch`；`cargo test launch_argv` 对 12 种参数组合做快照测试。

---

## 五、设计细节与工程取舍

### 5.1 下载并发数的默认值

- **场景**：用户网络带宽从 10Mbps 到 1Gbps 不等，并发过高会触发 CDN 限流，过低则浪费带宽。
- **处理方式**：默认 8 路，范围 1–32，用户可配。超范围直接拒绝并报错（R-TAP-12），不静默钳制。
- **原因**：实测 8 路在 100Mbps 带宽下能跑满，且不在 Mojang CDN 的限流阈值内。静默钳制会让用户以为设置生效了。

### 5.2 进程树回收

- **场景**：Java 启动后会 fork 子进程（如 `jspawnhelper`），只杀父进程会留下孤儿。
- **处理方式**：Unix 用 `setsid` 建进程组 + `killpg(-pgid)`；Windows 用 Job Object 并设置 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`。
- **原因**：不用进程组的话，用户点「停止」后 `java` 进程还在跑，端口被占用，下次启动失败。

### 5.3 路径拼装统一入口

- **场景**：`format!("{}/.minecraft", home)` 这类手拼路径在 Windows 上会得到 `C:\Users\x/.minecraft`，混用分隔符。
- **处理方式**：所有路径必须走 `tapmc-core::paths::Root`，禁止手拼（R-TAP-04）。
- **原因**：`PathBuf::join` 会处理分隔符与规范化；手拼在中文用户名、带空格路径、UNC 路径上都会出问题。

### 5.4 FFI 边界纪律

- **场景**：Flutter ↔ Rust 每次都跨语言调用，传错类型会直接崩溃且难定位。
- **处理方式**：只用 `flutter_rust_bridge` 生成的类型，不手写 `extern "C"`。所有跨边界类型必须 `#[frb]` 标注且可序列化。
- **原因**：手写 FFI 的 `unsafe` 块无法被 Rust 的类型系统保护，一个 `*mut u8` 生命周期错就是段错误。

### 5.5 平台差异收敛

- **场景**：七个平台的路径规则、进程管理、Java 定位方式都不同。
- **处理方式**：定义 `Platform` trait（`paths()` / `spawn()` / `java_home()`），每平台一个实现，其余 crate 只依赖 trait。
- **原因**：这样业务代码零 `cfg`，新增平台只加一个实现文件。

### 5.6 不静默更新

- **场景**：启动器自动替换自身二进制是常见做法，但用户可能正在用旧版排查问题。
- **处理方式**：检查到新版本只提示，用户确认后才下载替换（R-TAP-15）。
- **原因**：静默更新会让「版本不一致」成为无法复现的 bug 来源。

### 5.7 空态与加载态

- **场景**：首次启动时没有任何实例，直接展示空列表会让用户以为坏了。
- **处理方式**：空态给出「创建第一个实例」的主按钮 + 三条常见问题链接；加载态显示进度百分比与当前文件名。
- **原因**：启动器首次体验决定了用户会不会用第二次。

### 5.8 弱网与离线

- **场景**：网络抖动时下载中断，用户不想从头再来。
- **处理方式**：断点续传（HTTP Range）+ 已下载文件哈希缓存 + 离线模式（跳过所有网络检查）。
- **原因**：国内访问 Mojang CDN 经常超时，没有离线模式等于不可用。

### 5.9 UI 线程保护

- **场景**：解压大模组包时，如果在 UI 线程做，界面会冻结。
- **处理方式**：任何超过 16ms 的操作必须移到后台 isolate（R-TAP-16）。
- **原因**：Flutter 的 UI 线程冻结超过 5 秒会被系统判定为 ANR 并杀掉。

### 5.10 向后兼容

- **场景**：`instance.json` 的 schema 会演进，旧版启动器读新版实例会失败。
- **处理方式**：`instance.json` 有 `schemaVersion` 字段，向后兼容只加字段不删字段，读不懂的字段忽略而非报错。
- **原因**：用户不会同时升级所有设备上的启动器。

---

## 六、技术栈与依赖清单

| 类别 | 技术或组件 | 版本约束 | 用途 |
|---|---|---|---|
| 核心语言 | Rust | edition 2021，MSRV 1.80 | 18 个业务 crate 的全部业务逻辑 |
| 异步运行时 | `tokio` | 1.x | 下载、进程管理、RCON |
| HTTP | `reqwest` | 0.12.x | 版本清单、资源下载 |
| 序列化 | `serde` + `serde_json` | 1.x | 实例元数据、版本 JSON |
| 哈希 | `sha1` / `sha2` | 0.10.x / 0.10.x | 文件校验 |
| 压缩 | `zip` / `flate2` | 2.x / 1.x | 实例导入导出、资源解压 |
| 日志 | `tracing` + `tracing-subscriber` | 0.1.x / 0.3.x | 结构化日志 |
| UI | Flutter | ≥3.24（Dart ≥3.5） | 七端界面 |
| FFI | `flutter_rust_bridge` | 2.x | Dart ↔ Rust 绑定 |
| 游戏协议 | `azalea` | 0.11.x | AI 陪玩的机器人客户端 |
| 构建 | `cargo` + `flutter build` | — | 编译 |
| 测试 | `cargo test` + `flutter test` | — | 单元与集成测试 |

第三方依赖明细与许可证见 [NOTICE](./NOTICE)。

---

## 七、安装与部署

### 7.1 从源码构建

环境要求：Rust 1.80+、Flutter 3.24+、Java 21（构建 `tapmc-java` 的测试需要）。

```bash
git clone https://github.com/ntars/TapMC.git
cd TapMC

# 构建 Rust 核心
cargo build --release

# 构建 Flutter UI（以 macOS 为例）
cd app
flutter pub get
flutter build macos --release
```

验证安装：

```bash
./target/release/tapmc-cli --version
```

输出：

```text
tapmc-cli 0.0.1
```

### 7.2 升级与卸载

升级：`git pull && cargo build --release`。卸载：删除 `target/` 与 `app/build/`，用户数据在 `<root>/` 下需手动清理。

### 7.3 容器化

当前不提供容器镜像。启动器需要访问 GPU 与用户文件系统，容器化收益有限。

---

## 八、快速开始

以下为已实测的原版 1.20.1 安装、校验与启动路径：

```bash
# 安装原版实例
tapmc-cli install --version 1.20.1 --instance 1.20.1

# 校验与列出
tapmc-cli verify --instance 1.20.1
tapmc-cli list

# 离线启动
tapmc-cli launch --instance 1.20.1 --offline
```

实测记录：1.20.1 安装 `737467019` 字节、58 库、16 原生、3577 资源；`verify` 3636/0/0；`launch` 到游戏主菜单。加载器安装、模组管理与 AI 能力状态见 `PROGRESS.md`。

---

## 九、配置说明

配置文件：`<root>/settings.json`。字段落盘为 `snake_case`，当前结构由 `crates/tapmc-settings/src/lib.rs` 定义。

| 键名 | 类型 | 默认值 | 作用 |
|---|---|---|---|
| `schema` | int | 当前 schema | 设置文件版本；读旧值会抬到当前版本 |
| `root_override` | string? | `null` | 根目录覆盖；空则用平台默认目录 |
| `java_path` | string? | `null` | 手动指定 Java 可执行文件 |
| `java_major` | int | `0` | 强制 Java 大版本；0 = 自动 |
| `default_memory_mb` | int | `4096` | 新实例默认内存（MB） |
| `auto_memory` | bool | `true` | 内存交给自动推算 |
| `max_concurrent` | int | `8` | 下载并发数 |
| `download_mirror` | string | `official` | 下载源：`official` / `bmclapi` |
| `keep_cache` | bool | `true` | 保留安装缓存 |
| `theme_mode` | string | `dark` | `dark` / `light` / `system` |
| `pip_enabled` | bool | `false` | 画中画（桌面三端） |
| `tabs_enabled` | bool | `true` | 多标签页（桌面三端） |
| `auto_update_mods` | bool | `true` | 启动时检查模组更新 |
| `account_id` | string? | `null` | 当前账户 id |
| `ai_enabled` | bool | `false` | AI 总闸 |
| `ai_features` | string[] | `[]` | 已授权的 AI 能力名 |

环境变量：`TAPMC_ROOT` 覆盖数据根目录，`RUST_LOG` 控制日志级别。设置修改后需重启生效。

---

## 十、API 与模块说明

`tapmc-cli` 以子命令形式提供全部能力。

```bash
tapmc-cli <command> [options]
```

当前 `tapmc-cli --help` 暴露六个子命令：

| 子命令 | 作用 |
|---|---|
| `install` | 安装实例；`--version <id> --instance <id>`，可选 `--loader` / `--name` / `--skip-assets` / `--pool` |
| `launch` | 启动实例；`--instance <id> [--offline] [--width <px>] [--height <px>]` |
| `verify` | 校验实例文件完整性（SHA1） |
| `list` | 列出所有实例 |
| `java` | `scan` / `match --instance <id>` / `install <主版本>` |
| `mods` | `list` / `check` / `dir` / `add` / `remove` / `enable` / `disable` / `parse` |
| `ai` | `status` / `perms` / `grant <能力>` / `revoke <能力>` / `diag <日志路径>` |

AI 能力名：`crash-analysis`、`write-datapack`、`write-script`、`write-full-mod`、`takeover`、`companion`。大量 UI 操作尚未一一映射为 CLI 子命令，不能以「所有 UI 操作都有 CLI 对应」描述现状。

错误码：

| 错误码 | 含义 | 处理方式 |
|---|---|---|
| `E1001` | 根目录不可写 | 检查权限 |
| `E1002` | 实例不存在 | `tapmc-cli instance list` |
| `E2001` | 下载校验失败 | 重试；连续失败检查镜像 |
| `E2002` | 磁盘空间不足 | 清理磁盘 |
| `E3001` | Java 版本不匹配 | `tapmc-cli java install --instance X` |
| `E4001` | 模组依赖缺失 | `tapmc-cli mods install <dep>` |
| `E5001` | 启动失败（非零退出码） | `tapmc-cli crash analyze logs/latest.log` |

限流与配额：无（本地工具）。

---

## 十一、目录结构

```text
TapMC/
├── Cargo.toml              # workspace：18 个业务 crate + tapmc-xtask
├── VERSION                 # 版本单一源（0.0.1）
├── crates/
│   ├── tapmc-core/         # 核心类型：Instance / LoaderKind / MemorySpec
│   ├── tapmc-paths/        # 路径规范（R-TAP-04 的唯一定义处）
│   ├── tapmc-meta/         # 版本清单拉取与解析
│   ├── tapmc-download/     # 并发下载 + 事务文件（R-TAP-03/05）
│   ├── tapmc-java/         # Java 运行时匹配与下载
│   ├── tapmc-install/      # 实例创建、导入导出
│   ├── tapmc-mods/         # 模组元数据、依赖 / 冲突、源与启停
│   ├── tapmc-launch/       # 启动参数构造 + 进程管理（R-TAP-09/10）
│   ├── tapmc-server/       # 开服台
│   ├── tapmc-ai/           # AI 层：AiBackend / 工具注册表 / redact（R-TAP-06/07a/07b/07c）
│   ├── tapmc-remote/       # 遥控协议
│   ├── tapmc-auth/         # 账户：离线 / 微软设备码 / authlib-injector
│   ├── tapmc-settings/     # settings.json 读写
│   ├── tapmc-import/       # PCL2 / HMCL / BakaXL / MultiMC·Prism 导入
│   ├── tapmc-backup/       # 实例与存档备份
│   ├── tapmc-http/         # 统一 HTTP 客户端与 DNS / UA / timeout
│   └── tapmc-xtask/        # 门禁与八端产物脚本
├── app/                    # Flutter UI（七端工程；桌面闭环已走通）
│   ├── lib/                # Dart 代码
│   ├── android/ ios/ macos/ windows/ linux/ web/
├── PROGRESS.md             # 阶段状态（四段）
├── ACCEPTANCE.sha256       # 验收命令台账
├── ERRORS.md               # 返工三元组
├── TODO.md                 # 待决清单（给人看）
├── LICENSE                 # Apache-2.0
├── LICENSE-MIT             # MIT
├── LICENSING.md            # 分层说明
└── NOTICE                  # 第三方依赖与素材
```

---

## 十二、性能表现

测试环境：Mac Studio M5 Max / 128GB / macOS 15。

测试方法：`cargo bench` + 本地 100Mbps 网络。

| 指标 | 目标值 | 对比基线（HMCL） |
|---|---|---|
| 冷启动到主界面 | < 800ms | ~1.2s（JVM 启动开销） |
| 1.20.1 资源下载（100Mbps） | < 60s | ~90s（单线程） |
| 实例列表渲染（100 个实例） | < 16ms | 不适用 |
| 内存峰值（空闲） | < 80MB | ~350MB（JVM） |

**瓶颈分析**：下载受 CDN 带宽限制；Flutter Web 端首屏受 CanvasKit 加载影响（~2MB）。

**调优建议**：国内用户配置 `download.mirror`；实例数超过 100 时建议拆分根目录。

> 上述为目标值。`PROGRESS.md` 中 M7-06 性能基线仍为人工项，当前不得把它们当作实测结果。

---

## 十三、安全与隐私

**数据收集**：不收集任何数据。无遥测、无统计、无崩溃上报。

**数据存储**：全部在本机 `<root>/` 下。账号信息（若启用）加密存储在 `<root>/accounts/`，密钥存系统钥匙串。

**传输加密**：所有下载走 HTTPS。RCON 默认只监听 `127.0.0.1`。

**权限模型**：AI 层每个动作必须逐项授权（R-TAP-07），授权记录持久化，可一键撤销全部。

**AI 出网边界**（R-TAP-07a）：

| 内容 | 默认 | 可否关闭 |
|---|---|---|
| 日志片段 | 发送（诊断必需） | 可；关了只能靠本地规则库 |
| 实例配置（版本 / 加载器 / 内存） | 发送 | 可 |
| 已装模组清单（名 + 版本） | 发送 | 可 |
| 文件路径中的用户名 | **替换为 `<user>`** | 不可 |
| 内网 IP / 服务器地址 | **替换为 `<server>`** | 不可 |
| 账户 token / UUID | **永不发送** | 不可 |
| 存档内容 / 聊天记录 | **永不发送** | 不可 |

脱敏统一在 `AiBackend::infer` 内执行，不依赖各调用点自觉。用本地推理端点时以上全部不出本机。

**已知风险**：
- 模组 JAR 是任意代码，启动即执行。本项目只做依赖检查，不做沙箱。
- 遥控协议默认无鉴权（本机回环），暴露到公网需自行加 TLS 与认证。
- **AI 层面对提示注入**：崩溃日志与模组描述都可能是攻击面。缓解手段是「`Forbidden` 级工具不进入模型可见列表 + `Confirm` 级动作必须由 UI 弹窗（AI 不能自己渲染确认框）+ 所有工具参数做 schema 校验与路径规范化」。这三条挡不住全部，但把后果限制在「用户点错一次确认」的量级。**不要在没有人工确认的情况下把 AI 开到全自动模式。**

**漏洞上报渠道**：<ntars@qq.com>（主题带 `[TapMC Security]`）。

安全政策见 [SECURITY.md](./SECURITY.md)。

---

## 十四、兼容性说明

| 维度 | 支持范围 | 验证状态 |
|---|---|---|
| Windows | 10 / 11（x64） | Rust / CLI 与 Flutter 工程已落地；安装包待签名验收 |
| macOS | 13+（Apple Silicon / Intel） | Rust / CLI 与 Flutter 工程已落地；本机 `xcode-select` 指向 CommandLineTools，`build macos` 待 Xcode |
| Linux | glibc 2.31+（x64 / arm64） | Rust / CLI 与 Flutter 工程已落地；桌面运行期待目标环境验收 |
| Android | 8.0+（arm64-v8a） | Flutter 工程在仓库内；JVM / GL4ES / EGL / 输入注入待 NDK 与真机验证，限 1.16.5 及以下 |
| iOS | 16+ | Flutter 工程在仓库内；遥控端到端待目标环境验证 |
| Web | Chrome 100+ / Safari 16+ | `flutter build web --release` 已通过；遥控端到端待验证 |
| HarmonyOS | 4.0+ | `dist` 产物入口已有；设备验证待人工 |
| Java | 8 / 11 / 17 / 21 | Temurin 21 已实测下载并执行 `java -version` |
| Minecraft | 1.7.10 – 1.20.x（桌面）· ≤1.16.5（Android） | 1.20.1 原版 / Fabric / Quilt / Forge / NeoForge / Legacy Fabric / OptiFine 引导、1.12.2 Forge / LiteLoader 已实测 |

**明确不支持**：Windows 32 位、Android x86、Minecraft 基岩版、1.17+ 的 Android 原生渲染。

---

## 十五、已知问题与限制

**已知问题**

| 问题描述 | 影响范围 | 临时规避方案 | 跟踪链接 |
|---|---|---|---|
| `xcode-select` 指向 CommandLineTools | macOS / iOS 构建 | 安装并首次启动 Xcode，或设置 `DEVELOPER_DIR` | [TODO.md](./TODO.md) |
| M2-08 CurseForge 带 Key 路径未实测 | CurseForge 模组源 | 使用 Modrinth 或先按无 Key 路径获取申请指引 | [TODO.md](./TODO.md) |
| M4 移动端 JVM / GL4ES / EGL / 输入注入待 NDK 与真机验证 | Android 真启动 | 暂以桌面端为验收主路径 | [PROGRESS.md](./PROGRESS.md) |
| M5 写数据包 / 脚本 / 完整模组 / 接管 / 陪玩待目标环境验证 | AI 高阶能力 | 使用已落地的脱敏、权限、日志切片与本地崩溃规则 | [PROGRESS.md](./PROGRESS.md) |
| M7 签名 / 发布 / 性能基线待人工与证书 | 正式分发 | 使用 `cargo xtask dist` 产物做本地验收 | [TODO.md](./TODO.md) |

**当前限制**：`0.0.1` 已完成桌面核心闭环与 Flutter 七区界面；移动真启动、AI 高阶工具、遥控端到端与签名发布仍需目标环境或人工验收。

---

## 十六、更新日志

版本变更遵循语义化版本与 Keep a Changelog 结构。当前 `0.0.1`。

完整记录见 [PROGRESS.md](./PROGRESS.md)（逐卡台账）与 [`ERRORS.md`](./ERRORS.md)（缺陷记录）。

---

## 十七、后续路线图

> 下列内容为计划项，非交付承诺；实际范围与时间以发布记录为准。

| 计划项 | 状态 | 目标版本 |
|---|---|---|
| M0 定基：仓库归零，门禁成立 | 已完成 | `0.0.1` |
| M1 核心域：能起一个原版实例 | 已完成 | `0.0.1` |
| M2 下载与模组：加载器、模组依赖与源 | 基本完成；CurseForge 带 Key 待人工 | `0.0.2` |
| M3 Flutter 七区界面、账户、设置、AI FFI | 已完成 | `0.0.3` |
| M4 移动端底层与触控交互 | UI / FFI 已落地；NDK 与真机项待验 | `0.0.4` |
| M5 AI 六项能力 | 脱敏 / 权限 / 崩溃规则已落地；工具与陪玩待环境 | `0.0.5` |
| M6 遥控协议与三端 | 协议与配对码已落地；端到端待环境 | `0.0.6` |
| M7 发布运营 | `dist` / 更新 / 崩溃包已落地；签名 / 发布 / 性能基线待人工 | `0.0.7` |

---

## 十八、参与贡献

- 开发环境搭建：见 [第六章](#六安装)
- 分支模型：基于 `main` 切 `feat/<scope>`、`fix/<scope>`，主干只走 PR
- 提交规范：Conventional Commits（`feat:` / `fix:` / `docs:` / `refactor:` / `test:`）
- PR 要求：变更单一、`cargo test` 与 `flutter test` 全绿、`cargo clippy` 0 warning
- 行为准则：见 [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)
- Issue 模板：见 [.github/ISSUE_TEMPLATE/](./.github/ISSUE_TEMPLATE/)

**开发手册**：`/Users/ntars/Temp/开发手册/TapMC-开发手册.md`（唯一真源，仓库内不留副本）

---

## 十九、版权与许可

Copyright © 2026 星玖工作室 Ntarstudio. Licensed under Apache-2.0 OR MIT.

本项目采用 **Apache-2.0 / MIT 双许可**，全文见 [LICENSE](./LICENSE) 与 [LICENSE-MIT](./LICENSE-MIT)，分层说明见 [LICENSING.md](./LICENSING.md)。

---

## 二十、NOTICE 合规声明

本项目使用第三方 Rust crate 与 Flutter 包，其许可证与版权信息摘要见 [NOTICE](./NOTICE)。本章不替代 NOTICE 文件。

**Minecraft 相关**：本项目与 Mojang Studios、Microsoft 无隶属、赞助或背书关系。《我的世界》为其商标。使用本项目下载的游戏文件仍受 Mojang EULA 约束。

---

<sub>星玖工作室 Ntarstudio · ©2026 Ntarstudio. Licensed under Apache-2.0 OR MIT.</sub>

---

## 相关文件

- 进度：[`PROGRESS.md`](./PROGRESS.md) · 待办：[`TODO.md`](./TODO.md)
- 错误与更正留痕：[`ERRORS.md`](./ERRORS.md)
- 安全策略（下载校验、路径穿越、凭据处理等七类高风险项）：[`SECURITY.md`](./SECURITY.md)
- 行为准则：[`CODE_OF_CONDUCT.md`](./CODE_OF_CONDUCT.md)
- 许可分层路由：[`LICENSING.md`](./LICENSING.md) · 第三方组件与商标声明：[`NOTICE`](./NOTICE)
- English version: [`README_EN.md`](./README_EN.md)

# 第三方组件与商标声明

TapMC — 七端可用的《我的世界》Java 版启动器

Copyright © 2026 Ntarstudio（星玖工作室）

本文件按开源合规惯例，披露本项目使用的第三方组件、素材与数据来源。

---

## 一、当前实现形态

| 项 | 状态 |
|---|---|
| 语言 | Rust 2021（`crates/` **10567 行**）+ Dart / Flutter 3.24+（`app/`） |
| 架构 | Rust 核心（下载 / 解压 / 进程）+ Flutter 六端骨架 |
| 单元测试 | **106 个** `#[test]` |
| 阶段 | `0.0.1`，M1 基本完成 |
| 门禁 | `cargo run -q -p tapmc-xtask -- gate` → ALL PASS |

---

## 二、第三方运行时依赖

### 2.1 Rust crates

全部在 `Cargo.toml` / 各 crate 的 `Cargo.toml` 中声明，通过 crates.io 获取，不 vendored 进仓库。完整传递依赖树见 [`Cargo.lock`](./Cargo.lock)。

主要直接依赖（其余见各 crate 清单）：

| Crate | 许可证 | 用途 |
|---|---|---|
| `tokio` | MIT | 异步运行时 |
| `reqwest` | Apache-2.0 OR MIT | HTTP 下载 |
| `serde` / `serde_json` | Apache-2.0 OR MIT | 清单与配置序列化 |
| `sha1` / `sha2` | Apache-2.0 OR MIT | 文件完整性校验 |
| `zip` | MIT | 解压原生库与资源包 |
| `anyhow` / `thiserror` | Apache-2.0 OR MIT | 错误处理 |
| `tracing` / `tracing-subscriber` | MIT | 日志 |

**全部为宽松许可（Apache-2.0 / MIT / BSD 系），与本项目的 MIT 许可兼容。**

### 2.2 Flutter / Dart 包

见 `app/pubspec.yaml`。均为宽松许可（BSD-3-Clause / MIT / Apache-2.0）。

### 2.3 系统组件（不随本项目分发）

| 组件 | 提供方 | 说明 |
|---|---|---|
| Java 运行时 | Eclipse Adoptium（Temurin） | 由 `tapmc-java` 在用户机器上下载安装，**不随本项目分发** |
| OpenGL / 图形驱动 | 系统或 GPU 厂商 | 游戏运行所需 |

---

## 三、游戏内容与商标声明（重要）

**本项目是一个启动器，不是游戏本体，也不分发任何游戏文件。**

| 项 | 声明 |
|---|---|
| 游戏本体 | 《我的世界》（Minecraft）为 Mojang Studios / Microsoft Corporation 的产品。**本项目不包含、不分发任何游戏本体文件** |
| 游戏资源 | 游戏 jar、资源包、音效等全部由启动器在用户机器上**从 Mojang 官方或用户指定镜像下载**，不内嵌、不预置、不随仓库分发 |
| Java 运行时 | Adoptium Temurin，按其自身许可分发，本项目只提供下载逻辑 |
| 商标 | `Minecraft`、`Mojang`、`Microsoft` 为各自所有者的商标。本项目为**非官方第三方启动器**，与 Mojang Studios 及 Microsoft Corporation **无隶属、赞助或背书关系** |
| 名称使用 | 项目名使用 `MC` 缩写作描述性引用，不使用 Mojang 的官方 Logo、图标或视觉素材 |

**若你是 Mojang 或 Microsoft 的代表并对本项目有异议，请通过 [`SECURITY.md`](./SECURITY.md) 中的私有渠道联系，本项目会配合处理。**

### 3.1 用户自备内容

| 内容 | 来源 |
|---|---|
| 正版账号 | 用户自行购买；本项目不提供账号，不做账号交易 |
| 离线模式 | 仅用于用户自己的单机测试，不作为绕过正版验证的手段 |
| 模组 | 用户自行下载或从 CurseForge / Modrinth 获取，本项目只负责放入 `mods/` 目录 |

---

## 四、数据来源

| 数据 | 来源 | 说明 |
|---|---|---|
| 版本清单（`version_manifest.json`） | Mojang 官方 API | 公开接口，实时拉取 |
| 版本元数据（各版本 JSON） | Mojang 官方 API | 公开接口 |
| 资源索引与对象 | Mojang 官方 CDN | 公开接口 |
| BMCLAPI 镜像 | BMCLAPI 项目 | 降级回退镜像，公开接口 |
| Java 运行时 | Adoptium API | 公开接口 |

**本项目不缓存、不镜像、不再分发上述数据**；所有内容在用户机器上实时下载，仅做本地缓存以支持断网使用。

---

## 五、素材来源

| 素材 | 来源 | 许可 |
|---|---|---|
| 项目图标（若有） | 本项目自制 | 随本项目 MIT |
| 界面图标 | Flutter Material Icons（BSD-3-Clause）或自制 | 各自许可 |
| 字体 | 系统默认，不内嵌字体文件 | 归属系统 |
| 基岩 UI 层（`shared/bedrock_ui/`） | 键位映射表为自制 JSON 数据；若后续引入第三方图标/字体素材，**逐项在本表登记来源与许可** | 自制随 MIT；第三方各自许可 |

**本项目不含任何 Mojang 官方素材。** 基岩 UI 层是「基岩版观感」的界面覆盖层（HUD 布局、键位表），游戏本体与存档仍是 Java 版；素材一律自制或宽松许可来源，不复制 Mojang 官方文件。

---

## 七、免责声明

本软件按「现状」提供，不附带任何明示或暗示的担保。

**使用本软件即表示你理解并接受**：

1. 本项目**不是官方启动器**，不受 Mojang Studios 或 Microsoft Corporation 支持；
2. 使用非官方启动器可能违反游戏的最终用户许可协议（EULA），**该风险由使用者自行承担**；
3. 本项目不提供、不分发游戏本体，使用者必须自行拥有合法的游戏副本；
4. 本项目不对因使用本软件导致的账号封禁、数据丢失或任何其他损害承担责任。

作者与贡献者不对任何直接、间接、偶然、特殊或后果性损害承担责任。

---

## 八、修改声明

若你修改本项目的源代码并再分发：

1. 必须在修改处注明修改内容与日期；
2. 必须保留 [`LICENSE`](./LICENSE) 与 [`THIRD-PARTY.md`](./THIRD-PARTY.md)；
3. 不得暗示原作者为你的衍生作品背书；
4. **不得移除或弱化第三节的游戏内容与商标声明**；
5. 若引入新的第三方依赖，必须在本文件对应章节登记。

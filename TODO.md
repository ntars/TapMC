# TODO — TapMC 待决

> 只写**待决**（需要人拍板、或阻塞在外部条件上的）。已完成项进 `PROGRESS.md`，不在这里。
> 格式：`- [ ] 事项 —— 为什么卡住 / 需要谁`

## 需要人工决策

- [ ] **Xcode 首次启动（阻塞 T-M0-05 的 macOS 构建验收）** —— `/Applications/Xcode.app` 已存在，但 `xcode-select -p` 指向 `/Library/Developer/CommandLineTools`，`flutter build macos` 报 `Xcode not installed`。需要人工执行（要 sudo 密码，模型无法代跑）：

  ```bash
  sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
  sudo xcodebuild -runFirstLaunch
  cd /Users/ntars/Documents/Github/TapMC/app && flutter build macos --debug
  ```

  替代证据已取得：`flutter analyze` 0 issues、`flutter test` 2 passed、`flutter build web --release` 成功（产物 `app/build/web`）。macOS/iOS 产物在 Xcode 就绪前一律标“待目标环境验证”。

- [ ] **旧 release 清理（tag 已确认 0 个）** —— `git ls-remote --tags origin | wc -l` = 0，无需删 tag。release 需登录后确认：`gh auth login` 然后 `gh release list -R ntars/TapMC`，列出的旧 release 需人工确认可删（不可逆、对外可见），确认后 `gh release delete <tag> -R ntars/TapMC -y`。
- [ ] **许可证最终确认** —— 现放 Apache-2.0 + MIT 双许可（`LICENSE` / `LICENSE-MIT` / `LICENSING.md`）。§9.6 附表把 `docs/`、README、手册列为 MIT，其余 Apache-2.0；若打算整体改单许可，现在改成本最低。

## 待外部条件

- [ ] **CurseForge 有 Key 实测** —— 缺 Key 路径已实测（`mods search --from curseforge` 退出 1 并给出申请指引，见 `ERRORS.md` 无对应条目、PROGRESS M2 证据表）；带 Key 的搜索/安装需要一份有效 `TAPMC_CURSEFORGE_KEY`（个人申请，不可入库）。有 Key 后跑：`TAPMC_CURSEFORGE_KEY=... tapmc-cli mods search --from curseforge jei --instance fabric-1.20.1`。
- [ ] **OptiFine 1.20.1 真机启动** —— 1.12.2 的引导+扫描链路已通，启动卡在 OptiFine 自身对 macOS AppKit 的实现（`ERRORS.md` E-015）。若要验证「OptiFine 客户端能进主菜单」，用 1.20.1（LWJGL 3）或非 macOS 机器重跑。

- [ ] **M1 e2e 需真实 Minecraft 账号** —— §0.4 判据含“微软 OAuth 登录成功”，需要人工在目标机上完成一次交互式授权（客户端 ID 走公共 client id 或自建 Azure 应用）。
- [ ] **Android 真机验证** —— M4 判据要求“真机挖放走”，需要一台 arm64 设备与 USB 调试。
- [ ] **iOS / 鸿蒙产物** —— 分别需要 macOS 签名证书与 DevEco Studio；M7 前确认是否降级为“可构建未签名”。

## 技术待决（本阶段不阻塞）

- [ ] **M3 开服台需要从零写 `tapmc-server`（现为 3 行空壳）** —— T-M3-07…13（创建向导、指标、控制台、玩家管理、世界文件、插件、定时任务）全部依赖它。写之前要定一件事：RCON 走自研协议客户端（约 200 行，可控）还是引 `rcon` crate。倾向自研——协议简单到只有一个长度前缀包格式，且能复用 `tapmc-http` 的连接池语义。

- [ ] **`rust_builder` 包不存在** —— 手册 T-M0-05 写着 `flutter pub add rust_builder --dev`，但 pub.dev 无此包（`Because tapmc depends on rust_builder any which doesn't exist`）。`flutter_rust_bridge` v2 的 Flutter 侧只需 dart 包 + 生成的 bindings，Rust 侧由 cdylib 直接链接，不需要 `rust_builder`。M1 接桥时用 `flutter_rust_bridge_codegen generate` 验证；若确需构建钩子，改为 `cargokit`（`flutter_rust_bridge` 官方模板所用）。


- [ ] `tapmc-xtask dist` 目前返回 `Err("M7 才实现")`——七端产物打包在 M7 落地。

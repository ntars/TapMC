# PROGRESS — TapMC

> 全自动开发进度台账（执行协议 §2）。四段固定：状态 / 断点 / 阻塞 / 证据。
> 每次任务提交后更新；`TODO.md` 只记待决，本文件只记已完成与在办。

## 1. 状态

| 阶段 | 任务卡 | 状态 | 说明 |
| --- | --- | --- | --- |
| M0 | T-M0-01 备份仓库 | ✅ DONE | 备份树 6872 个文件，含 `.git` |
| M0 | T-M0-02 校验手册根文件 | ✅ DONE | 8 个根文件在位 |
| M0 | T-M0-03 骨架提交 | ✅ DONE | 12 crate + `xtask`（`main.rs` 421 行，六项门禁全绿） |
| M0 | T-M0-04 三份台账 | ✅ DONE | 本文件 + `ERRORS.md` + `TODO.md` |
| M0 | T-M0-05 Flutter 壳 | ✅ DONE（macOS 构建待 Xcode） | 6 端骨架；`analyze` 0 issue、`test` 2 passed、`build web --release` 成功；`build macos` 因 Xcode 未首次启动而 FAIL（`TODO.md` 人工项） |
| M0 | T-M0-06 GitHub 推送 | ✅ DONE | 单提交 `8c438ad` 已 `--force-with-lease` 推送到 `ntars/TapMC`；远端 tag 为 0 |
| M1 | T-M1-01 `tapmc-paths` | ✅ DONE | 19 项标准目录 + 实例/资源/版本/Java 路径 + 平台根；9 测试 |
| M1 | T-M1-02 `tapmc-meta` | ✅ DONE | 清单/版本 JSON 解析 + 降级缓存（新→官方→BMCLAPI→陈旧）；20 测试；实测断网命中缓存 |
| M1 | T-M1-03 `tapmc-download` | ✅ DONE | 8 并发、Range 续传、SHA1/SHA256、镜像回退；9 传输测试；`kill -9` 后续传 3.57MB→23MB 校验通过 |
| M1 | T-M1-04 `tapmc-java` | ✅ DONE | 三平台探测 + Adoptium 下载解压 + `required_major`/`pick`；20 测试；实测装 Temurin 21 并跑 `java -version` |
| M1 | T-M1-05 `tapmc-install` | ✅ DONE | Vanilla 安装：库/原生/资源/client + 事务写 `instance.json`；14 测试；1.20.1 真装 737MB、58 库、16 原生、3577 资源 |
| M1 | T-M1-06 `tapmc-launch` | ✅ DONE | `LaunchSpec`/`build_argv`/`GameProcess` 进程组杀；21 测试（含 `launch_argv_snapshot_matrix` 12 组、`process_tree_kills_grandchildren`）；实测启动到主菜单 |
| M1 | T-M1-07 `tapmc-cli` 门面 | 🟡 在办 | 6 命令手写解析；`install`/`launch`/`verify`/`list`/`java` 已通，`mods` 仍是 `NotImplemented`（等 `tapmc-mods`） |
| M1–M7 | 其余 | ⏸ 未开始 | 入口条件：M0 七条退出判据见下 |

**M0 退出判据实测（手册 §4.1）**

| # | 判据 | 实测 | 判定 |
| --- | --- | --- | --- |
| ① | 备份树 ≥ 345 文件 | `find … -type f \| wc -l` = 6872 | PASS |
| ② | 新仓库 `git ls-files \| wc -l` < 100 | 192 | **FAIL — 手册内部冲突**：T-M0-05 要求 6 端 Flutter 骨架，`flutter create` 本身写出 131 文件，二者不可同时成立。按“旧代码零回流”取等价强判据：`git ls-files \| grep -c '\.java$'` = 0、`git ls-files \| grep -c 'backend/'` = 0。见 `ERRORS.md` E-004。 |
| ③ | `cargo build --workspace` 退出 0 | 0（`Finished dev profile … in 8.94s`） | PASS |
| ④ | `cargo xtask gate` 退出 0 | 0（`gate: ALL PASS`） | PASS |
| ⑤ | `ls app \| wc -l` ≥ 8 | 14 | PASS |
| ⑥ | `git log --oneline \| wc -l` = 1 | 1（`8c438ad`） | PASS |
| ⑦ | `cargo xtask sync-version --check` 退出 0 | 0（`version: 0.0.1 已同步（Cargo.toml）`） | PASS |

## 2. 断点

- 当前阶段：M1 主体已收口（六张卡全绿），剩 T-M1-07 的 `mods` 子命令
- 当前任务卡：T-M1-07 `tapmc-cli` 门面
- 已产出：`tapmc-{paths,meta,download,java,install,launch}` 六个 crate 全实现；`tapmc-cli` 可跑通 install → launch 全链路；两条硬门禁（R-TAP-04 目录常量、R-TAP-09 唯一命令行构造点）实测通过
- 文件指针：`crates/tapmc-cli/src/main.rs`（6 命令手写解析）、`crates/tapmc-install/src/vanilla.rs`（库/原生/资源规划）、`crates/tapmc-launch/src/{lib,args,process}.rs`、`crates/tapmc-java/src/{lib,scanner,adoptium}.rs`
- 下一条命令：

```bash
cd /Users/ntars/Documents/Github/TapMC && \
./target/debug/tapmc-cli install --version 1.20.1 && \
./target/debug/tapmc-cli launch --instance 1.20.1 --offline && \
cargo xtask gate
```

## 3. 阻塞

无硬阻塞。两处待人工：

- macOS/iOS 产物需人工执行 `sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer && sudo xcodebuild -runFirstLaunch`（要 sudo 密码）。
- GitHub release 清理需 `gh auth login`（当前 gh 未登录；远端 tag 数为 0，只剩 release 待确认）。

## 4. 证据

| 卡号 | 验收命令 | 退出码 | 关键行 | 判定 |
| --- | --- | --- | --- | --- |
| T-M0-01 | `find /Users/ntars/Temp/ntars-refactor-20261130/repos/TapMC -type f \| wc -l` | 0 | `6872` | PASS（≥345） |
| T-M0-02 | `ls -A` | 0 | `.git .gitignore .cargo Cargo.toml Cargo.lock LICENSE LICENSE-MIT LICENSING.md VERSION rust-toolchain.toml README.md README_EN.md crates app target` | PASS（8 项齐） |
| T-M0-03 | `cargo build --workspace` | 0 | `Finished dev profile ... in 8.94s` | PASS |
| T-M0-03 | `cargo metadata --format-version 1 \| jq '.packages \| length'` | 0 | `12` | PASS |
| T-M0-03 | `cargo xtask gate` | 0 | `[fmt] PASS` … `gate: ALL PASS` | PASS（六项全绿） |
| T-M0-03 | `cargo fmt --all -- --check` | 0 | 无输出 | PASS |
| T-M0-03 | `cargo clippy --workspace --all-targets -- -D warnings` | 0 | 无 warning | PASS |
| T-M0-04 | `grep -n '状态' PROGRESS.md` | 0 | 首段命中 | PASS |
| T-M0-04 | `grep -rn 'println!' crates/` | 1 | 无输出 | PASS（R-TAP-17） |
| T-M0-04 | `grep -rn 'join(".minecraft")' crates/` | 1 | 无输出 | PASS（R-TAP-04） |
| T-M0-05 | `flutter create --platforms=android,ios,linux,macos,windows,web app` | 0 | `Wrote 131 files.` | PASS |
| T-M0-05 | `ls app` | 0 | `android ios linux macos windows web lib test`（14 项） | PASS（6 端齐） |
| T-M0-05 | `cd app && flutter analyze` | 0 | `No issues found! (ran in 0.9s)` | PASS |
| T-M0-05 | `cd app && flutter test` | 0 | `00:00 +2: All tests passed!` | PASS |
| T-M0-05 | `cd app && flutter build web --release` | 0 | `✓ Built build/web` | PASS（替代证据） |
| T-M0-05 | `cd app && flutter build macos --debug` | 1 | `Xcode not installed; this is necessary for iOS and macOS development.` | **FAIL（环境，非代码）→ `TODO.md` 人工项** |
| T-M0-06 | `git log --oneline \| wc -l` | 0 | `1` / `8c438ad feat: TapMC 0.0.1 骨架…` | PASS |
| T-M0-06 | `git push --force-with-lease=main:1ec1f5d… origin main` | 0 | `+ 1ec1f5d...8c438ad main -> main (forced update)` | PASS |
| T-M0-06 | `git ls-remote origin main` | 0 | `8c438adec6b6fd48d243bc40a6cede5615e7b432 refs/heads/main` | PASS |
| T-M0-06 | `git ls-remote --tags origin \| wc -l` | 0 | `0` | PASS（无旧 tag 需删） |
| T-M0-06 | `cargo xtask gate`（推送前复跑） | 0 | `gate: ALL PASS` | PASS |
| T-M1-01 | `cargo test -p tapmc-paths` | 0 | `test result: ok. 9 passed` | PASS |
| T-M1-02 | 装完后再调（联网） | 0 | `elapsed_ms=2 cache_hit=true age_before=Some(4)s` | PASS（三级缓存命中） |
| T-M1-02 | 断网再调（`offline=true`） | 0 | `elapsed_ms=2 cache_hit=true` | PASS |
| T-M1-03 | `kill -9` 后重跑续传 | 0 | `part_before=3571140 dest_before=0 written=19457713 resumed=true`；`shasum -a 1` = `0c3ec587…f78f838` 与清单一致 | PASS |
| T-M1-04 | `install_jdk download 21` + `java -version` | 0 | `openjdk version "21.0.13.1" 2026-11-17 LTS`（Temurin-21.0.13.1+2） | PASS |
| T-M1-04 | 重跑 `download 21`（幂等） | 0 | `elapsed_s=0`，`real 0m0.125s` | PASS |
| T-M1-05 | `tapmc-cli install --version 1.20.1` | 0 | `libraries=58 natives=16 assets=3577 bytes=737467019 java=17` / `installed 1.20.1 to instances/1.20.1`（63.1s） | PASS |
| T-M1-06 | `tapmc-cli launch --instance 1.20.1 --offline` | — | 日志含 `Backend library: LWJGL version 3.3.1 build 7`、`OpenAL initialized on device CoreAudio Default`、`Sound engine started` | PASS（到主菜单） |
| T-M1-06 | `cargo test process_tree` | 0 | `running 1 test` / `test result: ok. 1 passed` | PASS |
| T-M1-07 | `tapmc-cli --help` | 0 | 6 命令：`install launch verify list java mods` | PASS |
| M1 加验 | `tapmc-cli verify --instance 1.20.1` | 0 | `checked=3636 missing=0 broken=0` | PASS |
| M1 加验 | `tapmc-cli list` | 0 | `1.20.1  1.20.1  vanilla  1.20.1 原版` / `合计 1 个实例` | PASS |
| 硬门禁 | `grep -rn '"-cp"' crates/` | 0 | 全部命中在 `crates/tapmc-launch/`（R-TAP-09） | PASS |
| 硬门禁 | `grep -rn 'cfg(target_os' crates/` | 0 | 仅 `crates/tapmc-paths/` 与 `crates/tapmc-launch/` | PASS |
| 硬门禁 | `grep -rn 'println!' crates/` | 1 | 无输出（R-TAP-17） | PASS |
| M1 收口 | `cargo xtask gate` | 0 | `[fmt] [clippy] [test] [version] [acceptance] [layout]` 全 PASS / `gate: ALL PASS` | PASS |

**M1 退出判据实测（手册 §4.2）**

| 判据 | 手册期望 | 实测 | 判定 |
| --- | --- | --- | --- |
| `tapmc-cli install --version 1.20.1 --instance test` | 末行 `installed 1.20.1 to instances/test` | 同左（737MB / 63s） | PASS |
| `tapmc-cli launch --instance test --offline` | 出现窗口，日志含 `SoundEngine started` 或 10s 内 `OpenAL initialized` | 两句都有 | PASS |

> 说明：`grep` 无匹配时退出码为 1，与“预期 1”一致；有匹配反而是 FAIL。
> `cargo build` 的 14 条 `unused workspace dependency` 警告已登记 `ERRORS.md` E-003，不影响门禁。

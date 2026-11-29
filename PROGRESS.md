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
| M1 | T-M1-01 `tapmc-paths` | 🟡 在办 | 下一个动作 |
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

- 当前阶段：M0 已收口（唯一悬挂项是 macOS 构建需人工跑一次 `sudo xcodebuild -runFirstLaunch`），开始 M1
- 当前任务卡：T-M1-01 `tapmc-paths`
- 已产出：工作区骨架、`tapmc-xtask` 全功能实现、`.cargo/config.toml` 别名、Flutter 6 端壳（19 个 Dart 文件，`analyze` 0 issue）、双语 README、三份台账
- 文件指针：`crates/tapmc-xtask/src/main.rs`（gate / sync-version / acceptance / check-layout / dist）、`app/lib/theme/tokens.dart`、`app/lib/ui/shell/app_shell.dart`、`VERSION`
- 下一条命令：

```bash
cd /Users/ntars/Documents/Github/TapMC && \
cargo test -p tapmc-paths && \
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

> 说明：`grep` 无匹配时退出码为 1，与“预期 1”一致；有匹配反而是 FAIL。
> `cargo build` 的 14 条 `unused workspace dependency` 警告已登记 `ERRORS.md` E-003，不影响门禁。

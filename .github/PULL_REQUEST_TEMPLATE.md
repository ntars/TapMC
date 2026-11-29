## 这个 PR 做了什么

<!-- 一句话说明改动目的。 -->

## 关联 Issue

<!-- 例：Closes #12 -->

## 改动类型

- [ ] 缺陷修复
- [ ] 新功能
- [ ] 重构（无行为变化）
- [ ] 文档
- [ ] 构建 / CI

## 自查清单

- [ ] `cargo run -q -p tapmc-xtask -- gate` 通过
- [ ] 新增或修改的逻辑有对应单元测试
- [ ] `cargo fmt --check` 与 `cargo clippy` 无新增警告
- [ ] 若改动 Flutter 侧：`flutter analyze` 无 issue、`flutter test` 通过
- [ ] 未引入 copyleft 依赖（GPL / LGPL / AGPL / MPL）
- [ ] 若引入新依赖，已登记到 `NOTICE` 第二节
- [ ] 未提交账号令牌、个人路径、日志文件或下载缓存
- [ ] 未新增对游戏本体或 Mojang 素材的分发

## 平台验证

TapMC 目标是七端。请勾选你实际验证过的平台：

- [ ] Windows
- [ ] macOS
- [ ] Linux
- [ ] Android
- [ ] iOS
- [ ] Web
- [ ] HarmonyOS
- [ ] 仅编译通过，未实机验证

## 测试说明

<!-- 说明如何验证本次改动，或贴出关键测试输出。 -->

# M2 模组解析体检（T-M2-06）

判据：100 个真实模组 jar 的 `mods.toml` / `fabric.mod.json` / `quilt.mod.json` /
`mcmod.info` 解析成功率 ≥ 95%。

## 语料

`python3 scripts/fetch-mod-corpus.py /tmp/tapmc-corpus-100`

跨三套元数据格式与四个游戏版本，按 Modrinth 下载量榜取项目、每个项目取第一个匹配文件：

| 加载器 | MC 版本 | 页 |
| --- | --- | --- |
| fabric | 1.20.1 | 0 / 50 |
| forge | 1.20.1 | 0 / 50 |
| neoforge | 1.20.4 | 0 |
| fabric | 1.21.1 | 0 |
| forge | 1.19.2 | 0 |

服务端插件（`bukkit` / `paper` / `spigot` / `velocity` / `bungee` / `purpur` / `folia`）按文件名过滤掉：它们没有客户端元数据。

## 结果

```bash
./target/debug/tapmc-cli mods parse --dir /tmp/tapmc-corpus-100 > docs/m2-mod-parse-report.txt
# attempted=125 ok=124 failed=1 success_rate=99.2%
```

逐项结果见 [m2-mod-parse-report.txt](m2-mod-parse-report.txt)。

唯一失败样本 `Essential_1-5-2_forge_1-20-1.jar`：外壳 jar，只带 `META-INF/MANIFEST.MF` 与嵌套 jar，没有任何模组元数据。这类 jar 不该被当成「解析器缺陷」计入——它本来就不可解析，正确的反应是拒绝装进 `mods/`。

## 语料里的元数据分布（`unzip -l` 实测，顶层条目）

| 顶层含哪些元数据 | jar 数 |
| --- | --- |
| 只有 `fabric.mod.json` | 90 |
| 只有 `META-INF/mods.toml` | 24 |
| `fabric.mod.json` + `mods.toml` 并存 | 7 |
| 只有 `quilt.mod.json` | 1 |
| 三者并存 | 1 |
| 顶层都没有 | 2 |

顶层都没有的两个：
- `kotlinforforge-4.12.0-all.jar` —— 元数据在 JarJar 嵌套 jar 里，`nested=true` 正常解析；
- `Essential_1-5-2_forge_1-20-1.jar` —— 外壳里只有 `gg/essential/container/` 与一个 marker 文件，任何加载器都不会把它当模组读。

没有 `mcmod.info` 样本：语料里最老的版本是 1.19.2，而 `mcmod.info` 是 1.12 及以前。这条分支由单测覆盖（`crates/tapmc-mods/src/mcmod_info.rs`），不在真实语料里。

## 为什么不用 fabric 单一版本

只测 1.20.1/fabric 会让四条分支里的三条变死代码；跨版本还会带出「同一个 jar 两套元数据并存」（7+1 个）这种真实形态——挑哪套、id 以哪个为准，只有真语料会问这个问题。

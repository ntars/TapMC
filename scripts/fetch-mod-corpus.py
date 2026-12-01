#!/usr/bin/env python3
"""抓一批真实模组 jar，用来体检 `mods parse` 的解析成功率（T-M2-06）。

用法：`python3 scripts/fetch-mod-corpus.py /tmp/tapmc-corpus`

做法：按「加载器 × MC 版本」在 Modrinth 的下载量榜上翻页取项目，每个项目取
第一个能匹配该加载器/版本的 jar。刻意跨 1.19.2 / 1.20.1 / 1.20.4 / 1.21.1 与
fabric / forge / neoforge 三套元数据格式——只测单一版本会把代码里的兼容分支
测成死代码。服务端插件（bukkit/paper/…）按文件名过滤掉：它们没有客户端元数据，
混进来只会把成功率算低。
"""

import json
import os
import subprocess
import sys
import urllib.parse

BAD = ("bukkit", "paper", "spigot", "velocity", "bungee", "purpur", "folia")
PLAN = [
    ("fabric", "1.20.1", 0),
    ("fabric", "1.20.1", 50),
    ("forge", "1.20.1", 0),
    ("forge", "1.20.1", 50),
    ("neoforge", "1.20.4", 0),
    ("fabric", "1.21.1", 0),
    ("forge", "1.19.2", 0),
]
TARGET = 110


def curl(url, out=None):
    cmd = ["curl", "-sSL", "--max-time", "120", "-A", "TapMC-dev/0.0.1 (local test)"]
    if out:
        cmd += ["-o", out]
    cmd.append(url)
    run = subprocess.run(cmd, capture_output=True)
    if run.returncode != 0:
        return None
    return run.stdout


def search(loader, mc, offset):
    facets = json.dumps(
        [[f"categories:{loader}"], [f"versions:{mc}"], ["project_type:mod"]]
    )
    query = urllib.parse.urlencode(
        {"facets": facets, "limit": 50, "offset": offset, "index": "downloads"}
    )
    raw = curl(f"https://api.modrinth.com/v2/search?{query}")
    if not raw:
        return []
    return json.loads(raw).get("hits", [])


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/tapmc-corpus"
    os.makedirs(out, exist_ok=True)
    seen = set(os.listdir(out))
    added = 0
    for loader, mc, offset in PLAN:
        for hit in search(loader, mc, offset):
            slug = hit["slug"]
            raw = curl(
                f"https://api.modrinth.com/v2/project/{slug}/version"
                f"?loaders=%5B%22{loader}%22%5D&game_versions=%5B%22{mc}%22%5D"
            )
            if not raw:
                continue
            try:
                versions = json.loads(raw)
            except ValueError:
                continue
            for version in versions:
                files = [
                    f
                    for f in version["files"]
                    if f["filename"].endswith(".jar")
                    and not any(b in f["filename"].lower() for b in BAD)
                ]
                if not files:
                    continue
                file = files[0]
                name = file["filename"]
                if name in seen:
                    continue
                dest = os.path.join(out, name)
                if curl(file["url"], dest) is None or os.path.getsize(dest) <= 1000:
                    if os.path.exists(dest):
                        os.remove(dest)
                    continue
                seen.add(name)
                added += 1
                print(f"[{loader}/{mc}] {added} {name}", flush=True)
                break
            if added >= TARGET:
                break
        if added >= TARGET:
            break
    print("ADDED", added)


if __name__ == "__main__":
    main()

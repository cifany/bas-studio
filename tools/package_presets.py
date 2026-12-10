#!/usr/bin/env python3
"""Create the standalone preset-module distribution ZIP."""
from __future__ import annotations

import json
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist" / "bas-workbench-presets-0.3.0.zip"
MODULES = ROOT / "modules"


def main() -> int:
    index = json.loads((MODULES / "index.json").read_text(encoding="utf-8"))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(OUT, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.writestr("modules/index.json", (MODULES / "index.json").read_bytes())
        z.writestr("modules/README.md", (MODULES / "README.md").read_bytes())
        z.writestr("modules/PRESETS.md", (MODULES / "PRESETS.md").read_bytes())
        for module_id in index["modules"]:
            if module_id == "fly-danmaku":
                continue
            src = MODULES / module_id
            manifest = json.loads((src / "module.json").read_text(encoding="utf-8"))
            z.write(src / "module.json", f"modules/{module_id}/module.json")
            z.write(src / manifest["executable"], f"modules/{module_id}/{manifest['executable']}")
        z.writestr(
            "INSTALL.txt",
            "BAS Workbench 预设模块分发包 0.3.0\n\n"
            "1. 解压到 BAS 工作台根目录（与 run.py、modules/ 同级）。\n"
            "2. 合并 modules/index.json，或直接用安装包 dist/bas-workbench_0.3.0_amd64.deb。\n"
            "3. 重新启动 bas-workbench；模块面板应显示 37 个模块。\n"
            "4. 选中一条弹幕，在对应预设卡片点击动作。\n\n"
            "共 36 个预设模块、1040 个命名预设（16 个经典模块 + 20 个主题包）；索引见 modules/PRESETS.md。\n",
        )
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Exercise every preset action over the real bas-module/1 JSON-lines protocol."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = ROOT / "modules"
SAMPLE = """def text title {
  content = "月色真美"
  fontSize = 6%
  x = 50%
  y = 55%
  anchorX = 0.5
  anchorY = 0.5
  color = 0xffe6a8
  duration = 4s
}
set title { alpha = 1 } 400ms
then set title {} 2000ms
"""


SAMPLE_LONG = """def text title {
  content = "月色真美风起云涌星河入梦天地无垠万象生辉"
  fontSize = 6%
  x = 50%
  y = 55%
  anchorX = 0.5
  anchorY = 0.5
  color = 0xffe6a8
  duration = 4s
}
set title { alpha = 1 } 400ms
then set title {} 2000ms
"""


def main() -> int:
    profile = os.environ.get("PRESET_PROFILE", "default")
    if profile == "stress":
        params = {"intensity": 2.0, "duration_ms": 8000.0, "stagger_ms": 400.0, "count": 24.0, "seed": 9999.0}
        report_name = "preset-stress.json"
    else:
        params = {"intensity": 1.0, "duration_ms": 1500.0, "stagger_ms": 60.0, "count": 6.0, "seed": 2026.0}
        report_name = "preset-check.json"
    index = json.loads((MODULES / "index.json").read_text(encoding="utf-8"))
    rows = []
    failures = []
    for module_id in index["modules"]:
        if module_id == "fly-danmaku":
            continue
        manifest = json.loads((MODULES / module_id / "module.json").read_text(encoding="utf-8"))
        executable = MODULES / module_id / manifest["executable"]
        actions = [a["id"] for a in manifest["panel"]["actions"]]
        payload = {
            "id": 1,
            "method": "invoke",
            "action": actions[0],
            "context": {
                "script": SAMPLE_LONG if profile == "stress" else SAMPLE,
                "selected": "title",
                "stage_w": 960.0,
                "stage_h": 540.0,
                "params": params,
            },
        }
        # describe first
        describe = subprocess.run(
            [str(executable)], input='{"id":0,"method":"describe"}\n', text=True,
            capture_output=True, timeout=5, check=False,
        )
        try:
            desc = json.loads(describe.stdout.strip().splitlines()[-1])
            if desc.get("module_id") != module_id or desc.get("protocol") != "bas-module/1":
                failures.append(f"{module_id}: bad describe {desc}")
        except Exception as error:
            failures.append(f"{module_id}: describe failed: {error}: {describe.stderr[:200]}")
        for action in actions:
            payload["action"] = action
            proc = subprocess.run(
                [str(executable)], input=json.dumps(payload, ensure_ascii=False) + "\n",
                text=True, capture_output=True, timeout=5, check=False,
            )
            try:
                response = json.loads(proc.stdout.strip().splitlines()[-1])
            except Exception as error:
                failures.append(f"{module_id}/{action}: invalid response: {error}: {proc.stdout[:200]}")
                continue
            if not response.get("ok") or not response.get("script"):
                failures.append(f"{module_id}/{action}: {response.get('error')}")
                continue
            script = response["script"]
            rows.append((module_id, action, response.get("status", ""), len(script.encode("utf-8")), script))
    report = {"profile": profile, "modules": len({r[0] for r in rows}), "actions": len(rows), "failures": failures, "rows": rows}
    (ROOT / "var").mkdir(exist_ok=True)
    (ROOT / "var" / report_name).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"profile": profile, "modules": report["modules"], "actions": report["actions"], "failures": failures[:10]}, ensure_ascii=False, indent=2))
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())

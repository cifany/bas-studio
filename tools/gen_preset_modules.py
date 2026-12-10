#!/usr/bin/env python3
"""Generate the preset module manifests and install the shared binary."""
from __future__ import annotations

import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = ROOT / "modules"
BINARY = MODULES / "preset-pack" / "target" / "release" / "bas-module-preset-pack"

FIELDS = [
    {"id": "intensity", "label": "强度", "kind": "number", "default": 1.0, "min": 0.2, "max": 2.0, "step": 0.05, "unit": "", "decimals": 2},
    {"id": "duration_ms", "label": "持续时间", "kind": "number", "default": 1500.0, "min": 300.0, "max": 8000.0, "step": 100.0, "unit": "ms", "decimals": 0},
    {"id": "stagger_ms", "label": "错峰", "kind": "number", "default": 60.0, "min": 0.0, "max": 400.0, "step": 10.0, "unit": "ms", "decimals": 0},
    {"id": "count", "label": "数量", "kind": "number", "default": 6.0, "min": 1.0, "max": 24.0, "step": 1.0, "unit": "", "decimals": 0},
    {"id": "seed", "label": "随机种子", "kind": "number", "default": 2026.0, "min": 0.0, "max": 9999.0, "step": 1.0, "unit": "", "decimals": 0},
]

CATALOG = [
    ("preset-enter", "入场动画", "逐字、滑入、弹入、旋转、螺旋、翻转与星光等入场方式；替换选中对象的动画链。",
     ["淡入", "左侧滑入", "右侧滑入", "顶部落入", "底部升起", "中心弹入", "旋转入场", "螺旋入场", "翻转入场", "闪烁入场", "逐字淡入", "逐字滑入", "逐字弹跳", "星光入场", "随机入场"]),
    ("preset-loop", "循环律动", "行波、呼吸、心跳、摇摆、旋转、漂浮、抖动与彩虹等循环强调。",
     ["正弦行波", "呼吸", "心跳", "摇摆", "旋转", "脉冲", "漂浮", "抖动", "彩虹", "波浪", "轨道", "翻转", "闪烁", "弹簧", "随机律动"]),
    ("preset-exit", "退场动画", "淡出、四向飞出、缩小、旋转、螺旋、闪烁、逐字散开与坠落等退场。",
     ["淡出", "左飞", "右飞", "上飞", "下飞", "缩小", "旋转", "螺旋", "闪烁", "逐字淡出", "逐字飞散", "破碎", "坠落", "升腾", "随机退场"]),
    ("preset-orbit", "环绕轨道", "圆周、椭圆、螺旋、8 字、利萨如、玫瑰与摆锤等环绕路径。",
     ["圆周", "椭圆", "螺旋", "8 字", "利萨如", "玫瑰", "摆锤", "双环", "卫星", "行星", "陀螺", "扩散环", "偏心", "斜轨道", "随机轨道"]),
    ("preset-flight", "飞行路径", "直线、之字、俯冲、抛物线、回旋、弹跳与漂移等飞行轨迹。",
     ["直线", "之字", "俯冲", "抛物线", "回旋", "螺旋", "弹跳", "漂移", "穿越", "上升", "下降", "圆周", "8 字", "曲线", "随机飞行"]),
    ("preset-trail", "拖尾残影", "彗尾、残影、蛇形、链条、幽灵、丝带与流光等拖尾组合。",
     ["彗尾", "残影", "蛇形", "链条", "幽灵", "丝带", "流光", "拖影", "双影", "三影", "星轨", "尾迹", "跟随", "残像", "随机拖尾"]),
    ("preset-spring", "弹性物理", "弹簧、阻尼、回弹、重力、弹跳、钟摆与惯性等物理感运动。",
     ["弹簧", "阻尼", "回弹", "重力", "弹跳", "摇摆", "钟摆", "弹性", "抖动", "脉冲", "波浪", "惯性", "悬浮", "落地", "随机弹性"]),
    ("preset-vertical", "竖排文字", "居中、左右对齐、逐字、波浪、旋转、弧形、双列、印章与诗句等竖排。",
     ["竖排居中", "竖排左对齐", "竖排右对齐", "竖排渐入", "竖排滑入", "竖排波浪", "竖排旋转", "竖排弧形", "竖排错落", "竖排双列", "竖排三列", "竖排印章", "竖排诗句", "竖排霓虹", "随机竖排"]),
    ("preset-arc", "弧形文字", "上弧、下弧、左右弧、半圆、整圆、波浪弧、拱桥与环形等弧形排版。",
     ["上弧", "下弧", "左弧", "右弧", "半圆", "整圆", "波浪弧", "彩虹弧", "拱桥", "环形", "扇形", "螺旋弧", "双弧", "立体弧", "随机弧"]),
    ("preset-scatter", "散点文字", "散点、聚拢、爆炸、星云、蜂群、雨点、花瓣与矩阵等散点排版。",
     ["散点", "聚拢", "爆炸", "星云", "蜂群", "雨点", "花瓣", "雪花", "萤火", "气泡", "光点", "碎片", "矩阵", "螺旋", "随机散点"]),
    ("preset-outline", "描边重影", "描边、双影、三影、彩虹影、偏移影、扩散影与霓虹描边等重影。",
     ["描边", "双影", "三影", "彩虹影", "偏移影", "扩散影", "旋转影", "渐变影", "霓虹描边", "金色描边", "水墨描边", "故障描边", "立体描边", "呼吸描边", "随机描边"]),
    ("preset-halo", "光环霓虹", "单环、双环、三环、脉冲、旋转、扩散、霓虹、星环与日冕等光环。",
     ["光环", "双环", "三环", "脉冲环", "旋转环", "扩散环", "霓虹环", "光晕", "星环", "月环", "彩虹环", "波纹环", "透镜", "日冕", "随机光环"]),
    ("preset-spark", "星火流萤", "星火、流星、萤火、火花、星尘、极光、光雨与烟花等粒子光效。",
     ["星火", "流星", "萤火", "火花", "星尘", "极光", "光雨", "星爆", "闪耀", "闪烁", "光点", "星云", "烟花", "银河", "随机星火"]),
    ("preset-particles", "粒子天气", "雪、雨、樱花、落叶、气泡、彩纸、灰烬、花粉与流星雨等场景粒子。",
     ["雪", "雨", "樱花", "落叶", "气泡", "彩纸", "灰烬", "花粉", "星光", "蒲公英", "萤火", "流星雨", "光尘", "泡泡", "随机粒子"]),
    ("preset-ripple", "波纹场景", "水波、双波、三波、扩散、脉冲、同心圆、雷达与漩涡等波纹。",
     ["水波", "双波", "三波", "扩散", "脉冲", "同心圆", "雷达", "声波", "地震", "光波", "彩虹波", "涟漪", "潮汐", "漩涡", "随机波纹"]),
    ("preset-transition", "转场组合", "交叉淡化、四向滑动、缩放、旋转、故障、闪白、分割与溶解等转场。",
     ["交叉淡化", "左滑", "右滑", "上滑", "下滑", "缩放", "旋转", "推拉", "故障", "闪白", "分割", "溶解", "翻页", "环绕", "随机转场"]),
]


def main() -> int:
    if not BINARY.is_file():
        raise SystemExit(f"missing release binary: {BINARY}")
    index = {"protocol": "bas-module/1", "modules": ["fly-danmaku"]}
    rows = []
    for module_id, name, description, labels in CATALOG:
        if len(labels) != 15:
            raise SystemExit(f"{module_id}: expected 15 labels, got {len(labels)}")
        target = MODULES / module_id
        (target / "target" / "release").mkdir(parents=True, exist_ok=True)
        shutil.copy2(BINARY, target / "target" / "release" / module_id)
        actions = []
        for n, label in enumerate(labels, 1):
            actions.append({
                "id": f"p{n:02d}",
                "label": label,
                "kind": "primary" if n <= 3 else "secondary",
            })
        manifest = {
            "protocol": "bas-module/1",
            "id": module_id,
            "name": name,
            "version": "1.0.0",
            "description": description,
            "executable": f"target/release/{module_id}",
            "panel": {
                "title": name,
                "subtitle": "15 个命名预设 · 通过 bas-module/1 模块接口加载",
                "fields": FIELDS,
                "actions": actions,
            },
        }
        (target / "module.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        index["modules"].append(module_id)
        rows.append((module_id, name, labels))
    (MODULES / "index.json").write_text(json.dumps(index, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    lines = ["# BAS 工作台预设模块目录", "", f"共 {sum(len(labels) for _, _, labels in rows)} 个命名预设，分布在 {len(rows)} 个独立模块中。", "", "| 模块 | 名称 | 预设数 | 预设 |", "| --- | --- | ---: | --- |"]
    for module_id, name, labels in rows:
        lines.append(f"| `{module_id}` | {name} | {len(labels)} | {'、'.join(labels)} |")
    lines.append("")
    (MODULES / "PRESETS.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"generated {len(rows)} modules, {sum(len(labels) for _, _, labels in rows)} presets")
    # Keep the themed packs in the same index when the catalog is present.
    theme_generator = ROOT / "tools" / "gen_theme_modules.py"
    if (MODULES / "theme-catalog.json").is_file() and theme_generator.is_file():
        import subprocess, sys
        subprocess.run([sys.executable, str(theme_generator)], check=True, cwd=ROOT)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

# -*- coding: utf-8 -*-
"""运行时产物清理：按保留天数清理 var/ 下截图、像素、日志，防止长期运行文件无限增长。

只在启动时做一次轻量清理（默认保留 7 天），且只删 var/shots、var/pixels 下
超过保留期的图片，以及 var/log/*.log 超期文件。绝不碰 firefox-profile 与 .bas 产物。
"""
import os
import time

from .config import VAR

KEEP_DAYS = 7
CLEAN_DIRS = ('shots', 'pixels')
CLEAN_LOG_SUFFIX = ('.log',)


def cleanup(keep_days=KEEP_DAYS, now=None):
    """返回清理掉的文件数。失败静默跳过（清理不应影响主流程）。"""
    now = now or time.time()
    cutoff = now - keep_days * 86400
    removed = 0
    for sub in CLEAN_DIRS:
        d = VAR / sub
        if not d.exists():
            continue
        for name in os.listdir(d):
            p = d / name
            try:
                if p.is_file() and p.stat().st_mtime < cutoff:
                    p.unlink()
                    removed += 1
            except Exception:
                pass
    logdir = VAR / 'log'
    if logdir.exists():
        for name in os.listdir(logdir):
            if not name.endswith(CLEAN_LOG_SUFFIX):
                continue
            p = logdir / name
            try:
                if p.is_file() and p.stat().st_mtime < cutoff:
                    p.unlink()
                    removed += 1
            except Exception:
                pass
    return removed

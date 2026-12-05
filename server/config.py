# -*- coding: utf-8 -*-
"""路径、端口、限频、访问控制等全局配置（只在这里改）。

所有路径都从本文件位置推导，不依赖当前工作目录，也不写死任何用户目录。
"""
import os
import re
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent          # bas-moon/
MAIN_STUDIO = ROOT / 'bas-studio' / 'studio' / 'offline' / 'BAS-Studio.html'   # 现行主入口
STUDIO = ROOT / 'studio' / 'index.html'                        # 旧版/参考实现
WEB = pathlib.Path(__file__).resolve().parent / 'web'
VAR = ROOT / 'var'
LOGDIR = VAR / 'log'
DATA = ROOT / 'data'
SCENES = DATA / 'scenes'
SHOTS = VAR / 'shots'


def _clamped_env(name, default, cast, lo, hi):
    """读环境变量并做类型/范围校验；非法值回退默认值并打印提示。"""
    raw = os.environ.get(name)
    if raw is None or not str(raw).strip():
        return default
    try:
        val = cast(raw)
    except (TypeError, ValueError):
        print('[配置] %s=%r 不是有效数字，改用默认 %s' % (name, raw, default))
        return default
    if not (lo <= val <= hi):
        print('[配置] %s=%s 超出范围 [%s, %s]，改用默认 %s' % (name, val, lo, hi, default))
        return default
    return val


PORT = _clamped_env('PORT', 8767, int, 1, 65535)
GAP = _clamped_env('GAP', 72.0, float, 0.1, 86400)             # 两条弹幕最小间隔（秒）
DRY = (os.environ.get('DRY', '') or '').lower() in ('1', 'true', 'yes')
UA = 'Mozilla/5.0 (X11; Linux x86_64; rv:157.0) Gecko/20100101 Firefox/157.0'

# 真实发送时 GAP 过小会被 B 站限频；DRY 模式不受此限（便于试 UI）。
if not DRY and GAP < 5:
    print('[配置] GAP=%ss 过小，真实发送强制提升到 5s（DRY 模式不限）' % GAP)
    GAP = 5.0

SENT_LOG = LOGDIR / ('helper_sent_dry.json' if DRY else 'helper_sent.json')

# ---- 访问控制 ----
# 编辑器以 file:// 打开（Origin: null），故白名单保留 file/null 以维持零配置体验。
# 真正的三道防线：Host 必须是本机（防 DNS rebinding）+ 所有敏感端点校验 token
# + Sec-Fetch-Site 校验。见 server/httpd.py 的 _guard / _need_token。
ORIGIN_OK = re.compile(r'^(https?://(127\.0\.0\.1|localhost|\[::1\])(:\d+)?|file://.*|null)$')
HOST_OK = re.compile(r'^(127\.0\.0\.1|localhost|\[::1\])(:\d+)?$')


def origin_ok(o):
    # 同源 GET / curl 通常不带 Origin；真正的安全由 Host + token 保证。
    return (not o) or bool(ORIGIN_OK.match(o.strip()))


def host_ok(h):
    """防 DNS rebinding：Host 必须指向本机（恶意域名会在此被拒）。"""
    return bool(h) and bool(HOST_OK.match(h.strip()))


def _read_token():
    t = (os.environ.get('BAS_TOKEN') or '').strip()
    if t:
        return t
    p = LOGDIR / 'helper.token'
    try:
        return p.read_text(encoding='utf-8').strip() if p.exists() else ''
    except Exception:
        return ''


TOKEN = _read_token()

# 仅测试用：DRY 模式下假装已登录（BAS_FAKE_USER=mid:昵称），不涉及任何 cookie
FAKE_USER = (os.environ.get('BAS_FAKE_USER') or '').strip()

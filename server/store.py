# -*- coding: utf-8 -*-
"""记住登录：把会话写进系统密钥环，不落明文文件。

支持平台：
  - Linux：libsecret 的 secret-tool（GNOME/KDE 常见）
  - macOS：系统 keychain 的 security 命令
  - Windows / 其它：无可用密钥环时 available() 返回 False，页面上的
    「记住这台设备」自动禁用，功能不受影响（仅不持久化）。

所有命令都用参数列表调用（不经 shell），无注入风险。
"""
import json
import shutil
import subprocess

SERVICE = 'bas-studio-helper'
ACCOUNT = 'session'
LABEL = 'BAS Studio 登录会话'

_BACKEND = None          # 'secret-tool' | 'security' | None


def _detect():
    global _BACKEND
    if _BACKEND is not None:
        return _BACKEND
    if shutil.which('secret-tool'):
        _BACKEND = 'secret-tool'
    elif shutil.which('security'):
        _BACKEND = 'security'
    else:
        _BACKEND = ''
    return _BACKEND


def available():
    return bool(_detect())


def _run(args, data=None, timeout=20):
    return subprocess.run([_detect()] + args, input=data,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)


def save(payload):
    """payload 就是 {"cookies": {...}, "at": ts, "user": {...}}；写进密钥环。"""
    if not available():
        return False
    blob = json.dumps(payload, ensure_ascii=False).encode()
    try:
        if _detect() == 'secret-tool':
            r = _run(['store', '--label', LABEL, 'service', SERVICE, 'account', ACCOUNT], blob)
        else:  # macOS security：先删旧项再加，避免重复
            _run(['delete-generic-password', '-s', SERVICE, '-a', ACCOUNT])
            r = _run(['add-generic-password', '-s', SERVICE, '-a', ACCOUNT,
                      '-l', LABEL, '-w', blob.decode('utf-8')])
        return r.returncode == 0
    except Exception:
        return False


def load():
    if not available():
        return None
    try:
        if _detect() == 'secret-tool':
            r = _run(['lookup', 'service', SERVICE, 'account', ACCOUNT])
            raw = r.stdout.strip() if r.returncode == 0 else b''
        else:
            r = _run(['find-generic-password', '-s', SERVICE, '-a', ACCOUNT, '-w'])
            raw = r.stdout.strip() if r.returncode == 0 else b''
        return json.loads(raw.decode('utf-8')) if raw else None
    except Exception:
        return None


def clear():
    if not available():
        return
    try:
        if _detect() == 'secret-tool':
            _run(['clear', 'service', SERVICE, 'account', ACCOUNT])
        else:
            _run(['delete-generic-password', '-s', SERVICE, '-a', ACCOUNT])
    except Exception:
        pass

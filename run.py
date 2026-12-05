#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""跨平台启动器：python3 run.py [start|dry|stop|status|log|clean|doctor|check|profile-clean]

不依赖 bash / curl / setsid，Windows / macOS / Linux 都能用。
start / dry 会在后台启动助手；stop/status/log 走 HTTP；clean 清理超期产物。
check 是离线自检（编译/单测/迁移选集/环境/可选 JS 语法），不启服务、不联网、不发送。
profile-clean 只处理调试 Firefox profile，默认预演、永不默认删除。
"""
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent
OFFLINE = ROOT / 'bas-studio' / 'studio' / 'offline'
MAIN_HTML = OFFLINE / 'BAS-Studio.html'
LOGDIR = ROOT / 'var' / 'log'
LOG = LOGDIR / 'server.log'
# 本机回环不走系统代理（http_proxy 会把 127.0.0.1 的请求转给代理，误判成「没在运行」）
_opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def _port():
    """端口只有一个配置源：server/config.py（含环境变量 PORT 的校验与回退）。"""
    sys.path.insert(0, str(ROOT))
    try:
        from server import config
        return config.PORT
    except Exception:
        return 8767


def _token():
    t = (os.environ.get('BAS_TOKEN') or '').strip()
    if t:
        return t
    p = LOGDIR / 'helper.token'
    try:
        return p.read_text(encoding='utf-8').strip() if p.exists() else ''
    except Exception:
        return ''


def _alive(port):
    try:
        d = json.loads(_opener.open('http://127.0.0.1:%d/ping' % port, timeout=2).read())
        return d if d.get('helper') == 'bas-studio' else None
    except Exception:
        return None


def _load_source_module(path, name):
    """从源码文本加载模块：不写 __pycache__，不改 sys.modules / sys.argv。"""
    import types
    mod = types.ModuleType(name)
    mod.__file__ = str(path)
    exec(compile(path.read_bytes(), str(path), 'exec'), mod.__dict__)
    return mod


def _release_check():
    """进程内复核主入口发行产物，逐字节比对；不写文件。"""
    build = _load_source_module(OFFLINE / 'tools' / 'build.py', 'bas_release_check')
    files = build.release()
    bad = [name for name, data in files.items()
           if not (build.HERE / name).is_file() or (build.HERE / name).read_bytes() != data]
    stale = sorted(p.relative_to(build.HERE).as_posix()
                   for p in (build.HERE / 'release').rglob('*')
                   if p.is_file() and p.relative_to(build.HERE).as_posix() not in files)
    if bad or stale:
        print('release 不一致：%s' % ', '.join(bad + stale))
        return 1
    print('Verified BAS-Studio.html (%d bytes), %d plugin packages'
          % (len(files['BAS-Studio.html']), len(build.PACKS)))
    return 0


def _release_meta():
    """读取构建脚本、发行清单与主入口内嵌注册表的版本/插件数。"""
    import re
    build = _load_source_module(OFFLINE / 'tools' / 'build.py', 'bas_release_meta')
    manifest = json.loads((OFFLINE / 'release' / 'manifest.json').read_text(encoding='utf-8'))
    html = MAIN_HTML.read_text(encoding='utf-8')
    m = re.search(r'globalThis\.STUDIO_RELEASE=Object\.freeze\((\{.*?\})\);', html, re.S)
    registry = json.loads(m.group(1)) if m else {}
    return build, manifest, registry


def _inline_scripts(html_text):
    """用 HTMLParser 提取真实内联 script，避免被压缩 JS 里的字符串/正则误导。"""
    from html.parser import HTMLParser

    class Extractor(HTMLParser):
        def __init__(self):
            super().__init__(convert_charrefs=False)
            self.blocks, self.external, self.current = [], [], None

        def handle_starttag(self, tag, attrs):
            if tag != 'script':
                return
            a = dict(attrs)
            if a.get('src') or a.get('type'):
                self.external.append(a)
            self.current = []

        def handle_data(self, data):
            if self.current is not None:
                self.current.append(data)

        def handle_endtag(self, tag):
            if tag == 'script' and self.current is not None:
                self.blocks.append(''.join(self.current))
                self.current = None

    e = Extractor()
    e.feed(html_text)
    e.close()
    return e.blocks


def _start(dry=False):
    port = _port()
    if _alive(port):
        print('已经在运行：http://127.0.0.1:%d/login' % port)
        return 0
    LOGDIR.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env['PORT'] = str(port)
    if dry:
        env['DRY'] = '1'
        env['GAP'] = env.get('GAP', '1')
    # DETACHED_PROCESS / CREATE_NEW_PROCESS_GROUP 仅 Windows 有效，POSIX 下忽略
    flags = getattr(subprocess, 'DETACHED_PROCESS', 0) | getattr(subprocess, 'CREATE_NEW_PROCESS_GROUP', 0)
    if os.name == 'nt':
        subprocess.Popen([sys.executable, '-m', 'server'], cwd=str(ROOT), env=env,
                         stdout=open(LOG, 'ab'), stderr=subprocess.STDOUT,
                         stdin=subprocess.DEVNULL, creationflags=flags)
    else:
        subprocess.Popen([sys.executable, '-m', 'server'], cwd=str(ROOT), env=env,
                         stdout=open(LOG, 'ab'), stderr=subprocess.STDOUT,
                         stdin=subprocess.DEVNULL, start_new_session=True)
    for _ in range(40):
        time.sleep(0.2)
        if _alive(port):
            mode = '干跑' if dry else '真实发送'
            print('已启动（%s）：http://127.0.0.1:%d/login' % (mode, port))
            print('编辑器（主入口）：%s' % MAIN_HTML.as_uri())
            if port != 8767:
                print('警告：主入口把助手地址固定为 http://127.0.0.1:8767，当前端口 %d 时一键发送不可用。' % port)
            print('旧版入口：%s?helper=http://127.0.0.1:%d' % ((ROOT / 'studio' / 'index.html').as_uri(), port))
            return 0
    print('启动失败，最近日志：')
    try:
        print('\n'.join(LOG.read_text(encoding='utf-8').splitlines()[-20:]))
    except Exception:
        pass
    return 1


def _stop():
    port = _port()
    hdr = {'Content-Type': 'application/json'}
    tok = _token()
    if tok:
        hdr['X-BAS-Token'] = tok
    try:
        req = urllib.request.Request('http://127.0.0.1:%d/shutdown' % port, data=b'{}', headers=hdr, method='POST')
        _opener.open(req, timeout=5).read()
        print('已停止助手（端口 %d）。' % port)
    except Exception as e:
        print('没停：%s' % e)
    return 0


def _status():
    port = _port()
    d = _alive(port)
    if not d:
        print('没在运行（端口 %d）' % port)
        return 1
    print(json.dumps(d, ensure_ascii=False, indent=2))
    return 0


def _log():
    if not LOG.exists():
        print('没有日志：%s' % LOG)
        return 1
    try:
        subprocess.run(['tail', '-f', str(LOG)])
    except FileNotFoundError:
        # Windows 没有 tail：直接打印现有内容
        print(LOG.read_text(encoding='utf-8'))
    return 0


def _clean():
    try:
        sys.path.insert(0, str(ROOT))
        from server import cleanup
        keep = int(os.environ.get('BAS_CLEANUP_DAYS', '7'))
        n = cleanup.cleanup(keep_days=keep)
        print('已清理 %d 个超期产物（保留 %d 天）。' % (n, keep))
    except Exception as e:
        print('清理失败：%s' % e)
        return 1
    return 0


def _profile_tree_stats(root):
    """只读统计 firefox profile 的 (普通文件数, 目录数, 表观字节数)，不跟随符号链接。"""
    files = dirs = size = 0
    for base, dnames, fnames in os.walk(root, followlinks=False):
        dirs += len(dnames)
        for name in fnames:
            p = Path(base) / name
            try:
                if p.is_symlink():
                    continue
                size += p.stat().st_size
                files += 1
            except OSError:
                pass
    return files, dirs, size


def _profile_locked(root):
    """存在 Firefox 锁文件即视为可能仍被占用。"""
    return any((root / n).exists() for n in ('parent.lock', 'lock'))


def _profile_clean(argv):
    """调试 Firefox profile 清理：默认预演；--yes 只改名备份；--yes --purge 才永久删除。"""
    import argparse
    import shutil

    ap = argparse.ArgumentParser(
        prog='run.py profile-clean',
        description='清理调试 Firefox profile：默认只预演，确认后先改名备份，再可选永久删除。')
    g = ap.add_mutually_exclusive_group()
    g.add_argument('--dry', action='store_true', help='只预演（默认，不改动任何文件）')
    g.add_argument('--yes', action='store_true', help='确认执行（仍只改名，不直接删除）')
    ap.add_argument('--purge', action='store_true',
                    help='永久删除 var/firefox-profile.bak（必须同时 --yes，不可恢复）')
    ap.add_argument('--force', action='store_true',
                    help='忽略 Firefox 锁文件（仅确认阶段有效，危险）')
    a = ap.parse_args(argv)

    var = ROOT / 'var'
    profile = var / 'firefox-profile'
    backup = var / 'firefox-profile.bak'

    # 路径护栏：目标写死在仓库 var/ 下，拒绝符号链接与路径逃逸。
    if profile.parent.resolve() != var.resolve():
        print('拒绝：var 路径异常：%s' % var)
        return 1

    mode = 'purge' if a.purge else 'backup'
    target = backup if mode == 'purge' else profile
    if not target.exists():
        print('没有可处理的对象：%s（不改动任何文件）' % target)
        return 0
    if target.is_symlink():
        print('拒绝：目标是符号链接：%s' % target)
        return 1
    if mode == 'backup' and backup.exists():
        print('拒绝：备份已存在，不会覆盖：%s' % backup)
        return 1

    files, dirs, size = _profile_tree_stats(target)
    print('[profile-clean] %s' % ('预演（默认，未改动任何文件）' if not a.yes else '确认执行'))
    print('  对象：%s' % target)
    print('  内容：%d 个普通文件 / %d 个目录 / %.1f MiB（表观大小）'
          % (files, dirs, size / 1048576))
    print('  警告：这是调试 Firefox profile，含 cookies.sqlite / key4.db 等登录凭据；'
          '永久删除不可恢复。系统密钥环里的「记住设备」会话不在本目录，需另行退出登录清理。')
    if mode == 'purge':
        print('  动作：永久删除 %s（shutil.rmtree，不可恢复）' % target)
    else:
        print('  动作：原子重命名为 %s（可回滚，不删除任何字节）' % backup)

    locked = _profile_locked(target)
    if locked:
        print('  警告：检测到 Firefox 锁文件（parent.lock/lock），请先关闭占用该 profile 的浏览器。')
    if not a.yes:
        print('  预演结束：没有改动任何文件。确认用 --yes；清理旧备份用 --yes --purge。')
        return 0
    if locked and not a.force:
        print('中止：profile 可能仍被占用；确需继续请加 --force。')
        return 1

    try:
        if mode == 'backup':
            profile.rename(backup)
            back_files, back_dirs, _ = _profile_tree_stats(backup)
            ok = (not profile.exists() and backup.is_dir()
                  and (back_files, back_dirs) == (files, dirs))
            print('校验：%s' % ('通过：原路径已空，备份文件/目录数一致' if ok else '失败：请人工检查'))
            print('回滚：停服后把 %s 改回 %s 即可。' % (backup, profile))
            return 0 if ok else 1

        def _retry(func, path, _exc):
            os.chmod(path, 0o700)
            func(path)

        shutil.rmtree(target, onerror=_retry)
        ok = (not target.exists() and not profile.exists())
        print('校验：%s' % ('通过：备份已永久删除，且活动 profile 不存在' if ok else '失败：请人工检查残留'))
        return 0 if ok else 1
    except OSError as e:
        print('操作失败：%s' % e)
        return 1


def _doctor(deep=True):
    print('=== BAS Studio 环境自检 ===')
    print('  Python：%s' % sys.version.split()[0])
    print('  平台：%s' % sys.platform)
    print('  仓库：%s' % ROOT)
    required = (MAIN_HTML, OFFLINE / 'tools' / 'build.py',
                OFFLINE / 'release' / 'manifest.json', OFFLINE / 'release' / '示例项目.zip',
                ROOT / 'studio' / 'index.html', ROOT / 'server' / '__main__.py',
                ROOT / 'data' / 'manifest.json')
    missing = [p.relative_to(ROOT).as_posix() for p in required if not p.exists()]
    for p in required:
        print('  %s %s' % ('✓' if p.exists() else '✗', p.relative_to(ROOT)))
    if missing:
        print('  ✗ 缺少文件：%s' % ', '.join(missing))
        return 1
    sys.path.insert(0, str(ROOT))
    try:
        from server import browser, store, config
        print('  浏览器 profile：%d 个' % len(browser.profiles()))
        print('  密钥环：%s' % ('可用' if store.available() else '不可用（「记住设备」会禁用）'))
        print('  端口/间隔：%d / %gs' % (config.PORT, config.GAP))
        print('  令牌认证：%s' % ('已启用' if config.TOKEN else '未启用'))
    except Exception as e:
        print('  ✗ 导入 server 失败：%s' % e)
        return 1
    try:
        build, manifest, registry = _release_meta()
        version_ok = manifest.get('version') == build.VERSION == '1.0.0'
        ids_ok = ({p['id'] for p in manifest['plugins']}
                  == {p for _, p in build.PACKS} == set(registry))
        print('  主入口版本/插件数：%s / %d（build %s / %d）'
              % (manifest.get('version'), len(manifest.get('plugins', [])),
                 build.VERSION, len(build.PACKS)))
        if not (version_ok and ids_ok):
            print('  ✗ 发行清单 / 构建脚本 / 内嵌注册表不一致')
            return 1
    except Exception as e:
        print('  ✗ 主入口元数据读取失败：%s' % e)
        return 1
    if deep:
        rc = _release_check()
        print('  发行构建：%s' % ('一致' if rc == 0 else '不一致'))
        if rc:
            return 1
    else:
        print('  发行构建：由 check 的 release --check 步骤单独验证')
    print('  助手状态：%s' % ('运行中' if _alive(_port()) else '未运行'))
    return 0


def _check():
    """离线自检：编译 → 核心/流水线/主入口单测 → 迁移选集 → 发行一致性 → 环境 → 可选 JS 语法。

    全程在进程内直接调用，不依赖 find/grep/bash、shell 或 sys.executable 子进程，
    因此 Windows 与 PyInstaller 冻结环境同样可用；任一必检失败返回非零退出码。
    不启动服务、不联网、不触碰真实发送。
    """
    import contextlib
    import importlib.util
    import io
    import re
    import shutil
    import tempfile
    from types import SimpleNamespace

    print('=== BAS Studio 提交前检查 ===')
    ok, failed, skipped = [], [], []

    def step(name, fn):
        """fn() -> 0 通过 / 非 0 失败 / None 跳过；只在进程内调用。"""
        buf = io.StringIO()
        try:
            with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
                rc = fn()
        except Exception as e:
            print('  [FAIL] %-24s %s: %s' % (name, type(e).__name__, e))
            failed.append(name)
            return
        lines = [line for line in buf.getvalue().splitlines() if line.strip()]
        tail = '；'.join(lines[-2:])[:200]
        if rc is None:
            print('  [SKIP] %-24s %s' % (name, tail))
            skipped.append(name)
        elif rc == 0:
            print('  [ OK ] %-24s %s' % (name, tail))
            ok.append(name)
        else:
            print('  [FAIL] %-24s %s' % (name, tail or ('退出码 %s' % rc)))
            failed.append(name)

    sys.path.insert(0, str(ROOT))

    def _compile():
        files = []
        for sub in ('server', 'pipeline', 'tools'):
            files += [p for p in (ROOT / sub).rglob('*.py')
                      if '__pycache__' not in p.parts and 'legacy' not in p.parts]
        files += [p for p in (ROOT / 'tests').rglob('*.py')
                  if '__pycache__' not in p.parts]
        files += [ROOT / 'run.py']
        bad = []
        for p in files:
            try:
                compile(p.read_bytes(), str(p), 'exec')
            except Exception as e:
                bad.append('%s: %s' % (p.relative_to(ROOT).as_posix(), e))
        print('py_compile：%d 个文件' % len(files))
        for b in bad:
            print('  ' + b)
        return 1 if bad else 0

    def _core():
        spec = importlib.util.spec_from_file_location('bas_check_core', ROOT / 'tests' / 'test_core.py')
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        fns = [v for k, v in sorted(vars(m).items()) if k.startswith('test_') and callable(v)]
        bad = 0
        for fn in fns:
            try:
                fn()
                print('PASS', fn.__name__)
            except Exception as e:
                bad += 1
                print('FAIL', fn.__name__, '->', e)
        print('==> %d/%d passed' % (len(fns) - bad, len(fns)))
        return 1 if bad else 0

    def _pipeline():
        p = ROOT / 'tests' / 'test_pipeline.py'
        if not p.exists():
            print('test_pipeline.py 不存在，跳过')
            return None
        spec = importlib.util.spec_from_file_location('bas_check_pipeline', p)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        fns = [v for k, v in sorted(vars(m).items()) if k.startswith('test_') and callable(v)]
        bad = 0
        for fn in fns:
            try:
                fn()
                print('PASS', fn.__name__)
            except Exception as e:
                bad += 1
                print('FAIL', fn.__name__, '->', e)
        print('==> %d/%d passed' % (len(fns) - bad, len(fns)))
        return 1 if bad else 0

    def _main_entry():
        p = ROOT / 'tests' / 'test_main_entry.py'
        if not p.exists():
            print('test_main_entry.py 不存在，跳过')
            return None
        spec = importlib.util.spec_from_file_location('bas_check_main_entry', p)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        fns = [v for k, v in sorted(vars(m).items()) if k.startswith('test_') and callable(v)]
        bad = 0
        for fn in fns:
            try:
                fn()
                print('PASS', fn.__name__)
            except Exception as e:
                bad += 1
                print('FAIL', fn.__name__, '->', e)
        print('==> %d/%d passed' % (len(fns) - bad, len(fns)))
        return 1 if bad else 0

    def _plan():
        from tools import migrate
        return migrate.cmd_plan(SimpleNamespace(with_media=False))

    def _release_step():
        return _release_check()

    def _doctor_step():
        return _doctor(deep=False)

    def _js():
        node = shutil.which('node') or shutil.which('nodejs')
        if not node:
            print('node 未安装，跳过内联 JS 语法检查')
            return None
        htmls = (MAIN_HTML, ROOT / 'studio' / 'index.html')
        counts, rc_all = [], 0
        with tempfile.TemporaryDirectory() as td:
            for i, html in enumerate(htmls):
                inline = [b for b in _inline_scripts(html.read_text(encoding='utf-8')) if b.strip()]
                counts.append('%s=%d' % (html.relative_to(ROOT).as_posix(), len(inline)))
                js = Path(td) / ('inline_%d.js' % i)
                js.write_text('\n'.join(inline), encoding='utf-8')
                r = subprocess.run([node, '--check', str(js)], capture_output=True, text=True)
                if r.returncode:
                    print('%s: %s' % (html.relative_to(ROOT).as_posix(),
                                      (r.stderr or r.stdout).strip()[-400:]))
                    rc_all = r.returncode
        print('内联 JS：%s' % '，'.join(counts))
        return rc_all

    step('py_compile', _compile)
    step('test_core', _core)
    step('test_pipeline', _pipeline)
    step('test_main_entry', _main_entry)
    step('migrate plan', _plan)
    step('release --check', _release_step)
    step('doctor', _doctor_step)
    step('node --check', _js)

    total = len(ok) + len(failed)
    print('==> check：%d/%d 必检通过%s' % (
        len(ok), total, ('，%d 项跳过' % len(skipped)) if skipped else ''))
    if failed:
        print('    失败项：%s' % '、'.join(failed))
        return 1
    return 0


def main():
    args = sys.argv[1:]
    cmd = args[0] if args else 'start'
    if cmd == 'profile-clean':
        return _profile_clean(args[1:])
    return {
        'start': lambda: _start(False),
        'dry': lambda: _start(True),
        'stop': _stop,
        'status': _status,
        'log': _log,
        'clean': _clean,
        'doctor': _doctor,
        'check': _check,
    }.get(cmd, lambda: (print('用法: python3 run.py [start|dry|stop|status|log|clean|doctor|check|profile-clean]') or 1))()


if __name__ == '__main__':
    sys.exit(main())

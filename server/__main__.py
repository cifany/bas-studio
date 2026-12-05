# -*- coding: utf-8 -*-
"""启动入口：python3 -m server   （在仓库任意目录均可）"""
import errno
import json
import sys
import urllib.error
import urllib.request

import os

from .config import DRY, GAP, MAIN_STUDIO, PORT, ROOT, TOKEN
from .httpd import serve


def _startup_cleanup():
    """可选：BAS_CLEANUP=1 时启动时清理超期产物（保留 7 天）。默认不删任何数据。"""
    if (os.environ.get('BAS_CLEANUP', '') or '').lower() not in ('1', 'true', 'yes'):
        return
    try:
        from . import cleanup
        keep = int(os.environ.get('BAS_CLEANUP_DAYS', '7'))
        n = cleanup.cleanup(keep_days=keep)
        print('  已清理 %d 个超期产物（保留 %d 天）。' % (n, keep), flush=True)
    except Exception:
        pass


# 本机回环不走系统代理（http_proxy 会把 127.0.0.1 的请求转给代理）
_opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def _running():
    try:
        d = json.loads(_opener.open('http://127.0.0.1:%d/ping' % PORT, timeout=3).read())
        return d if d.get('helper') == 'bas-studio' else None
    except Exception:
        return None


def main():
    if '--stop' in sys.argv:
        try:
            hdr = {'Content-Type': 'application/json'}
            if TOKEN:
                hdr['X-BAS-Token'] = TOKEN
            req = urllib.request.Request('http://127.0.0.1:%d/shutdown' % PORT, data=b'{}',
                                         headers=hdr, method='POST')
            _opener.open(req, timeout=5).read()
            print('已停止助手（端口 %d）。' % PORT)
        except urllib.error.HTTPError as e:
            try:
                msg = json.loads(e.read().decode()).get('error') or e
            except Exception:
                msg = e
            print('没停：%s' % msg)
        except Exception:
            print('当前没有在运行的助手（端口 %d）。' % PORT)
        return 0

    try:
        srv = serve(PORT)
    except OSError as e:
        if getattr(e, 'errno', None) == errno.EADDRINUSE:
            d = _running()
            if d:
                print('助手已经在运行，不用再启动。')
                print('  端口 %d · 间隔 %ss · 干跑 %s · 账号 %s' % (
                    PORT, d.get('gap'), '是' if d.get('dry') else '否',
                    (d.get('user') or {}).get('uname') or '未登录'))
                if d.get('running'):
                    print('  注意：当前有一个发送任务正在跑。')
                print('  直接回工具点「一键发送」；要重启：python3 -m server --stop')
                return 0
        print('端口 %d 被别的程序占用了：%s' % (PORT, e))
        return 1

    _startup_cleanup()
    print('BAS Studio helper v2 on http://127.0.0.1:%d' % PORT, flush=True)
    print('  登录：http://127.0.0.1:%d/login   （扫码，登录态只存内存，不落盘）' % PORT, flush=True)
    print('  主入口：%s' % MAIN_STUDIO, flush=True)
    print('  编辑器地址：%s' % MAIN_STUDIO.as_uri(), flush=True)
    if PORT != 8767:
        print('  警告：主入口把助手地址固定为 http://127.0.0.1:8767，当前端口 %d 时一键发送不可用。' % PORT, flush=True)
    print('  旧版入口：%s?helper=http://127.0.0.1:%d' % ((ROOT / 'studio' / 'index.html').as_uri(), PORT), flush=True)
    print('  间隔 %ss · 干跑 %s · 仅本机可访问' % (GAP, '是' if DRY else '否'), flush=True)
    if TOKEN:
        # 令牌不再打印到 stdout / 日志；从 BAS_TOKEN 或 var/log/helper.token 读取。
        # 编辑器用 ?token= 打开一次后会把 token 存进 sessionStorage 并从地址栏抹掉。
        print('  已启用令牌认证（从 BAS_TOKEN 或 var/log/helper.token 读取，不会打印）。', flush=True)
        print('  打开工具时在地址后加：?helper=http://127.0.0.1:%d&token=<你的令牌>' % PORT, flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print('\n已退出。')
    return 0


if __name__ == '__main__':
    sys.exit(main())

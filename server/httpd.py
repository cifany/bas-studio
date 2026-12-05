# -*- coding: utf-8 -*-
"""HTTP 层：路由、CORS/Origin/Host 校验、token、静态页。业务都在 auth / jobs / bili 里。

安全约定（设置 BAS_TOKEN 后）：
  - 所有会改变状态 / 泄露数据的端点一律要求 token（含 GET 的 qr/poll/profiles/resolve/progress）
  - Host 必须是 127.0.0.1 / localhost（挡 DNS rebinding）
  - cookie 导入路径必须命中 profiles() 白名单（挡任意文件读取）
  - token 只走 X-BAS-Token 请求头，不进 URL query（挡历史/Referer 泄露）
"""
import json
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import auth, bili, browser, store
from .auth import SESSION
from .config import DRY, GAP, TOKEN, WEB, host_ok, origin_ok
from .jobs import CURRENT, JOBS, Job, get_log, MAX_JOBS

# 不需要 token 的只读页面/探针（其余 GET 与全部 POST 都要 token）
PUBLIC_GET = {'/', '/status', '/login', '/assets/qrcode.js', '/ping', '/api/session'}


def _read(rel):
    return (WEB / rel).read_text(encoding='utf-8')


def status_page():
    u = SESSION.whoami()
    who = ('<b>%s</b>（mid %s）' % (u.get('uname'), u.get('mid'))) if u.get('isLogin') else '<b>未登录</b>'
    return _read('status.html').replace('{{WHO}}', who).replace(
        '{{MODE}}', '干跑' if DRY else ('已登录' if SESSION.is_login else '未登录')).replace(
        '{{GAP}}', ('%g' % GAP))


class Handler(BaseHTTPRequestHandler):
    server_version = 'BASHelper/2.0'

    def log_message(self, fmt, *args):
        # 访问日志走结构化 print（见 /send、/probe），这里不刷屏
        pass

    # ---------- 基础设施 ----------
    def _acao(self):
        o = (self.headers.get('Origin') or '').strip()
        # 无 Origin 不再回显 '*'（挡住任意源带凭证读取）；同源/白名单才回显具体源
        return o if o and origin_ok(o) else 'null'

    def _send(self, code, obj):
        body = json.dumps(obj, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header('Content-Type', 'application/json; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Access-Control-Allow-Origin', self._acao())
        self.send_header('Access-Control-Allow-Methods', 'GET, POST, OPTIONS')
        self.send_header('Access-Control-Allow-Headers', 'Content-Type, X-BAS-Token')
        self.send_header('Vary', 'Origin')
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(body)

    def _html(self, code, html):
        body = html.encode()
        self.send_response(code)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(body)

    def _file(self, path, ctype):
        try:
            body = (WEB / path).read_bytes()
        except Exception:
            return self._send(404, {'ok': False, 'error': 'not found'})
        self.send_response(200)
        self.send_header('Content-Type', ctype)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'max-age=86400')
        self.end_headers()
        self.wfile.write(body)

    def _guard(self):
        """Origin 白名单 + Host 本机校验。返回 False 时已回过 403。"""
        o = self.headers.get('Origin')
        if not origin_ok(o):
            self._send(403, {'ok': False, 'error': 'origin not allowed'})
            return False
        if not host_ok(self.headers.get('Host')):
            self._send(403, {'ok': False, 'error': 'host not allowed'})
            return False
        return True

    def _token_ok(self):
        if not TOKEN:
            return True
        # 只认请求头；不再接受 URL query，避免 token 进入历史/Referer/日志
        import hmac
        return hmac.compare_digest(self.headers.get('X-BAS-Token') or '', TOKEN)

    def _need_token(self):
        if self._token_ok():
            return False
        self._send(401, {'ok': False, 'error': 'token required（用 X-BAS-Token 请求头）'})
        return True

    def _body(self):
        """返回 dict；解析失败返回 None（已经回过 400），空 body / null 当成 {}。"""
        try:
            n = int(self.headers.get('Content-Length') or 0)
            if n <= 0 or n > 1_000_000:
                return {} if n <= 0 else self._send(400, {'ok': False, 'error': 'body too large'})
            raw = self.rfile.read(n)
            if not raw.strip():
                return {}
            v = json.loads(raw)
            return {} if v is None else v
        except Exception:
            self._send(400, {'ok': False, 'error': 'bad json'})
            return None

    def _session_json(self):
        cur = JOBS.get(CURRENT['job'])
        return {'ok': True, 'helper': 'bas-studio', 'version': 2, 'dry': DRY, 'gap': GAP,
                'user': SESSION.whoami(),
                'loginUrl': 'http://127.0.0.1:%d/login' % self.server.server_port,
                'tokenRequired': bool(TOKEN), 'tokenOk': self._token_ok(),
                'canRemember': store.available(), 'remembered': SESSION.remembered,
                'running': bool(cur and cur.state == 'running'),
                'job': cur.id if cur else None}

    # ---------- 路由 ----------
    def do_OPTIONS(self):
        if not self._guard():
            return
        self._send(204, {})

    def do_GET(self):
        if not self._guard():
            return
        u = urllib.parse.urlparse(self.path)
        path, q = u.path, urllib.parse.parse_qs(u.query)
        if path not in PUBLIC_GET and self._need_token():
            return

        if path in ('/', '/status'):
            return self._html(200, status_page())
        if path == '/login':
            return self._html(200, _read('login.html'))
        if path == '/assets/qrcode.js':
            return self._file('qrcode.js', 'application/javascript; charset=utf-8')
        if path == '/api/browser/profiles':
            return self._send(200, {'ok': True, 'profiles': browser.profiles()})
        if path in ('/ping', '/api/session'):
            return self._send(200, self._session_json())

        if path == '/api/login/qr':
            try:
                key, url = auth.qr_new()
                return self._send(200, {'ok': True, 'key': key, 'url': url})
            except Exception as e:
                return self._send(500, {'ok': False, 'error': str(e)})
        if path == '/api/login/poll':
            key = (q.get('key') or [''])[0]
            remember = (q.get('remember') or ['0'])[0] in ('1', 'true', 'yes')
            try:
                r = auth.qr_check(key, remember)
            except Exception as e:
                return self._send(500, {'ok': False, 'error': str(e)})
            return self._send(200, dict(r, ok=True))

        if path == '/resolve':
            bvid = (q.get('bvid') or [''])[0]
            try:
                return self._send(200, {'ok': True, 'manuscript': bili.resolve_manuscript(bvid, SESSION.header_cookies())})
            except Exception as e:
                return self._send(400, {'ok': False, 'error': str(e)})
        if path.startswith('/probe/dm'):
            bvid = (q.get('bvid') or [''])[0]
            cid = (q.get('cid') or [''])[0]
            if not SESSION.is_login:
                return self._send(401, {'ok': False, 'error': '未登录'})
            try:
                if not cid:
                    cid = str(bili.resolve_manuscript(bvid, SESSION.header_cookies())['cid'])
                rows = bili.dm_list(cid, SESSION.header_cookies())
            except Exception as e:
                return self._send(502, {'ok': False, 'error': str(e)})
            edit = (q.get('mode') or [''])[0]
            if edit:
                rows = [r for r in rows if str(r['mode']) == edit]
            want = [x for x in (q.get('dmid') or [''])[0].split(',') if x.strip()]
            if want:
                rows = [r for r in rows if str(r['dmid']) in want]
            return self._send(200, {'ok': True, 'cid': cid, 'total': len(rows),
                                    'items': [{'dmid': r['dmid'], 'progress': r['progress'],
                                               'mode': r['mode'], 'len': len(r['text']),
                                               'text': r['text']} for r in rows[:200]]})
        if path == '/progress':
            job = JOBS.get((q.get('job') or [''])[0])
            if not job:
                return self._send(404, {'ok': False, 'error': 'job not found'})
            return self._send(200, {'ok': True, 'progress': job.snapshot()})

        return self._send(404, {'ok': False, 'error': 'not found'})

    def do_POST(self):
        if not self._guard():
            return
        path = urllib.parse.urlparse(self.path).path
        if self._need_token():          # 所有 POST 一律要求 token
            return

        data = self._body()
        if data is None:
            return

        if path == '/api/login/logout':
            SESSION.logout()
            return self._send(200, {'ok': True})
        if path == '/api/browser/import':
            try:
                safe_path = browser.resolve_path(data.get('path') or '')
            except Exception as e:
                return self._send(400, {'ok': False, 'error': str(e)})
            try:
                ck, kind = browser.read_cookies(safe_path)
            except Exception as e:
                return self._send(400, {'ok': False, 'error': str(e)})
            SESSION.finish_login(ck, bool(data.get('remember')))
            u = SESSION.whoami(force=True)
            if not u.get('isLogin'):
                SESSION.logout()
                return self._send(400, {'ok': False,
                                        'error': '导入的登录态已失效：%s' % (u.get('error') or '服务端说未登录')})
            return self._send(200, {'ok': True, 'user': u, 'remembered': SESSION.remembered, 'source': kind})

        if path == '/send':
            cur = JOBS.get(CURRENT['job'])
            if cur and cur.state == 'running':
                return self._send(409, {'ok': False, 'error': '已有发送任务在跑', 'job': cur.id})
            items = data.get('chunks') or []
            if not items:
                return self._send(400, {'ok': False, 'error': 'chunks 为空'})
            if len(items) > 2000:
                return self._send(400, {'ok': False, 'error': 'chunks 过多（上限 2000）'})
            if not SESSION.is_login and not DRY:
                return self._send(401, {'ok': False, 'error': '未登录 B 站：先打开 /login 扫码'})
            try:
                m = bili.resolve_manuscript(data.get('bvid', ''), SESSION.header_cookies())
            except Exception as e:
                return self._send(400, {'ok': False, 'error': '稿件解析失败：%s' % e})
            cid = data.get('cid') or m['cid']
            valid = {p['cid'] for p in (m.get('pages') or [])} or {m['cid']}
            if cid not in valid:
                return self._send(400, {'ok': False, 'error': 'cid %s 不属于该稿件' % cid})
            dur = int((m.get('duration') or 0) * 1000)
            if dur:
                bad = [it for it in items if not (0 <= int(it.get('progress', -1)) <= dur)]
                if bad:
                    return self._send(400, {'ok': False,
                                            'error': '有 %d 条 progress 超出稿件时长（%ss）' % (len(bad), m.get('duration'))})
            for it in items:
                text = it.get('text') or ''
                if len(text.encode('utf-8')) > 108000:
                    return self._send(400, {'ok': False, 'error': '单条弹幕超过 108KB'})
            job = Job(items, m['bvid'], cid, m.get('title', ''))
            for src, dst in zip(items, job.items):
                dst['_text'] = src.get('text', '')
            JOBS[job.id] = job
            CURRENT['job'] = job.id
            job.start()
            print('[%s] 新任务 %s：%s / %d 条，间隔 %ss，DRY=%s' % (
                time.strftime('%H:%M:%S'), job.id, job.bvid, len(job.items), GAP, DRY), flush=True)
            existing = sum(1 for r in get_log()
                           if r.get('bvid') == m['bvid'] and r.get('dmid') and not r.get('dry'))
            # 只保留最近 N 个任务，防止长时间运行内存无限增长
            if len(JOBS) > MAX_JOBS:
                for old in list(JOBS)[:len(JOBS) - MAX_JOBS]:
                    if old != CURRENT['job']:
                        JOBS.pop(old, None)
            return self._send(200, {'ok': True, 'job': job.id, 'count': len(job.items), 'gap': GAP,
                                    'bvid': job.bvid, 'cid': cid, 'title': job.title,
                                    'existing': existing})

        if path == '/probe/send':
            if not SESSION.is_login and not DRY:
                return self._send(401, {'ok': False, 'error': '未登录 B 站'})
            bvid = (data.get('bvid') or '').strip()
            text = data.get('text') or ''
            if not text:
                return self._send(400, {'ok': False, 'error': 'text 为空'})
            if len(text.encode('utf-8')) > 108000:
                return self._send(400, {'ok': False, 'error': 'text 超过 108KB'})
            try:
                m = bili.resolve_manuscript(bvid, SESSION.header_cookies())
                cid = int(data.get('cid') or m['cid'])
            except Exception as e:
                return self._send(400, {'ok': False, 'error': '稿件解析失败：%s' % e})
            t0 = time.time()
            try:
                if DRY:
                    r = {'code': 0, 'data': {'dmid': 0, 'visible': True}, 'message': 'dry'}
                else:
                    r = bili.dm_send(cid, bvid, int(data.get('progress', 0)), text,
                                     SESSION.header_cookies())
            except Exception as e:
                return self._send(502, {'ok': False, 'error': str(e)})
            ms = round((time.time() - t0) * 1000)
            d = r.get('data') or {}
            print('[probe] %s code=%s len=%d bytes=%d ms=%d %s' % (
                time.strftime('%H:%M:%S'), r.get('code'), len(text),
                len(text.encode('utf-8')), ms, r.get('message', '')), flush=True)
            return self._send(200, {'ok': True, 'code': r.get('code'), 'message': r.get('message', ''),
                                    'dmid': d.get('dmid'), 'visible': d.get('visible'),
                                    'ms': ms, 'cid': cid, 'len': len(text),
                                    'bytes': len(text.encode('utf-8'))})

        if path == '/stop':
            job = JOBS.get(data.get('job') or CURRENT['job'])
            if not job:
                return self._send(404, {'ok': False, 'error': 'job not found'})
            job.stop_flag = True
            return self._send(200, {'ok': True, 'job': job.id})

        if path == '/shutdown':
            cur = JOBS.get(CURRENT['job'])
            if cur and cur.state == 'running':
                return self._send(409, {'ok': False, 'error': '有发送任务在跑，先在页面点「停止」'})
            self._send(200, {'ok': True, 'bye': True})
            import threading
            threading.Thread(target=self.server.shutdown, daemon=True).start()
            return

        if path in ('/api/dm/state', '/api/dm/recall') and DRY:
            return self._send(200, {'ok': True, 'dry': True,
                                    'result': {'code': 0, 'message': 'dry-run（没有真的调用 B 站）'}})

        if path in ('/api/dm/state', '/api/dm/recall'):
            try:
                cid = int(data.get('cid'))
            except (TypeError, ValueError):
                return self._send(400, {'ok': False, 'error': 'cid 必须是正整数'})
            dmids = data.get('dmids') or []
            if not cid or not dmids:
                return self._send(400, {'ok': False, 'error': '需要 cid 与 dmids'})
            try:
                if path == '/api/dm/state':
                    r = bili.dm_state(cid, dmids, data.get('state', 1), SESSION.header_cookies())
                else:
                    r = bili.dm_recall(cid, dmids, SESSION.header_cookies())
            except Exception as e:
                return self._send(500, {'ok': False, 'error': str(e)})
            return self._send(200, {'ok': r.get('code') == 0, 'result': r})

        return self._send(404, {'ok': False, 'error': 'not found'})


def serve(port):
    return ThreadingHTTPServer(('127.0.0.1', port), Handler)

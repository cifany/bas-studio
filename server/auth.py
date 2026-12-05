# -*- coding: utf-8 -*-
"""登录会话：扫码 / 手机号两种方式；默认只在内存，勾「记住这台设备」才写系统密钥环。"""
import threading
import time

from . import bili, store
from .config import DRY, FAKE_USER


class Session:
    def __init__(self):
        self.lock = threading.Lock()
        self.cookies = {}
        self.user = None
        self.at = 0.0
        self.login_at = 0.0
        self.remembered = False
        self._restored = False

    # ---- 基础 ----
    def set(self, cookies):
        with self.lock:
            self.cookies = dict(cookies)
            self.user = None
            self.at = 0.0
            self.login_at = time.time()

    def clear(self):
        with self.lock:
            self.cookies = {}
            self.user = None
            self.at = 0.0
            self.login_at = 0.0
            self.remembered = False

    @property
    def is_login(self):
        return bool(self.cookies.get('SESSDATA'))

    def header_cookies(self):
        c = dict(self.cookies)
        if not c.get('buvid3'):
            c['buvid3'] = bili.buvid3()
        return c

    # ---- 记住登录 ----
    def restore_once(self):
        """首次访问时尝试从密钥环恢复，不阻塞启动。"""
        if self._restored:
            return
        self._restored = True
        d = store.load()
        if not d or not (d.get('cookies') or {}).get('SESSDATA'):
            return
        login_at = float(d.get('at') or 0)
        # 持久化的会话超过 30 天视为过期，直接清掉不恢复
        if login_at and time.time() - login_at > 30 * 86400:
            store.clear()
            return
        self.set(d['cookies'])
        self.remembered = True
        self.login_at = login_at

    def finish_login(self, cookies, remember=False):
        """登录成功：写入内存；remember=True 且系统密钥环可用时持久化。"""
        self.set(cookies)
        self._restored = True
        if remember:
            ok = store.save({'cookies': self.cookies, 'at': time.time(),
                             'user': self.whoami(force=True)})
            self.remembered = bool(ok)
        else:
            store.clear()
            self.remembered = False

    def logout(self):
        store.clear()
        self.clear()

    # ---- 账号信息（60s 缓存）----
    def whoami(self, force=False):
        self.restore_once()
        if not self.is_login:
            if DRY and FAKE_USER:
                mid, _, name = FAKE_USER.partition(':')
                return {'isLogin': True, 'mid': int(mid) if mid.isdigit() else 0,
                        'uname': name or 'dry-user', 'fake': True}
            return {'isLogin': False}
        if self.user and not force and time.time() - self.at < 60:
            return self.user
        try:
            u = bili.nav(self.header_cookies())
        except Exception as e:
            # 网络抖动时别把人踢下线：有 cookie 就仍按已登录显示，附上错误
            return {'isLogin': self.is_login, 'error': str(e), **(self.user or {})}
        with self.lock:
            self.user, self.at = u, time.time()
        # 服务端明确说没登录（不是网络错误）→ 抹掉内存 cookies 与记住的会话
        if not u.get('isLogin'):
            store.clear()
            with self.lock:
                self.cookies = {}
                self.user = None
                self.at = 0.0
                self.login_at = 0.0
                self.remembered = False
            return {'isLogin': False}
        return u


SESSION = Session()

# 未完成的二维码：key -> 创建时间
_QR = {}
_QR_TTL = 300
_QR_MAX = 32       # 上限，防止恶意轮询把内存撑爆


def qr_new():
    now = time.time()
    for k in [k for k, t in _QR.items() if now - t > _QR_TTL]:
        _QR.pop(k, None)
    if len(_QR) >= _QR_MAX:
        oldest = min(_QR, key=_QR.get)
        _QR.pop(oldest, None)
    key, url = bili.qr_generate()
    _QR[key] = now
    return key, url


def qr_check(key, remember=False):
    if key not in _QR:
        return {'state': 'expired'}
    r = bili.qr_poll(key)
    if r.get('state') == 'ok':
        c = r.get('cookies') or {}
        c.setdefault('buvid3', bili.buvid3())
        SESSION.finish_login(c, remember)
        _QR.pop(key, None)
        return {'state': 'ok', 'user': SESSION.whoami(force=True), 'remembered': SESSION.remembered}
    if r.get('state') == 'expired':
        _QR.pop(key, None)
    return r



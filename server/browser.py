# -*- coding: utf-8 -*-
"""从本机浏览器导入 B 站登录态。

支持 Firefox 和 Chromium 系（Chrome / Edge / Chromium / Brave / Vivaldi）：

- 只读：把 cookie 库复制到临时目录再查，原文件不碰；
- Firefox 的 ``cookies.sqlite`` 直接读取；
- Chromium 系在 Linux 上通常是 ``v10`` AES-CBC 加密，优先用系统密钥环里的
  "Chrome Safe Storage" 密码解密，取不到时回退到 Chromium 的 ``peanuts``；
- 自动扫描当前用户以及（以 root 运行时）本机普通用户的 profile；
- 取到的 cookie 只进内存（勾「记住这台设备」才写系统密钥环）。
"""
import configparser
import glob
import hashlib
import os
import shutil
import sqlite3
import subprocess
import tempfile
import urllib.parse

try:
    import pwd
except ImportError:  # Windows
    pwd = None

WANT = ('SESSDATA', 'bili_jct', 'DedeUserID', 'buvid3')

# Chromium 系目录名 -> 展示名
_CHROMIUM_NAMES = {
    'google-chrome': 'Chrome',
    'google-chrome-beta': 'Chrome Beta',
    'google-chrome-unstable': 'Chrome Dev',
    'chromium': 'Chromium',
    'microsoft-edge': 'Edge',
    'microsoft-edge-beta': 'Edge Beta',
    'Brave-Browser': 'Brave',
    'vivaldi': 'Vivaldi',
    'opera': 'Opera',
}

# 相对 home 的 Chromium profile 根目录。Linux / macOS / Flatpak / Snap 都覆盖。
_CHROMIUM_ROOTS = (
    '.config/google-chrome',
    '.config/google-chrome-beta',
    '.config/google-chrome-unstable',
    '.config/chromium',
    '.config/microsoft-edge',
    '.config/microsoft-edge-beta',
    '.config/BraveSoftware/Brave-Browser',
    '.config/vivaldi',
    '.config/opera',
    'snap/chromium/common/chromium',
    '.var/app/com.google.Chrome/config/google-chrome',
    '.var/app/org.chromium.Chromium/config/chromium',
    '.var/app/com.microsoft.Edge/config/microsoft-edge',
    'Library/Application Support/Google/Chrome',
    'Library/Application Support/Chromium',
    'Library/Application Support/Microsoft Edge',
    'Library/Application Support/BraveSoftware/Brave-Browser',
    'AppData/Local/Google/Chrome/User Data',
    'AppData/Local/Microsoft/Edge/User Data',
    'AppData/Local/Chromium/User Data',
    'AppData/Local/BraveSoftware/Brave-Browser/User Data',
)

# 相对 home 的 Firefox profile 根目录。
_FIREFOX_ROOTS = (
    '.config/mozilla/firefox',                 # NixOS / XDG
    '.mozilla/firefox',
    'snap/firefox/common/.mozilla/firefox',
    '.var/app/org.mozilla.firefox/.mozilla/firefox',
    'Library/Application Support/Firefox',
    'AppData/Roaming/Mozilla/Firefox',
)


def _expand(p):
    """展开 ~ 与 Windows 环境变量（%APPDATA% / %LOCALAPPDATA%）。"""
    return os.path.expanduser(os.path.expandvars(p))


def _current_user():
    if pwd is None:
        return os.environ.get('USER') or os.environ.get('USERNAME') or ''
    try:
        return pwd.getpwuid(os.getuid()).pw_name
    except Exception:
        return os.environ.get('USER') or ''


def _home_entries():
    """返回 [(home, user)]。

    正常桌面进程只看自己的 home；以 root 跑助手时额外扫描普通用户，
    这样从 root 启动的 GPUI 工作台也能读取桌面用户已登录的浏览器 profile。
    """
    out = []
    seen = set()

    def add(home, user=''):
        if not home:
            return
        home = os.path.abspath(_expand(home))
        if not os.path.isdir(home):
            return
        key = os.path.realpath(home)
        if key in seen:
            return
        seen.add(key)
        out.append((home, user))

    add(os.path.expanduser('~'), _current_user())

    raw = os.environ.get('BAS_BROWSER_HOME') or ''
    for home in raw.split(os.pathsep):
        add(home.strip(), '')

    if pwd is not None and hasattr(os, 'geteuid') and os.geteuid() == 0:
        for pw in pwd.getpwall():
            if pw.pw_uid >= 1000 and pw.pw_dir:
                add(pw.pw_dir, pw.pw_name)

    return out


def _user_suffix(user):
    """仅在扫描到非当前用户时给 profile 加用户名，避免同名的 Default 混淆。"""
    if not user or user == _current_user():
        return ''
    return ' · ' + user


def _firefox():
    out = []
    for home, user in _home_entries():
        for rel in _FIREFOX_ROOTS:
            root = os.path.join(home, rel)
            ini = os.path.join(root, 'profiles.ini')
            if not os.path.exists(ini):
                continue
            cp = configparser.ConfigParser(interpolation=None)
            try:
                cp.read(ini, encoding='utf-8')
            except Exception:
                continue
            for sec in cp.sections():
                if not sec.startswith('Profile'):
                    continue
                p = cp.get(sec, 'Path', fallback='')
                if not p:
                    continue
                if cp.get(sec, 'IsRelative', fallback='1') in ('1', 'true', 'True'):
                    p = os.path.join(root, p)
                db = os.path.join(p, 'cookies.sqlite')
                if os.path.exists(db):
                    name = cp.get(sec, 'Name', fallback=os.path.basename(p))
                    out.append({
                        'browser': 'firefox',
                        'label': 'Firefox · ' + name + _user_suffix(user),
                        'path': db,
                    })
    return out


def _chromium():
    out = []
    for home, user in _home_entries():
        for rel in _CHROMIUM_ROOTS:
            root = os.path.join(home, rel)
            if not os.path.isdir(root):
                continue
            # 支持 root/Default/Cookies、root/Default/Network/Cookies、root/Cookies 三种布局。
            candidates = []
            candidates += glob.glob(os.path.join(root, '*', 'Cookies'))
            candidates += glob.glob(os.path.join(root, '*', 'Network', 'Cookies'))
            candidates.append(os.path.join(root, 'Cookies'))
            for db in sorted(set(candidates)):
                if not os.path.isfile(db):
                    continue
                prof = os.path.basename(os.path.dirname(db))
                if prof == 'Network':
                    prof = os.path.basename(os.path.dirname(os.path.dirname(db)))
                if prof in ('', os.path.basename(root)):
                    prof = 'Default'
                name = _CHROMIUM_NAMES.get(os.path.basename(root), os.path.basename(root))
                out.append({
                    'browser': 'chromium',
                    'label': name + ' · ' + prof + _user_suffix(user),
                    'path': db,
                })
    return out


def profiles():
    seen, out = set(), []
    for p in _firefox() + _chromium():
        key = os.path.realpath(p['path'])
        if key in seen:
            continue
        seen.add(key)
        out.append(p)
    return out


def resolve_path(path):
    """安全校验：只接受 profiles() 枚举到的 cookie 库路径，挡任意文件读取。

    返回真实绝对路径（realpath）；不在白名单内抛 ValueError。
    """
    want = os.path.realpath(os.path.expanduser(path or ''))
    allowed = {os.path.realpath(p['path']) for p in profiles()}
    if not path or want not in allowed:
        raise ValueError('只允许导入「浏览器登录」面板列出的 cookie 库')
    return want


def _query(db, sql, args=()):
    tmpdir = tempfile.mkdtemp(prefix='bas-ck-')
    tmp = os.path.join(tmpdir, 'cookies.sqlite')
    try:
        shutil.copy2(db, tmp)
        for extra in ('-wal', '-shm'):
            if os.path.exists(db + extra):
                shutil.copy2(db + extra, tmp + extra)
        con = sqlite3.connect(tmp)
        try:
            return con.execute(sql, args).fetchall()
        finally:
            con.close()
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


def _tables(db):
    rows = _query(db, "select name from sqlite_master where type='table'")
    return {r[0] for r in rows}


def _clean_value(value):
    """Chrome 有时把 SESSDATA 里的逗号/星号存成 %2C / %2A，Cookie 头要用原值。"""
    if isinstance(value, bytes):
        value = value.decode('utf-8', 'strict')
    return urllib.parse.unquote(value or '')


# ---------- Chromium v10 / v11 cookie 解密 ----------

def _openssl_aes_cbc_decrypt(key, data):
    exe = shutil.which('openssl')
    if not exe:
        raise ValueError('缺少 openssl，无法解密 Chromium cookie')
    p = subprocess.run(
        [exe, 'enc', '-d', '-aes-128-cbc', '-K', key.hex(),
         '-iv', '20' * 16, '-nopad'],
        input=data, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if p.returncode != 0 or not p.stdout:
        raise ValueError('Chromium cookie 解密失败')
    raw = p.stdout
    # PKCS#7
    pad = raw[-1]
    if 0 < pad <= 16 and raw.endswith(bytes([pad]) * pad):
        raw = raw[:-pad]
    return raw


def _secret_lookup(app):
    """best-effort 读取 libsecret/Secret Service 里的浏览器主密码。"""
    exe = shutil.which('secret-tool')
    if not exe:
        return ''
    try:
        p = subprocess.run(
            [exe, 'lookup', 'application', app],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            timeout=2, text=True,
        )
        return (p.stdout or '').strip() if p.returncode == 0 else ''
    except Exception:
        return ''


_CHROMIUM_KEY_CACHE = None


def _chromium_keys():
    global _CHROMIUM_KEY_CACHE
    if _CHROMIUM_KEY_CACHE is not None:
        return list(_CHROMIUM_KEY_CACHE)
    keys = []
    seen = set()

    def add(password):
        if not password:
            return
        key = hashlib.pbkdf2_hmac('sha1', password.encode('utf-8'),
                                  b'saltysalt', 1, 16)
        if key not in seen:
            seen.add(key)
            keys.append(key)

    add(os.environ.get('BAS_CHROMIUM_PASSWORD') or '')
    for app in ('chrome', 'chromium', 'microsoft-edge', 'brave', 'vivaldi', 'opera'):
        add(_secret_lookup(app))
    # Chromium 在没有可用密钥环时的 Linux 回退密码。
    add('peanuts')
    _CHROMIUM_KEY_CACHE = list(keys)
    return keys


def _plausible_cookie(data):
    if not data or len(data) > 8192:
        return None
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        return None
    if any(ord(c) < 0x20 for c in text):
        return None
    if not any(c.isalnum() for c in text):
        return None
    return text


def _decrypt_chromium_value(enc):
    """解 Chromium 的 v10/v11 cookie。

    新版 Chromium 在密文前加了 32 字节站点绑定信息，AES 明文前面还有 16 字节
    随机前缀；旧版则直接是 AES 密文。两种布局都尝试，按可打印 UTF-8 选值。
    """
    if not enc:
        raise ValueError('空密文')
    if not enc.startswith((b'v10', b'v11')):
        if enc.startswith(b'v20'):
            raise ValueError('Chromium v20 使用应用绑定加密，当前无法离线解密；请用 Firefox 导入')
        raise ValueError('未知 Chromium cookie 加密格式')
    keys = _chromium_keys()
    last_error = None
    for offset, strip in ((35, 16), (35, 0), (3, 0), (3, 32)):
        if len(enc) <= offset:
            continue
        for key in keys:
            try:
                raw = _openssl_aes_cbc_decrypt(key, enc[offset:])
            except ValueError as exc:
                last_error = exc
                continue
            starts = (strip, 0)
            # 16 字节前缀通常是随机 IV；若它本身就是可打印 ASCII，更可能是旧格式
            # 的 cookie 值，优先不裁剪。
            if strip == 16 and len(raw) > 16 and all(32 <= b < 127 for b in raw[:16]):
                starts = (0, 16)
            for start in starts:
                text = _plausible_cookie(raw[start:])
                if text:
                    return text
    raise last_error or ValueError('Chromium cookie 解密失败')


def _read_firefox(db):
    rows = _query(db, "select name, value from moz_cookies "
                      "where host like '%bilibili.com' or host like '%bilibili.cn'")
    d = {}
    for name, value in rows:
        if name in WANT and value:
            d.setdefault(name, _clean_value(value))
    if d.get('SESSDATA'):
        return d, 'firefox'
    if rows:
        raise ValueError('浏览器里有 B 站 cookie，但没有 SESSDATA（可能没登录，或登录态已过期）')
    raise ValueError('这个库里没有 B 站 cookie')


def _read_chromium(db):
    rows = _query(db, "select host_key, name, value, encrypted_value from cookies "
                      "where host_key like '%bilibili.com' or host_key like '%bilibili.cn' "
                      "order by host_key")
    d = {}
    errors = []
    encrypted_seen = False
    for host_key, name, value, enc in rows:
        if name not in WANT or name in d:
            continue
        if value:
            d[name] = _clean_value(value)
            continue
        if not enc:
            continue
        encrypted_seen = True
        try:
            text = _decrypt_chromium_value(enc)
        except ValueError as exc:
            if str(exc) not in errors:
                errors.append(str(exc))
            continue
        if text:
            d[name] = _clean_value(text)
    if d.get('SESSDATA'):
        return d, 'chromium'
    if encrypted_seen:
        detail = errors[0] if errors else '没有可解密的 cookie'
        raise ValueError('Chromium 系 cookie 已加密，自动解密失败（%s）；'
                         '请在同一用户会话运行助手，或用 Firefox 登录' % detail)
    if rows:
        raise ValueError('浏览器里有 B 站 cookie，但没有 SESSDATA（可能没登录，或登录态已过期）')
    raise ValueError('这个库里没有 B 站 cookie')


def read_cookies(path):
    """返回 (cookies_dict, note)。失败抛 ValueError。"""
    if not os.path.exists(path):
        raise ValueError('找不到这个 cookie 库：%s' % path)
    try:
        tables = _tables(path)
    except sqlite3.DatabaseError as exc:
        raise ValueError('读不了这个 cookie 库：%s' % exc)
    if 'moz_cookies' in tables:
        return _read_firefox(path)
    if 'cookies' in tables:
        return _read_chromium(path)
    raise ValueError('不是 Firefox / Chromium 的 cookie 库')

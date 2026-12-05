# -*- coding: utf-8 -*-
"""B 站接口：扫码登录、稿件解析、弹幕发送/删除。全部走注入的 cookie，不落盘。"""
import json
import re
import time
import urllib.parse
import zlib
import urllib.request

from .config import UA

API = 'https://api.bilibili.com'
REFERER = 'https://www.bilibili.com/'
_VIEW_CACHE = {}
_VIEW_CACHE_MAX = 128        # 稿件解析缓存上限，超出按最旧淘汰


def _headers(cookies, referer=REFERER, post=False):
    h = {'User-Agent': UA, 'Referer': referer}
    if cookies:
        h['Cookie'] = '; '.join('%s=%s' % (k, v) for k, v in cookies.items() if v)
    if post:
        h['Origin'] = 'https://www.bilibili.com'
        h['Content-Type'] = 'application/x-www-form-urlencoded'
    return h


def get(url, cookies=None, referer=REFERER, timeout=20):
    req = urllib.request.Request(url, headers=_headers(cookies, referer))
    return json.loads(urllib.request.urlopen(req, timeout=timeout).read().decode())


def post(url, params, cookies, referer, timeout=30):
    body = urllib.parse.urlencode(params).encode()
    req = urllib.request.Request(url, data=body, headers=_headers(cookies, referer, post=True))
    return json.loads(urllib.request.urlopen(req, timeout=timeout).read().decode())


# ---------- 扫码登录 ----------
def qr_generate():
    """拿登录二维码：返回 (qrcode_key, 二维码内容 URL)。"""
    r = get('https://passport.bilibili.com/x/passport-login/web/qrcode/generate?source=main-fe-header')
    if r.get('code') != 0:
        raise ValueError('取二维码失败：%s %s' % (r.get('code'), r.get('message', '')))
    d = r.get('data') or {}
    return d.get('qrcode_key'), d.get('url')


def qr_poll(key):
    """轮询扫码状态：waiting / scanned / expired / ok。ok 时返回 cookie 字典。"""
    q = urllib.parse.urlencode({'qrcode_key': key, 'source': 'main-fe-header'})
    r = get('https://passport.bilibili.com/x/passport-login/web/qrcode/poll?' + q)
    d = r.get('data') or {}
    code = d.get('code')
    if code == 0:
        return {'state': 'ok', 'cookies': cookies_from_callback(d.get('url') or '')}
    if code == 86101:
        return {'state': 'waiting'}
    if code == 86090:
        return {'state': 'scanned'}
    if code == 86038:
        return {'state': 'expired'}
    return {'state': 'waiting', 'code': code, 'message': d.get('message') or r.get('message')}


def cookies_from_callback(url):
    """登录成功回调 URL 里的 query 就是 cookie：SESSDATA / bili_jct / DedeUserID …"""
    q = urllib.parse.urlparse(url).query
    kv = urllib.parse.parse_qs(q)
    out = {}
    for k in ('SESSDATA', 'bili_jct', 'DedeUserID', 'DedeUserID__ckMd5', 'sid'):
        if kv.get(k):
            out[k] = kv[k][0]
    return out


def buvid3():
    """无 cookie 也能拿的浏览器指纹 cookie，发弹幕时带上更稳。"""
    try:
        d = get(API + '/x/frontend/finger/spi').get('data') or {}
        return d.get('b_3') or ''
    except Exception:
        return ''


# ---------- 账号 ----------
def nav(cookies):
    d = (get(API + '/x/web-interface/nav', cookies).get('data') or {})
    return {'isLogin': bool(d.get('isLogin')), 'uname': d.get('uname'),
            'mid': d.get('mid'), 'face': d.get('face')}


# ---------- 稿件 ----------
def resolve_manuscript(bvid, cookies=None):
    bvid = (bvid or '').strip()
    if not re.fullmatch(r'BV[0-9A-Za-z]{10}', bvid):
        raise ValueError('BV 号格式不对，应该像 BV1KQns6TEJG')
    hit = _VIEW_CACHE.get(bvid)
    if hit and time.time() - hit['at'] < 300:
        return hit['data']
    # 顺带清理过期项 + 容量上限（O(n) 但 n<=128，可忽略）
    now = time.time()
    for k in [k for k, v in _VIEW_CACHE.items() if now - v['at'] >= 300]:
        _VIEW_CACHE.pop(k, None)
    if len(_VIEW_CACHE) >= _VIEW_CACHE_MAX:
        _VIEW_CACHE.pop(min(_VIEW_CACHE, key=lambda k: _VIEW_CACHE[k]['at']), None)
    r = get(API + '/x/web-interface/view?bvid=' + urllib.parse.quote(bvid),
            cookies, 'https://www.bilibili.com/video/%s/' % bvid)
    if r.get('code') != 0:
        raise ValueError('稿件不存在或不可见（code=%s %s）' % (r.get('code'), r.get('message', '')))
    d = r.get('data') or {}
    owner = d.get('owner') or {}
    out = {
        'bvid': d.get('bvid'), 'aid': d.get('aid'), 'cid': d.get('cid'),
        'title': d.get('title'), 'duration': d.get('duration'),
        'owner': {'mid': owner.get('mid'), 'name': owner.get('name')},
        'pages': [{'cid': p.get('cid'), 'page': p.get('page'),
                   'part': p.get('part'), 'duration': p.get('duration')}
                  for p in (d.get('pages') or [])],
    }
    _VIEW_CACHE[bvid] = {'at': time.time(), 'data': out}
    return out


# ---------- 弹幕 ----------
def dm_send(cid, bvid, progress, text, cookies):
    referer = 'https://www.bilibili.com/video/%s/' % bvid
    return post(API + '/x/v2/dm/post', {
        'type': 1, 'oid': cid, 'bvid': bvid, 'progress': int(progress),
        'mode': 9, 'fontsize': 25, 'color': 16777215, 'pool': 2, 'plat': 1,
        'rnd': int(time.time()), 'csrf': cookies.get('bili_jct', ''), 'msg': text,
    }, cookies, referer)


def dm_state(cid, dmids, state, cookies):
    return post(API + '/x/v2/dm/edit/state', {
        'type': 1, 'oid': cid, 'dmids': ','.join(str(x) for x in dmids),
        'state': int(state), 'csrf': cookies.get('bili_jct', ''),
    }, cookies, 'https://www.bilibili.com/')


def dm_recall(cid, dmids, cookies):
    return post(API + '/x/dm/recall', {
        'cid': cid, 'dmids': ','.join(str(x) for x in dmids),
        'csrf': cookies.get('bili_jct', ''),
    }, cookies, 'https://www.bilibili.com/')



# ---------- 回读：把服务端存下来的弹幕抓回来（验尺寸/截断） ----------


def dm_list(cid, cookies=None):
    """拉整个弹幕池（list.so 是 deflate 压的 XML），返回 [{p, mode, text, dmid}]。"""
    cid = int(cid)  # 强制数字，挡住 cid 注入额外查询参数
    url = API + '/x/v1/dm/list.so?oid=%s' % cid
    req = urllib.request.Request(url, headers=_headers(cookies, REFERER))
    raw = urllib.request.urlopen(req, timeout=30).read()
    for dec in (lambda b: zlib.decompress(b, -15), lambda b: zlib.decompress(b),
                lambda b: zlib.decompress(b, 15)):
        try:
            xml = dec(raw).decode('utf-8', 'replace'); break
        except Exception:
            xml = None
    if xml is None:
        xml = raw.decode('utf-8', 'replace')
    out = []
    for m in re.finditer(r'<d p="([^"]*)"[^>]*>(.*?)</d>', xml, re.S):
        p = m.group(1).split(',')
        if len(p) < 4:
            continue
        txt = m.group(2)
        if '%' in txt and re.search(r'%[0-9A-Fa-f]{2}', txt):
            try:
                txt = urllib.parse.unquote(txt)
            except Exception:
                pass
        out.append({'progress': int(p[0]), 'mode': int(p[1]), 'text': txt,
                    'dmid': int(p[7]) if len(p) > 7 and p[7].isdigit() else 0})
    return out

# -*- coding: utf-8 -*-
"""发送队列：按 GAP 秒限频，一条一条发；服务端强制间隔，失败可重试。

性能：发送记录在进程内缓存，仅在追加时增量落盘（避免每读一次 O(n) 全量解析+重写）。
"""
import json
import threading
import time
import uuid

from . import bili
from .auth import SESSION
from .config import DRY, GAP, SENT_LOG

_LOG_LOCK = threading.Lock()
_LOG_CACHE = None          # 进程内缓存，首次访问时懒加载
MAX_JOBS = 20              # 只保留最近 N 个任务快照，防止长时间运行内存增长
MAX_LOG_ROWS = 5000


def _load_log():
    global _LOG_CACHE
    if _LOG_CACHE is not None:
        return _LOG_CACHE
    rows = []
    if SENT_LOG.exists():
        try:
            rows = json.loads(SENT_LOG.read_text(encoding='utf-8'))
        except Exception:
            rows = []
    _LOG_CACHE = rows
    return _LOG_CACHE


def get_log():
    with _LOG_LOCK:
        return list(_load_log())


def append_log(row):
    with _LOG_LOCK:
        rows = _load_log()
        rows.append(row)
        if len(rows) > MAX_LOG_ROWS:
            del rows[:len(rows) - MAX_LOG_ROWS]
        SENT_LOG.parent.mkdir(parents=True, exist_ok=True)
        SENT_LOG.write_text(json.dumps(rows, ensure_ascii=False, indent=1), encoding='utf-8')


class Job:
    def __init__(self, items, bvid, cid, title=''):
        self.bvid, self.cid, self.title = bvid, cid, title
        self.id = uuid.uuid4().hex[:8]
        self.items = [{'i': it['i'], 'progress': int(it['progress']), 'name': it.get('name', ''),
                       'state': 'pending', 'dmid': None, 'error': ''} for it in items]
        self.state = 'running'
        self.stop_flag = False
        self.next_at = 0.0
        self.started = time.time()
        self.lock = threading.Lock()
        self.thread = threading.Thread(target=self.run, daemon=True)

    def start(self):
        self.thread.start()
        return self

    def snapshot(self):
        with self.lock:
            now = time.time()
            pending = [x for x in self.items if x['state'] == 'pending']
            return {
                'job': self.id, 'state': self.state, 'dry': DRY,
                'bvid': self.bvid, 'cid': self.cid, 'title': self.title,
                'count': len(self.items),
                'done': sum(1 for x in self.items if x['state'] == 'ok'),
                'failed': sum(1 for x in self.items if x['state'] == 'failed'),
                'nextIn': max(0, round(self.next_at - now, 1)) if pending and self.state == 'running' else 0,
                'items': [{k: v for k, v in x.items() if not k.startswith('_')} for x in self.items],
            }

    def _wait(self, seconds):
        """可被 stop_flag 打断的等待（最长 0.5s 检查一次），让「停止」立即生效。"""
        end = time.time() + seconds
        while not self.stop_flag and time.time() < end:
            time.sleep(min(0.5, end - time.time()))

    def run(self):
        for it in self.items:
            if self.stop_flag:
                self.state = 'stopped'
                return
            wait = self.next_at - time.time()
            if wait > 0:
                self._wait(wait)
            if self.stop_flag:
                self.state = 'stopped'
                return
            with self.lock:
                it['state'] = 'sending'
            if not self.send_one(it):
                with self.lock:
                    it['state'] = 'failed'
            self.next_at = time.time() + GAP
        self.state = 'done'

    def send_one(self, it):
        msg = it.get('_text', '')
        for _ in range(4):
            if self.stop_flag:
                self.state = 'stopped'
                return False
            try:
                if DRY:
                    time.sleep(0.2)
                    r = {'code': 0, 'data': {'dmid': 'dry-%s-%s' % (self.id, it['i']), 'visible': True}}
                else:
                    r = bili.dm_send(self.cid, self.bvid, it['progress'], msg, SESSION.header_cookies())
            except Exception as e:
                r = {'code': -1, 'message': str(e)}
            code = r.get('code')
            print('[%s] #%s progress=%sms code=%s %s' % (
                time.strftime('%H:%M:%S'), it['i'], it['progress'], code, r.get('message', '')), flush=True)
            if code == 0:
                data = r.get('data') or {}
                dmid, visible = data.get('dmid'), data.get('visible')
                with self.lock:
                    it['state'] = 'ok'
                    it['dmid'] = dmid
                    it['visible'] = visible
                if visible is False:
                    print('    警告：dmid %s visible=false（服务端收下但没放出，可能在审核）' % dmid, flush=True)
                append_log({'i': it['i'], 'progress': it['progress'], 'name': it.get('name', ''),
                            'dmid': dmid, 'visible': visible, 'at': int(time.time()), 'dry': DRY,
                            'bvid': self.bvid, 'cid': self.cid})
                return True
            with self.lock:
                it['error'] = '%s %s' % (code, r.get('message', ''))
            if code == 36703:            # 频率过快：等一轮再重试
                time.sleep(80)
                continue
            return False
        return False


JOBS = {}
CURRENT = {'job': None}

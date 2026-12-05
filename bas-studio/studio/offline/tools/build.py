#!/usr/bin/env python3
"""Build or byte-verify the explicit offline release allowlist."""
import argparse
import base64
import hashlib
import io
import json
from pathlib import Path
import re
import sys
import zipfile

HERE = Path(__file__).resolve().parents[1]
VENDOR = HERE.parents[2] / 'studio' / 'vendor'
VERSION = '1.0.0'
PACKS = (
    ('math', 'formula'), ('math', 'function-plot'), ('math', 'epicycles'),
    ('scene', 'particles'), ('scene', 'scenes'), ('scene', 'stg'),
    ('media', 'image-gif'), ('media', 'terminal'), ('media', 'motion'), ('media', 'subtitle-fx'),
)
COPY_MODEL = 'plugins/media/subtitle-fx/model.js'
SCRIPTS = (
    'editor/bas-core.js', 'project/zip.js', 'project/project.js',
    'plugin-host/host.js', 'editor/preview.js', COPY_MODEL, 'editor/copy-tools.js',
    'publish/publish.js', 'editor/studio.js',
)
SAMPLE = 'release/示例项目.zip'


def text(base, relative):
    path = base / relative
    if not path.resolve().is_relative_to(base.resolve()) or not path.is_file():
        raise ValueError(f'not an allowlisted file: {path}')
    return path.read_text(encoding='utf-8')


def json_bytes(data):
    return (json.dumps(data, ensure_ascii=False, indent=2) + '\n').encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def zip_bytes(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', compression=zipfile.ZIP_STORED) as z:
        for name, data in files.items():
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.external_attr = 0o100644 << 16
            z.writestr(info, data)
    return out.getvalue()


def manifest(category, plugin):
    path = f'plugins/{category}/{plugin}/plugin.json'
    m = json.loads(text(HERE, path))
    fields = m.get('fields', [])
    if (set(m) != {'schema','id','name','category','version','engine','entry','fields'}
            or m['schema'] != 1 or (m['id'], m['category']) != (plugin, category)
            or m['entry'] != 'entry.js' or not re.fullmatch(r'\d+\.\d+\.\d+', m['version'])
            or not tuple(map(int, m['engine']['min'].split('.'))) <= (1, 0, 0) < tuple(map(int, m['engine']['maxExclusive'].split('.')))):
        raise ValueError(f'unsupported declaration: {path}')
    keys = set()
    for f in fields:
        k, t = f['key'], f['type']
        if (k in keys or not re.fullmatch(r'[a-z][a-zA-Z0-9]{0,39}', k)
                or re.search(r'token|cookie|credential|password|secret|sessdata|bilijct|authorization', k, re.I)
                or t not in {'text','textarea','number','color','select','boolean','file'} or not f['label']):
            raise ValueError(f'invalid field in {path}: {k}')
        keys.add(k)
        d = f.get('default')
        if (t == 'number' and not f['min'] <= d <= f['max']
                or t == 'select' and d not in dict(f['options'])
                or t == 'color' and not re.fullmatch(r'#[\da-fA-F]{6}', d)
                or t == 'boolean' and type(d) is not bool
                or t in {'text','textarea'} and (not isinstance(d, str) or len(d) > f.get('maxLength', 8192))):
            raise ValueError(f'invalid field default in {path}: {k}')
    return m


def sample():
    generated = '2026-11-19T19:00:00+08:00'
    title = '月下 示例'
    root = generated.replace(':', '-').replace('T', '_') + ' ' + title
    meta = {'schema': 1, 'video': {'id': 'synthetic-video', 'part': 1, 'title': title},
            'generatedAt': generated, 'editorVersion': VERSION, 'plugins': [],
            'materials': [], 'randomSeed': 0, 'tier': 'legacy'}
    first = ('def text p1 { content = "○" fontSize = 16% x = 48% y = 48% anchorX = 0.5 anchorY = 0.5 color = 0x99ddbb alpha = 0.8 }\n'
             'def text c1 { content = "月" fontSize = 3% x = 46% y = 0% parent = "p1" color = 0xffe098 }\n'
             'set p1 { x = 48% y = 48% rotateZ = 90 } 3200ms\nset c1 {} 3200ms\n')
    text_cue = lambda words, color, span: (f'def text t1 {{ content = "{words}" fontSize = 4% x = 50% y = 66% anchorX = 0.5 '
                                           f'anchorY = 0.5 color = 0x{color} }}\nset t1 {{}} {span}ms\n')
    scenes = [(7200, 3200, 2, first), (0, 2800, 1, text_cue('离线 · 月下示例', 'd9fae5', 2800)),
              (4000, 2200, 1, text_cue('发送顺序不等于播放时刻', 'fff0c9', 2200))]
    files = {f'{root}/project.json': json_bytes(meta)}
    entries = []
    for i, (at, duration, count, bas) in enumerate(scenes, 1):
        filename, b = f'bas/{i:03}.bas', bas.encode()
        entries.append(dict(sendOrder=i, playAtMs=at, path=filename, utf8Bytes=len(b), objectCount=count,
                            durationMs=duration, sha256=sha(b), status='pending'))
        files[f'{root}/{filename}'] = b
    files[f'{root}/publish-plan.json'] = json_bytes(dict(schema=1, entries=entries))
    return zip_bytes(files)


def release():
    out, registry = {}, {}
    kit = text(HERE, 'plugins/kit.js')
    for category, plugin in PACKS:
        m = manifest(category, plugin)
        source = text(HERE, f'plugins/{category}/{plugin}/entry.js')
        if not re.search(r'\b(?:async\s+)?function generate\(', source):
            raise ValueError(f'no uniform entry: {plugin}')
        scripts = [kit, text(HERE, COPY_MODEL), source] if plugin == 'subtitle-fx' else [kit, source]
        package = zip_bytes({'plugin.json': json_bytes(m), 'entry.js': '\n'.join(scripts).encode()})
        out[f'release/plugins/{plugin}.basplugin'] = package
        registry[plugin] = {'sha256': sha(package), 'decl': m}
    out[SAMPLE] = sample()
    out['release/manifest.json'] = json_bytes({'schema': 1, 'version': VERSION, 'plugins': [
        {k: value['decl'][k] for k in ('id','name','version','category')} |
        {'path': 'plugins/' + plugin + '.basplugin', 'sha256': value['sha256']} for plugin, value in registry.items()],
        'sample': {'path': Path(SAMPLE).name, 'sha256': sha(out[SAMPLE])}})
    js = '\n;\n'.join([text(VENDOR, 'jquery.min.js'), text(VENDOR, 'bas.js'),
                       'globalThis.STUDIO_RELEASE=Object.freeze(' + json.dumps(registry, ensure_ascii=True, separators=(',', ':')) + ');',
                       *(text(HERE, script) for script in SCRIPTS)])
    if re.search(r'</script', js, re.I):
        raise ValueError('unsafe closing script delimiter')
    js = "if (document.documentElement.dataset.publishBridge !== 'true') {\n" + js + '\n}'
    boot = text(HERE, 'publish/bridge.js')
    fingerprints = ' '.join("'sha256-" + base64.b64encode(hashlib.sha256(src.encode()).digest()).decode('ascii') + "'" for src in (boot, js))
    csp = (f"default-src 'none'; script-src {fingerprints}; style-src 'unsafe-inline'; worker-src blob:; frame-src file:; "
           "connect-src http://127.0.0.1:8767; img-src blob:; media-src blob:; object-src 'none'; "
           "base-uri 'none'; form-action 'none'")
    shell = text(HERE, 'editor/shell.html')
    page = shell.replace('@@CSP@@', csp).replace('@@BOOT@@', boot).replace('@@CSS@@', text(HERE, 'editor/studio.css')).replace('@@JS@@', js)
    if re.search(r'<script\s+src\b|<link\s+href\b', page, re.I) or js.count('function generate({params:'):
        raise ValueError('external resource or effect code in core HTML')
    out['BAS-Studio.html'] = page.encode()
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='recompute and compare all release files without rewriting them')
    args = parser.parse_args()
    files = release()
    if args.check:
        mismatch = [name for name, data in files.items() if not (HERE/name).is_file() or (HERE/name).read_bytes() != data]
        stale = sorted(p.relative_to(HERE).as_posix() for p in (HERE/'release').rglob('*') if p.is_file() and p.relative_to(HERE).as_posix() not in files)
        if mismatch or stale:
            print('FAIL: ' + ', '.join(mismatch + stale), file=sys.stderr)
            return 1
    else:
        for name, data in files.items():
            dest = HERE/name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
    print(('Verified' if args.check else 'Built') + f' BAS-Studio.html ({len(files["BAS-Studio.html"])} bytes), {len(PACKS)} plugin packages, release manifest, and {Path(SAMPLE).name}')
    return 0


if __name__ == '__main__':
    sys.exit(main())

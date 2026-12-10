#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="${VERSION:-0.3.0}"
ARCH="${ARCH:-$(dpkg --print-architecture)}"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
DEB_FILE="$OUT_DIR/bas-workbench_${VERSION}_${ARCH}.deb"
GUI_BIN="$ROOT_DIR/gui/target/release/bas-workbench"
ICON_SIZES=(16 24 32 48 64 128 256 512)

for tool in dpkg-deb desktop-file-validate python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "缺少构建工具：$tool" >&2; exit 1; }
done
test -x "$GUI_BIN" || { echo "缺少 GUI 二进制：$GUI_BIN（先 cd gui && cargo build --release --locked）" >&2; exit 1; }
test -f "$ROOT_DIR/modules/index.json" || { echo "缺少 modules/index.json" >&2; exit 1; }

python3 - "$ROOT_DIR" <<'PY'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
index = json.loads((root / 'modules/index.json').read_text())
presets = 0
for name in index['modules']:
    manifest = json.loads((root / 'modules' / name / 'module.json').read_text())
    if name != 'fly-danmaku':
        count = len(manifest['panel']['actions'])
        assert count in (15, 40), (name, count)
        presets += count
    assert (root / 'modules' / name / manifest['executable']).is_file(), name
assert len(index['modules']) == 37, len(index['modules'])
assert len(set(index['modules'])) == 37, index['modules']
assert presets == 1040, presets
print(f"verified {len(index['modules'])} modules, {presets} preset actions")
PY

STAGE_DIR="$(mktemp -d)"
chmod 755 "$STAGE_DIR"
cleanup() { rm -rf "$STAGE_DIR"; }
trap cleanup EXIT

install -Dm755 "$GUI_BIN" "$STAGE_DIR/opt/bas-workbench/gui/bas-workbench"
install -Dm644 "$ROOT_DIR/gui/README.md" "$STAGE_DIR/opt/bas-workbench/gui/README.md"
install -Dm644 "$ROOT_DIR/gui/VERIFY.md" "$STAGE_DIR/opt/bas-workbench/gui/VERIFY.md"
install -Dm644 "$ROOT_DIR/gui/MONET-DESIGN.md" "$STAGE_DIR/opt/bas-workbench/gui/MONET-DESIGN.md"
install -Dm755 "$ROOT_DIR/run.py" "$STAGE_DIR/opt/bas-workbench/run.py"
install -Dm644 "$ROOT_DIR/README.md" "$STAGE_DIR/opt/bas-workbench/README.md"
install -Dm644 "$ROOT_DIR/BAS-MOON-README.md" "$STAGE_DIR/opt/bas-workbench/BAS-MOON-README.md"
install -Dm644 "$ROOT_DIR/rust/demo.bas" "$STAGE_DIR/opt/bas-workbench/rust/demo.bas"
install -Dm644 "$ROOT_DIR/rust/README.md" "$STAGE_DIR/opt/bas-workbench/rust/README.md"

mkdir -p "$STAGE_DIR/opt/bas-workbench/server"
cp -a "$ROOT_DIR/server/." "$STAGE_DIR/opt/bas-workbench/server/"
find "$STAGE_DIR/opt/bas-workbench/server" -type d -name __pycache__ -prune -exec rm -rf {} +
mkdir -p "$STAGE_DIR/opt/bas-workbench/modules"
cp "$ROOT_DIR/modules/index.json" "$ROOT_DIR/modules/README.md" "$ROOT_DIR/modules/PRESETS.md" "$STAGE_DIR/opt/bas-workbench/modules/"
python3 - "$ROOT_DIR" "$STAGE_DIR/opt/bas-workbench/modules" <<'PY'
import json, shutil, sys
from pathlib import Path
root, dest = Path(sys.argv[1]), Path(sys.argv[2])
for name in json.loads((root / 'modules/index.json').read_text())['modules']:
    src = root / 'modules' / name
    manifest = json.loads((src / 'module.json').read_text())
    target = dest / name
    (target / 'target' / 'release').mkdir(parents=True, exist_ok=True)
    shutil.copy2(src / 'module.json', target / 'module.json')
    shutil.copy2(src / manifest['executable'], target / manifest['executable'])
PY

mkdir -p "$STAGE_DIR/opt/bas-workbench/bas-studio/studio"
cp -a "$ROOT_DIR/bas-studio/studio/offline" "$STAGE_DIR/opt/bas-workbench/bas-studio/studio/"
mkdir -p "$STAGE_DIR/opt/bas-workbench/gui/assets"
cp -a "$ROOT_DIR/gui/assets/." "$STAGE_DIR/opt/bas-workbench/gui/assets/"

install -Dm755 /dev/stdin "$STAGE_DIR/usr/bin/bas-workbench" <<'LAUNCHER'
#!/bin/sh
export BAS_ROOT=/opt/bas-workbench
if command -v python3 >/dev/null 2>&1; then
    (cd "$BAS_ROOT" && python3 run.py start >/dev/null 2>&1 &) || true
fi
exec /opt/bas-workbench/gui/bas-workbench "$@"
LAUNCHER
chmod 755 "$STAGE_DIR/usr/bin/bas-workbench"
install -Dm755 "$ROOT_DIR/packaging/postinst" "$STAGE_DIR/DEBIAN/postinst"

install -Dm644 "$ROOT_DIR/packaging/bas-workbench.desktop" "$STAGE_DIR/usr/share/applications/bas-workbench.desktop"
install -Dm644 "$ROOT_DIR/packaging/bas-workbench.svg" "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps/bas-workbench.svg"
for size in "${ICON_SIZES[@]}"; do
    install -Dm644 "$ROOT_DIR/packaging/icons/bas-workbench-${size}.png" \
        "$STAGE_DIR/usr/share/icons/hicolor/${size}x${size}/apps/bas-workbench.png"
done
install -Dm644 "$ROOT_DIR/packaging/copyright" "$STAGE_DIR/usr/share/doc/bas-workbench/copyright"
install -Dm644 "$ROOT_DIR/modules/PRESETS.md" "$STAGE_DIR/usr/share/doc/bas-workbench/PRESETS.md"
install -Dm644 "$ROOT_DIR/RELEASE-NOTES.md" "$STAGE_DIR/usr/share/doc/bas-workbench/RELEASE-NOTES.md"
install -Dm644 "$ROOT_DIR/gui/assets/visual-editor.png" "$STAGE_DIR/usr/share/doc/bas-workbench/visual-editor.png"
gzip -9n -c "$ROOT_DIR/packaging/changelog" > "$STAGE_DIR/usr/share/doc/bas-workbench/changelog.Debian.gz"
chmod 644 "$STAGE_DIR/usr/share/doc/bas-workbench/changelog.Debian.gz"

mkdir -p "$STAGE_DIR/DEBIAN"
INSTALLED_SIZE="$(du -sk "$STAGE_DIR/usr" "$STAGE_DIR/opt" | awk '{s+=$1} END {print s}')"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@ARCH@/$ARCH/g" -e "s/@INSTALLED_SIZE@/$INSTALLED_SIZE/g" \
    "$ROOT_DIR/packaging/control.in" > "$STAGE_DIR/DEBIAN/control"
chmod 644 "$STAGE_DIR/DEBIAN/control"
(
    cd "$STAGE_DIR"
    find usr opt -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums
)
chmod 644 "$STAGE_DIR/DEBIAN/md5sums"
desktop-file-validate "$ROOT_DIR/packaging/bas-workbench.desktop"

mkdir -p "$OUT_DIR"
rm -f "$DEB_FILE"
dpkg-deb --root-owner-group -Zxz -z9 --build "$STAGE_DIR" "$DEB_FILE" >/dev/null
echo "built $DEB_FILE ($(stat -c '%s' "$DEB_FILE") bytes, installed ${INSTALLED_SIZE} KiB)"

#!/usr/bin/env bash
# BAS Workbench launcher: Xvfb (headless-friendly) + optional local helper.
# Usage:
#   ./run.sh                 # current Wayland/X11 if available, else Xvfb (:99+)
#   ./run.sh screenshot out.png
#   DISPLAY_SERVER=1 ./run.sh  # force current Wayland/X11 session
set -euo pipefail
cd "$(dirname "$0")"

APP=./target/release/bas-workbench
[ -x "$APP" ] || APP=./target/debug/bas-workbench
[ -x "$APP" ] || { echo "请先构建: cargo build --release" >&2; exit 1; }

MODE="${1:-run}"
OUT="${2:-bas-workbench.png}"
XVFB_PID=""
HELPER_PID=""
APP_PID=""

# 每个用户独立目录，避免 A 用户/root 的日志文件把 B 用户挡住。
RUN_DIR="${TMPDIR:-/tmp}/bas-workbench-$(id -u)"
mkdir -p "$RUN_DIR"
chmod 700 "$RUN_DIR" 2>/dev/null || true
XVFB_LOG="$RUN_DIR/xvfb.log"
HELPER_LOG="$RUN_DIR/helper.log"
APP_LOG="$RUN_DIR/app.log"

stop_pid() {
  [ -n "${1:-}" ] || return 0
  kill "$1" 2>/dev/null || true
  for _ in $(seq 1 20); do
    kill -0 "$1" 2>/dev/null || return 0
    sleep 0.05
  done
  kill -9 "$1" 2>/dev/null || true
}

cleanup() {
  set +e
  stop_pid "$APP_PID"
  stop_pid "$HELPER_PID"
  stop_pid "$XVFB_PID"
}
trap cleanup EXIT

pick_display() {
  for n in $(seq 99 120); do
    [ -e "/tmp/.X${n}-lock" ] && continue
    if command -v xset >/dev/null 2>&1; then
      DISPLAY=":${n}" xset q >/dev/null 2>&1 && continue
    fi
    echo ":${n}"
    return 0
  done
  return 1
}

USE_CURRENT=0
if [ "${DISPLAY_SERVER:-0}" = "1" ]; then
  USE_CURRENT=1
elif [ "$MODE" != "screenshot" ] && { [ -n "${WAYLAND_DISPLAY:-}" ] || [ -n "${DISPLAY:-}" ]; }; then
  # 桌面终端直接 ./run.sh 时优先接当前 Wayland/X11，而不是另起不可见的 Xvfb。
  USE_CURRENT=1
fi

if [ "$USE_CURRENT" = "1" ]; then
  # 使用当前图形会话：有 WAYLAND_DISPLAY 时 GPUI 自动选原生 Wayland，
  # 只有 DISPLAY 时才走 X11/Xwayland。
  if [ -z "${WAYLAND_DISPLAY:-}" ] && [ -z "${DISPLAY:-}" ]; then
    echo "图形会话环境未设置：请 export WAYLAND_DISPLAY=wayland-1（或 DISPLAY=:0）" >&2
    exit 1
  fi
else
  command -v Xvfb >/dev/null || { echo "缺少 Xvfb" >&2; exit 1; }
  XVFB_DISPLAY=$(pick_display) || { echo "找不到空闲 X display（试过 :99–:120）" >&2; exit 1; }
  # 无头/截图模式强制 X11，避免误连到桌面 Wayland 后 xdotool/import 抓不到窗口。
  unset WAYLAND_DISPLAY
  Xvfb "$XVFB_DISPLAY" -screen 0 1600x1000x24 -nolisten tcp >"$XVFB_LOG" 2>&1 &
  XVFB_PID=$!
  export DISPLAY="$XVFB_DISPLAY"
  sleep 1
fi
unset ZED_HEADLESS

# 截图/无头演示用 DRY；普通桌面启动默认真实发送，显式 DRY=1 可覆盖。
# 已有助手不会被重启；若它处于 DRY，普通启动会提示而不是静默模拟发送。
if [ "$MODE" = "screenshot" ]; then
  HELPER_DRY=1
  HELPER_GAP="${GAP:-1}"
else
  HELPER_DRY="${DRY:-0}"
  HELPER_GAP="${GAP:-72}"
fi
if ! curl -s --max-time 1 -H 'Host: 127.0.0.1:8767' http://127.0.0.1:8767/ping >/dev/null 2>&1; then
  ( cd .. && exec env DRY="$HELPER_DRY" GAP="$HELPER_GAP" python3 -m server >"$HELPER_LOG" 2>&1 ) &
  HELPER_PID=$!
  sleep 1
elif [ "$MODE" != "screenshot" ]; then
  if curl -s --max-time 1 -H 'Host: 127.0.0.1:8767' http://127.0.0.1:8767/ping 2>/dev/null | grep -q '"dry": true'; then
    echo "注意：现有助手是 DRY 模式（模拟发送）。要真实发送，先执行：python3 run.py stop && python3 run.py start" >&2
  fi
fi

if [ "$MODE" = "screenshot" ]; then
  "$APP" >"$APP_LOG" 2>&1 &
  APP_PID=$!
  for _ in $(seq 1 60); do
    WID=$(xdotool search --name "BAS" 2>/dev/null | head -1 || true)
    [ -n "${WID:-}" ] && break
    sleep 0.5
  done
  if [ -z "${WID:-}" ]; then
    echo "找不到窗口；应用日志：" >&2
    tail -50 "$APP_LOG" >&2
    stop_pid "$APP_PID"
    exit 1
  fi
  sleep 2
  import -display "$DISPLAY" -window "$WID" "$OUT"
  echo "截图: $OUT"
  stop_pid "$APP_PID"
  wait "$APP_PID" 2>/dev/null || true
  APP_PID=""
else
  "$APP"
fi

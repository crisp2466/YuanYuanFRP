#!/usr/bin/env bash
# Builds the Windows setup executable for YuanYuanFRP.
#
#   ./scripts/build-setup.sh [version]
#
# The application itself must be built first (wails3 build), because the setup
# program embeds a compressed copy of bin/yuanyuanfrp.exe.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GO="$ROOT/.tools/go/bin/go.exe"
RSRC="$ROOT/.tools/bin/rsrc.exe"
CONFIG="$ROOT/build/config.yml"
APP="$ROOT/bin/yuanyuanfrp.exe"

DETECTED=""
if [ -f "$CONFIG" ]; then
  DETECTED="$(awk -F'"' '/^[[:space:]]+version:[[:space:]]*"/ { print $2; exit }' "$CONFIG")"
fi
VERSION="${1:-${DETECTED:-1.0.0}}"

if [ ! -x "$GO" ]; then
  echo "找不到 Go 工具链：$GO" >&2
  exit 1
fi

if [ ! -f "$APP" ]; then
  echo "找不到主程序：$APP" >&2
  echo "请先执行 wails3 build 生成 bin/yuanyuanfrp.exe" >&2
  exit 1
fi

mkdir -p "$ROOT/installer/payload" "$ROOT/bin"

echo "==> 压缩主程序"
gzip -9 -c "$APP" > "$ROOT/installer/payload/yuanyuanfrp.exe.gz"

if [ -x "$RSRC" ] && [ -f "$ROOT/build/windows/icon.ico" ]; then
  echo "==> 写入图标与清单"
  "$RSRC" -arch amd64 \
    -manifest "$ROOT/installer/setup.manifest" \
    -ico "$ROOT/build/windows/icon.ico" \
    -o "$ROOT/installer/rsrc.syso"
fi

echo "==> 编译安装程序 v$VERSION"
cd "$ROOT"
"$GO" build -trimpath \
  -ldflags "-H windowsgui -s -w -X main.setupVersion=$VERSION" \
  -o "bin/YuanYuanFRP-Setup-$VERSION.exe" \
  ./installer

ls -lh "bin/YuanYuanFRP-Setup-$VERSION.exe"

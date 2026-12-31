#!/usr/bin/env bash
# Собирает пакеты .deb из packages/. Работает только в Debian 13:
# build-iso.sh запускает этот скрипт внутри сборочной виртуалки.
#   build-packages.sh ПАПКА    куда положить готовые .deb
set -euo pipefail
OUT="$(mkdir -p "${1:?нужна папка для пакетов}" && cd "$1" && pwd)"
SRC="$(cd "$(dirname "$0")/.." && pwd)"

# Собираем в копии, чтобы в репозитории не оставалось мусора
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp -a "$SRC"/{packages,shell,apps,daemon,branding,repo,scripts} "$WORK/"

for control in "$WORK"/packages/*/debian/control; do
  dir="$(dirname "$(dirname "$control")")"
  echo "==> ${dir##*/}"
  # -d: список нужного для сборки проверяет build-iso.sh
  (cd "$dir" && dpkg-buildpackage --build=binary --no-sign -d)
done
rm -f "$OUT"/*.deb
mv "$WORK"/packages/*.deb "$OUT/"

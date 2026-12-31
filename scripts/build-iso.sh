#!/usr/bin/env bash
# Собирает ISO внутри сборочной виртуалки и кладёт его в out/.
#   build-iso.sh         только собрать
#   build-iso.sh --run   собрать и сразу запустить в проверочной виртуалке
# SP_APT_PROXY=http://... - необязательный кэш пакетов APT.
set -euo pipefail
. "$(dirname "$0")/lib.sh"

RUN=no
case "${1:-}" in
  '') ;;
  --run) RUN=yes ;;
  *) die "неизвестный параметр: $1" ;;
esac

"$ROOT/scripts/builder.sh" start
trap '"$ROOT/scripts/builder.sh" stop' EXIT

log "Передаю исходники в виртуалку"
builder_ssh 'rm -rf ~/iso-src ~/src && mkdir ~/src'
tar -C "$ROOT" -cf - iso packages shell apps daemon branding repo scripts | builder_ssh 'tar -C ~/src -xf -'

log "Собираю ISO, журнал: out/build.log"
mkdir -p "$OUT_DIR"
# Кэш скачанных пакетов (cache/) сохраняем, остальное каждый раз собираем заново
if ! builder_ssh "sudo env SP_APT_PROXY='${SP_APT_PROXY:-}' bash -s" > "$OUT_DIR/build.log" 2>&1 <<'EOF'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
# Скачанные библиотеки Rust не скачивать при каждой сборке
export CARGO_HOME=/var/tmp/sp-cargo
if [ -n "$SP_APT_PROXY" ]; then
  echo "Acquire::http::Proxy \"$SP_APT_PROXY\";" > /etc/apt/apt.conf.d/90sp-proxy
  # Образ Debian может обращаться к зеркалам по https, мимо кэша
  find /etc/apt -name '*.sources' -o -name '*.list' | xargs -r sed -i 's|https://|http://|g'
else
  rm -f /etc/apt/apt.conf.d/90sp-proxy
fi
if ! command -v lb >/dev/null || ! command -v dh >/dev/null || ! command -v rsvg-convert >/dev/null || ! command -v cargo >/dev/null; then
  apt-get update
  apt-get install -y --no-install-recommends live-build dpkg-dev debhelper librsvg2-bin cargo rustc
fi
mkdir -p /var/tmp/sp-iso
cd /var/tmp/sp-iso
lb clean
find . -mindepth 1 -maxdepth 1 ! -name cache -exec rm -rf {} +
# Готовая основа в кэше не учитывает изменения в auto/config
rm -rf cache/bootstrap
cp -a ~builder/src/iso/. .
~builder/src/scripts/build-packages.sh config/packages.chroot
# live-build ставит в образ всё, что лежит в этой папке, а Steam ставится по кнопке
rm config/packages.chroot/sp-games_*.deb
# Те же правила выбора версий, что и в готовой системе, нужны уже при сборке
mkdir -p config/archives
cp ~builder/src/packages/sp-base/files/sp-linux.pref config/archives/sp-build.pref.chroot
cp ~builder/src/branding/grub-live.svg config/bootloaders/splash.svg
lb config
lb build
test -s sp-linux-amd64.hybrid.iso
EOF
then
  tail -n 30 "$OUT_DIR/build.log" >&2
  die "сборка не удалась, полный журнал: out/build.log"
fi

ISO="$OUT_DIR/sp-linux-$(date +%Y%m%d-%H%M).iso"
builder_ssh 'cat /var/tmp/sp-iso/sp-linux-amd64.hybrid.iso' > "$ISO.part"
WANT="$(builder_ssh 'sha256sum < /var/tmp/sp-iso/sp-linux-amd64.hybrid.iso')"
[ "$WANT" = "$(sha256sum < "$ISO.part")" ] || die "ISO повредился при копировании"
mv "$ISO.part" "$ISO"
log "Готово: ${ISO#"$ROOT"/} ($(du -h "$ISO" | cut -f1))"

if [ "$RUN" = yes ]; then
  "$ROOT/scripts/builder.sh" stop
  trap - EXIT
  exec "$ROOT/scripts/run-iso.sh" "$ISO"
fi

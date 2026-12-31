#!/usr/bin/env bash
# Делает из готовых пакетов подписанный источник APT: папку, которую можно раздать любым
# веб-сервером или прочитать с диска.
#   make-repo.sh ПАКЕТЫ РЕЗУЛЬТАТ     папка с .deb и куда положить источник
# SP_REPO_KEY=...  каким ключом подписать (по умолчанию ключ «SP Linux», смотри repo/README.md)
# Старые версии пакетов в папке результата остаются: к ним можно вернуться.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
[ $# -eq 2 ] || die "нужны две папки: с пакетами и для результата"
command -v apt-ftparchive >/dev/null || die "нет apt-ftparchive (пакет apt-utils, работает в Debian)"
command -v gpg >/dev/null || die "нет gpg"

DEBS="$(cd "$1" && pwd)"
mkdir -p "$2/pool" "$2/dists/stable/main/binary-amd64"
cd "$2"

for deb in "$DEBS"/*.deb; do
  target="pool/${deb##*/}"
  [ -e "$target" ] || cp "$deb" "$target"
  # Та же версия с другим содержимым: системы, где она уже стоит, не увидят изменений
  cmp -s "$deb" "$target" || die "${deb##*/} уже есть в источнике и отличается. Увеличь версию в debian/changelog"
done

apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
gzip -9nkf dists/stable/main/binary-amd64/Packages
# grep: не включать в список сам Release от прошлого запуска
apt-ftparchive \
  -o APT::FTPArchive::Release::Origin="SP Linux" -o APT::FTPArchive::Release::Label="SP Linux" \
  -o APT::FTPArchive::Release::Suite=stable -o APT::FTPArchive::Release::Codename=stable \
  -o APT::FTPArchive::Release::Architectures=amd64 -o APT::FTPArchive::Release::Components=main \
  release dists/stable | grep -v ' Release$' > Release.new
mv Release.new dists/stable/Release
gpg --batch --yes --local-user "${SP_REPO_KEY:-SP Linux}" --clearsign --output dists/stable/InRelease dists/stable/Release
log "Источник готов: $PWD, пакетов: $(grep -c ^Package: dists/stable/main/binary-amd64/Packages)"

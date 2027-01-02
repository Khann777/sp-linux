#!/bin/sh
# Копия домашней папки с Fedora на другой диск, которую потом откроет SP Linux:
# Настройки, раздел «Копии». На диске создаётся папка SP-backup, остальное не меняется.
#
#   sh fedora-backup.sh /run/media/ИМЯ/ДИСК
#
# Права администратора не нужны. Разделы, загрузчик и система не трогаются.
set -eu

fail() { echo "$*" >&2; exit 1; }
[ $# -eq 1 ] || fail "Укажите папку диска, например: sh fedora-backup.sh /run/media/$(id -un)/ДИСК"
[ "$(id -u)" -ne 0 ] || fail "Запустите без sudo: копируется ваша домашняя папка"
disk=$(realpath -- "$1")
mountpoint -q -- "$disk" || fail "$disk - это не подключённый диск. Откройте его в файловом менеджере и укажите его папку"
[ "$(stat -c %d -- "$disk")" != "$(stat -c %d -- "$HOME")" ] || fail "Это тот же диск, где лежат ваши файлы. Нужен другой"
command -v restic >/dev/null || fail "Нужна программа restic. Поставьте её: sudo dnf install restic"
restic help init | grep -q -- --insecure-no-password || fail "Нужен restic 0.17 или новее, а стоит: $(restic version)"

store=$disk/SP-backup
echo "Копия: $HOME -> $store"
echo "В неё попадут и пароли, сохранённые в программах. Пароль к копии можно не задавать,"
echo "но если зададите, не забудьте его: без него копию не открыть никак."
trap 'stty echo 2>/dev/null || true' EXIT
trap 'exit 130' INT TERM
stty -echo 2>/dev/null || true
printf 'Пароль (Enter - без пароля): '; read -r password || password=
echo
if [ -n "$password" ] && [ ! -f "$store/config" ]; then
    printf 'Ещё раз: '; read -r again; echo
    [ "$password" = "$again" ] || fail "Пароли разные"
fi
stty echo 2>/dev/null || true

run() {
    if [ -n "$password" ]; then RESTIC_PASSWORD=$password restic --repo "$store" "$@"
    else restic --repo "$store" --insecure-no-password "$@"; fi
}

# Что было установлено: в SP Linux пригодится как список, что поставить
list="$HOME/Программы из Fedora.txt"
{
    echo "Программы, поставленные вручную (dnf):"
    dnf repoquery --userinstalled --qf '%{name}\n' 2>/dev/null | sort -u || true
    echo; echo "Программы из Flathub (flatpak):"
    flatpak list --app --columns=application,name 2>/dev/null || true
} > "$list"

mkdir -p -- "$store"
[ -f "$store/config" ] || run init
# Знаки шаблона в имени домашней папки restic понял бы по-своему
home=$(printf '%s' "$HOME" | sed 's/[][*?\\]/\\&/g')
set --
# Тот же список, что в daemon/src/backup.rs
while read -r item; do set -- "$@" "--exclude=$home/$item"; done <<'LIST'
.cache
.local/share/Trash
.local/share/flatpak
.local/share/containers
.local/share/gvfs-metadata
.var/app/*/cache
.var/app/*/.cache
.local/share/Steam/steamapps/common
.local/share/Steam/steamapps/downloading
.local/share/Steam/steamapps/shadercache
.local/share/Steam/steamapps/temp
.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common
.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/shadercache
LIST
code=0
run backup --one-file-system --exclude-caches "$@" -- "$HOME" || code=$?
# 3: копия сделана, но часть файлов прочитать не удалось, они названы выше
[ "$code" -eq 0 ] || [ "$code" -eq 3 ] || fail "Копия не сделана"
echo "Проверяю копию: читаю её целиком"
run check --read-data || fail "Копия повреждена, полагаться на неё нельзя"
[ "$code" -eq 0 ] && echo "Готово: копия целая" || echo "Копия целая, но часть файлов в неё не попала, смотрите список выше"

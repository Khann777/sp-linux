# shellcheck shell=bash
# shellcheck disable=SC2034  # часть переменных нужна только скриптам, которые подключают этот файл
# Общие функции скриптов. Сам по себе не запускается.
# Всё лежит внутри репозитория: .vm/ (диски виртуалок) и out/ (готовые ISO).
# Root не нужен, диски и настройки компьютера скрипты не трогают.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VM_DIR="$ROOT/.vm"
OUT_DIR="$ROOT/out"
SSH_PORT="${SP_SSH_PORT:-2222}"

log() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31mОшибка:\033[0m %s\n' "$*" >&2; exit 1; }

need() {
  local tool missing=()
  for tool in "$@"; do command -v "$tool" >/dev/null || missing+=("$tool"); done
  [ ${#missing[@]} -eq 0 ] || die "не хватает программ: ${missing[*]}. Что поставить, написано в docs/build.md"
}

# KVM - аппаратное ускорение виртуалок. Без него всё работает, но в разы медленнее.
accel_args() {
  if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
    ACCEL=(-accel kvm -cpu host)
  else
    log "KVM недоступен, виртуалка будет работать медленно"
    # Не "-cpu max": без KVM QEMU неточно подражает инструкциям AVX,
    # и программы, которые рисуют процессором (llvmpipe), падают
    ACCEL=(-accel "tcg,thread=multi" -cpu Nehalem)
  fi
}

# Прошивка UEFI для виртуалки: пути в Fedora и Debian/Ubuntu отличаются.
find_ovmf() {
  local pair
  for pair in \
    "/usr/share/edk2/ovmf/OVMF_CODE.fd:/usr/share/edk2/ovmf/OVMF_VARS.fd" \
    "/usr/share/OVMF/OVMF_CODE_4M.fd:/usr/share/OVMF/OVMF_VARS_4M.fd"; do
    if [ -f "${pair%%:*}" ] && [ -f "${pair##*:}" ]; then
      OVMF_CODE="${pair%%:*}" OVMF_VARS="${pair##*:}"
      return
    fi
  done
  die "не найдена прошивка UEFI (пакет edk2-ovmf в Fedora, ovmf в Debian)"
}

builder_ssh() {
  ssh -q -i "$VM_DIR/builder_key" -p "$SSH_PORT" \
    -o UserKnownHostsFile="$VM_DIR/known_hosts" -o StrictHostKeyChecking=accept-new \
    -o IdentitiesOnly=yes -o ConnectTimeout=5 -o ServerAliveInterval=30 \
    builder@127.0.0.1 "$@"
}

newest_iso() {
  local files=("$OUT_DIR"/*.iso)
  [ -f "${files[0]}" ] || die "в out/ нет ISO. Сначала запусти scripts/build-iso.sh"
  # shellcheck disable=SC2012
  ls -t "${files[@]}" | head -n1
}

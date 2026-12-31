#!/usr/bin/env bash
# Запускает ISO в проверочной виртуалке с пустым виртуальным диском.
#   run-iso.sh [файл.iso]   без файла берётся самый новый ISO из out/
#   --bios                  старый способ загрузки вместо UEFI
#   --fresh                 начать с чистого виртуального диска
#   --mouse                 обычная мышь: окно виртуалки её захватывает (отпустить: Ctrl+Alt+G),
#                           зато работает перетаскивание в обзоре столов
#   --test ПАПКА            для test-iso.py: без окна, отдельный временный диск
set -euo pipefail
. "$(dirname "$0")/lib.sh"

FIRMWARE=uefi FRESH=no ISO='' TEST_DIR='' POINTER=usb-tablet
while [ $# -gt 0 ]; do
  case "$1" in
    --bios) FIRMWARE=bios ;;
    --fresh) FRESH=yes ;;
    --mouse) POINTER=usb-mouse ;;
    --test) TEST_DIR="${2:?нужна папка}"; shift ;;
    -*) die "неизвестный параметр: $1" ;;
    *) ISO="$1" ;;
  esac
  shift
done
[ -n "$ISO" ] || ISO="$(newest_iso)"
[ -f "$ISO" ] || die "нет такого файла: $ISO"

need qemu-system-x86_64 qemu-img
DISK_DIR="${TEST_DIR:-$VM_DIR}"
mkdir -p "$DISK_DIR"
[ "$FRESH" = no ] || rm -f "$DISK_DIR/test.qcow2" "$DISK_DIR/test-vars.fd"
[ -f "$DISK_DIR/test.qcow2" ] || qemu-img create -q -f qcow2 "$DISK_DIR/test.qcow2" 40G

accel_args
FW=()
if [ "$FIRMWARE" = uefi ]; then
  find_ovmf
  [ -f "$DISK_DIR/test-vars.fd" ] || cp "$OVMF_VARS" "$DISK_DIR/test-vars.fd"
  FW=(-drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE"
      -drive "if=pflash,format=raw,file=$DISK_DIR/test-vars.fd")
fi

OUTPUT=()
if [ -n "$TEST_DIR" ]; then
  OUTPUT=(-display none -serial "unix:$TEST_DIR/serial,server=on,wait=off"
          -qmp "unix:$TEST_DIR/qmp,server=on,wait=off")
fi

log "Запускаю ${ISO##*/} ($FIRMWARE)"
exec qemu-system-x86_64 -name sp-test -machine q35 "${ACCEL[@]}" \
  -smp "${SP_CPUS:-4}" -m "${SP_TEST_RAM:-4G}" "${FW[@]}" \
  -cdrom "$ISO" -boot order=d,menu=on \
  -drive "file=$DISK_DIR/test.qcow2,if=virtio,format=qcow2" \
  -nic user,model=virtio-net-pci -device virtio-vga -usb -device "$POINTER" "${OUTPUT[@]}"

#!/usr/bin/env bash
# Сборочная виртуалка с Debian 13.
#   builder.sh start    создать (в первый раз) и запустить
#   builder.sh stop     выключить
#   builder.sh ssh ...  зайти внутрь или выполнить команду
#   builder.sh delete   удалить её диск; следующая сборка создаст всё заново
set -euo pipefail
. "$(dirname "$0")/lib.sh"

IMAGE_URL="https://cloud.debian.org/images/cloud/trixie/latest"
IMAGE="debian-13-genericcloud-amd64.qcow2"
PIDFILE="$VM_DIR/builder.pid"

running() { [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; }

create() {
  need curl sha512sum qemu-img ssh-keygen
  mkdir -p "$VM_DIR/seed"
  if [ ! -f "$VM_DIR/$IMAGE" ]; then
    log "Скачиваю официальный образ Debian 13"
    curl -fL --retry 3 -o "$VM_DIR/$IMAGE.part" "$IMAGE_URL/$IMAGE"
    curl -fsSL --retry 3 -o "$VM_DIR/SHA512SUMS" "$IMAGE_URL/SHA512SUMS"
    local want got
    want="$(awk -v f="$IMAGE" '$2 == f {print $1}' "$VM_DIR/SHA512SUMS")"
    got="$(sha512sum "$VM_DIR/$IMAGE.part" | cut -d' ' -f1)"
    if [ -z "$want" ] || [ "$want" != "$got" ]; then die "контрольная сумма образа не совпала"; fi
    mv "$VM_DIR/$IMAGE.part" "$VM_DIR/$IMAGE"
  fi
  [ -f "$VM_DIR/builder_key" ] || ssh-keygen -q -t ed25519 -N '' -C sp-builder -f "$VM_DIR/builder_key"

  # cloud-init читает эти файлы при первом запуске и создаёт пользователя
  printf 'instance-id: sp-builder-1\nlocal-hostname: sp-builder\n' > "$VM_DIR/seed/meta-data"
  cat > "$VM_DIR/seed/user-data" <<EOF
#cloud-config
users:
  - name: builder
    shell: /bin/bash
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$VM_DIR/builder_key.pub")
EOF
  rm -f "$VM_DIR/known_hosts"
  qemu-img create -q -f qcow2 -F qcow2 -b "$IMAGE" "$VM_DIR/builder.qcow2" 40G
}

start() {
  running && return
  need qemu-system-x86_64 ssh
  [ -f "$VM_DIR/builder.qcow2" ] || create
  accel_args
  log "Запускаю сборочную виртуалку"
  qemu-system-x86_64 -name sp-builder -machine q35 "${ACCEL[@]}" \
    -smp "${SP_CPUS:-$(nproc)}" -m "${SP_BUILDER_RAM:-4G}" \
    -drive "file=$VM_DIR/builder.qcow2,if=virtio,format=qcow2,discard=unmap" \
    -drive "file.driver=vvfat,file.dir=$VM_DIR/seed,file.label=cidata,if=virtio,format=raw,read-only=on" \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$SSH_PORT-:22" \
    -display none -serial "file:$VM_DIR/builder.log" -daemonize -pidfile "$PIDFILE"
  local deadline=$((SECONDS + ${SP_BOOT_TIMEOUT:-600}))
  until builder_ssh true 2>/dev/null; do
    running || die "виртуалка выключилась, журнал: .vm/builder.log"
    [ $SECONDS -lt $deadline ] || die "виртуалка не ответила вовремя, журнал: .vm/builder.log"
    sleep 2
  done
  # Код 2 у cloud-init означает «готово, но с предупреждениями»
  builder_ssh 'cloud-init status --wait >/dev/null; [ $? -ne 1 ]' || die "cloud-init завершился с ошибкой, журнал: .vm/builder.log"
}

stop() {
  running || return 0
  log "Выключаю сборочную виртуалку"
  builder_ssh sudo systemctl poweroff || true
  for _ in $(seq 60); do running || return 0; sleep 1; done
  die "виртуалка не выключилась за минуту"
}

case "${1:-}" in
  start) start ;;
  stop) stop ;;
  ssh) shift; builder_ssh "$@" ;;
  delete) stop; rm -f "$VM_DIR/builder.qcow2" "$VM_DIR/known_hosts" ;;
  *) sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 1 ;;
esac

#!/usr/bin/env python3
"""Проверяет, что ISO сам загружается до рабочего стола. Без окна, без участия человека.

  test-iso.py [файл.iso] [--bios]    без файла берётся самый новый ISO из out/

Запускает виртуалку через run-iso.sh, ждёт приглашения на последовательном порту,
входит в систему, спрашивает состояние системы и оболочки, сохраняет снимок экрана в out/.
"""
import argparse
import json
import os
import pathlib
import re
import signal
import socket
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROMPT = rb"user@[\w-]+:~\$ "


def connect(path, proc):
    for _ in range(100):
        if proc.poll() is not None:
            sys.exit("Ошибка: QEMU не запустился")
        try:
            s = socket.socket(socket.AF_UNIX)
            s.connect(path)
            return s
        except OSError:
            s.close()
            time.sleep(0.1)
    sys.exit("Ошибка: нет связи с QEMU")


def screenshot(path, target):
    """Снимок экрана через QMP - управляющий канал QEMU."""
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(30)
        s.connect(path)
        f = s.makefile("rw")
        f.readline()
        for cmd in (
            {"execute": "qmp_capabilities"},
            {"execute": "screendump", "arguments": {"filename": str(target), "format": "png"}},
        ):
            f.write(json.dumps(cmd) + "\n")
            f.flush()
            while True:
                answer = json.loads(f.readline())
                if "error" in answer:
                    print("Снимок экрана не получился:", answer["error"]["desc"])
                    return
                if "return" in answer:
                    break


def main():
    ap = argparse.ArgumentParser(description="Проверка загрузки ISO")
    ap.add_argument("iso", nargs="?")
    ap.add_argument("--bios", action="store_true")
    ap.add_argument("--timeout", type=int, default=900, help="секунд на загрузку")
    args = ap.parse_args()

    out = ROOT / "out"
    out.mkdir(exist_ok=True)
    mode = "bios" if args.bios else "uefi"
    log = open(out / f"test-{mode}.log", "wb")

    with tempfile.TemporaryDirectory() as tmp:
        serial_path, qmp_path = f"{tmp}/serial", f"{tmp}/qmp"
        cmd = [str(ROOT / "scripts/run-iso.sh"), "--test", tmp]
        if args.bios:
            cmd.append("--bios")
        if args.iso:
            cmd.append(args.iso)
        proc = subprocess.Popen(cmd, start_new_session=True)
        try:
            serial = connect(serial_path, proc)
            serial.settimeout(1)

            def read_until(pattern, timeout):
                data, end = b"", time.monotonic() + timeout
                while time.monotonic() < end:
                    try:
                        chunk = serial.recv(4096)
                        if not chunk:
                            sys.exit("Ошибка: виртуалка выключилась")
                    except TimeoutError:
                        continue
                    log.write(chunk)
                    log.flush()
                    data += chunk
                    if re.search(pattern, data):
                        return data.decode(errors="replace")
                screenshot(qmp_path, out / f"test-{mode}.png")
                sys.exit(f"Ошибка: не дождался консоли, смотри out/test-{mode}.log и .png")

            start = time.monotonic()
            # Стандартный пользователь живой системы Debian: user, пароль live
            read_until(rb"login: $", args.timeout)
            serial.sendall(b"user\n")
            read_until("(Password|Пароль): $".encode(), 120)
            serial.sendall(b"live\n")
            read_until(PROMPT, 300)
            print(f"Вход в систему через {time.monotonic() - start:.0f} с ({mode})")

            # Кавычки внутри меток нужны, чтобы не спутать ответ с эхом самой команды
            serial.sendall(
                b'echo "STA""TE=$(systemctl is-system-running --wait)";'
                b' echo "DEB""IAN=$(cat /etc/debian_version)"; echo "KER""NEL=$(uname -r)";'
                b' echo "FAI""LED=$(systemctl --failed --plain --no-legend | cut -d" " -f1 | xargs)";'
                # Оболочка должна не просто запуститься, а продержаться 20 секунд без падений
                b' for i in $(seq 150); do systemctl --user -q is-active sp-shell && break; sleep 2; done; sleep 20;'
                b' echo "SHE""LL=$(systemctl --user is-active sp-shell)";'
                # После падения Quickshell перезапускается сам, но оставляет отчёт
                b' echo "CRA""SHES=$(ls ~/.cache/quickshell/crashes 2>/dev/null | wc -l)";'
                # Ошибки в настройках Hyprland: пустой ответ значит, что их нет
                b' export HYPRLAND_INSTANCE_SIGNATURE=$(ls -t $XDG_RUNTIME_DIR/hypr | head -1);'
                b' echo "CON""FIG=$(hyprctl configerrors | xargs)";'
                b' echo "MEM""ORY=$(free -m | awk \'/^Mem:/ {print $3}\') MiB";'
                b' echo "FIRM""WARE=$([ -d /sys/firmware/efi ] && echo uefi || echo bios)"; echo "EN""D"\n'
            )
            answer = read_until(rb"\nEND\r?\n", 700)
            # Убираем управляющие коды терминала (цвета, режимы вставки)
            answer = re.sub(r"\x1b\[[?!0-9;]*[A-Za-z]|\r", "", answer)
            info = dict(re.findall(r"^(STATE|DEBIAN|KERNEL|FAILED|SHELL|CRASHES|CONFIG|MEMORY|FIRMWARE)=(.*)$", answer, re.M))
            for key, value in info.items():
                print(f"  {key}: {value or '-'}")
            screenshot(qmp_path, out / f"test-{mode}.png")
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
                proc.wait()

    if info.get("STATE") != "running" or not info.get("DEBIAN", "").startswith("13"):
        sys.exit("Ошибка: система загрузилась с проблемами")
    if info.get("SHELL") != "active" or info.get("CRASHES") != "0":
        sys.exit("Ошибка: оболочка не запустилась или падала")
    if info.get("CONFIG"):
        sys.exit("Ошибка: Hyprland не принял настройки")
    if info.get("FIRMWARE") != mode:
        sys.exit("Ошибка: загрузка прошла не в том режиме")
    print("Проверка пройдена")


if __name__ == "__main__":
    main()

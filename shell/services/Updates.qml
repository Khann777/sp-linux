pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Есть ли обновления и не загружен ли снимок. Отдельной службы нет: раз в день
// оболочка спрашивает spctl. Выключается в настройках.
Singleton {
    id: root
    // На экране входа и в приложениях проверки не нужны
    property bool active: false
    property int count: 0
    property bool trying: false

    function open(page: string): void {
        Quickshell.execDetached(["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "sp-open", "settings", page]);
    }
    function check(): void {
        System.ask(["updates"], result => {
            const plan = result.system;
            root.count = plan ? plan.upgrade.length + plan.install.length + result.flathub.length : 0;
        });
    }

    // Первый раз через пару минут после входа, чтобы не мешать запуску
    Timer {
        running: root.active && Settings.autoCheck && Apps.installer === null
        interval: 2 * 60 * 1000
        repeat: true
        onTriggered: {
            interval = 6 * 3600 * 1000;
            daily.running = true;
        }
    }
    Process {
        id: daily
        command: ["spctl", "refresh", "--old"]
        stdout: StdioCollector {}
        onExited: root.check()
    }
    // Настройки отмечают, что обновление поставлено
    FileView {
        path: "/var/log/sp-linux/actions.jsonl"
        preload: false
        printErrors: false
        watchChanges: root.active
        onFileChanged: if (root.count > 0 || root.trying) later.restart()
    }
    Timer {
        id: later
        interval: 1500
        onTriggered: { root.check(); if (root.trying) root.askStatus(); }
    }

    function askStatus(): void {
        System.ask(["status"], result => root.trying = result.trying ?? false);
    }
    FileView {
        path: "/proc/cmdline"
        onLoaded: if (text().includes(" sp.try=")) root.askStatus()
    }
}

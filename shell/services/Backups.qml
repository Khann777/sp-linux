pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Копия личных файлов раз в день. Отдельной службы нет: оболочка раз в час спрашивает
// spctl, не пора ли, и если копии не настроены, он сразу отвечает «нет».
Singleton {
    id: root
    property bool active: false

    Timer {
        running: root.active && Apps.installer === null
        interval: 10 * 60 * 1000
        repeat: true
        onTriggered: {
            interval = 3600 * 1000;
            hourly.running = true;
        }
    }
    Process {
        id: hourly
        command: ["spctl", "backup", "auto"]
        stdout: StdioCollector {}
    }
}

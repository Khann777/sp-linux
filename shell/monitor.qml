//@ pragma AppId sp-monitor
//@ pragma IconTheme Adwaita
// Монитор: что грузит компьютер, зачем это нужно и что запускается само.
// Страницы лежат в apps/monitor, числа присылает spctl monitor, пока окно открыто.
import Quickshell
import Quickshell.Io
import QtQuick
import qs.services
import qs.widgets
import qs.apps.monitor

ShellRoot {
    AppWindow {
        id: window
        title: "Монитор"
        property var now: null
        property var disks: []
        // Последние две минуты для графиков
        property var past: []
        onOpened: what => { if (sidebar.pages.some(page => page.id === what)) sidebar.current = what; }

        Process {
            id: watch
            running: true
            command: ["spctl", "monitor"]
            stdout: SplitParser {
                onRead: line => {
                    const next = JSON.parse(line);
                    window.disks = next.disks ?? window.disks;
                    window.past = window.past.concat([{ cpu: next.cpu, memory: next.memory.used / next.memory.total * 100, gpu: next.gpu?.load ?? 0 }]).slice(-60);
                    window.now = next;
                }
            }
        }

        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            current: "load"
            pages: [
                { id: "load", icon: "speed", name: "Нагрузка" },
                { id: "startup", icon: "play", name: "Запускается само" }
            ]
        }
        Item {
            anchors { left: sidebar.right; right: parent.right; top: parent.top; bottom: jobs.top }
            LoadPage {
                visible: sidebar.current === "load"
                now: window.now
                disks: window.disks
                past: window.past
                onAsk: (title, text, button, action) => confirm.ask(title, text, button, action)
            }
            Loader {
                anchors.fill: parent
                active: sidebar.current === "startup"
                sourceComponent: StartupPage {}
            }
        }
        JobBar {
            id: jobs
            anchors { left: sidebar.right; right: parent.right; bottom: parent.bottom }
        }
        Confirm { id: confirm }
    }
}

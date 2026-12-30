pragma Singleton
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import QtQuick

// Текущая раскладка. Hyprland присылает событие при каждом переключении.
Singleton {
    id: root
    property string layout: ""

    // «English (US)» превращается в EN, «Russian» в RU
    readonly property string label: layout.slice(0, 2).toUpperCase()

    function next(): void {
        Quickshell.execDetached(["hyprctl", "switchxkblayout", "all", "next"]);
    }

    Connections {
        target: Hyprland
        function onRawEvent(event) {
            if (event.name === "activelayout")
                root.layout = event.data.slice(event.data.indexOf(",") + 1);
        }
    }

    // До первого переключения события нет, поэтому один раз спрашиваем сами
    Process {
        running: true
        command: ["hyprctl", "devices", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                const main = JSON.parse(text).keyboards.find(keyboard => keyboard.main);
                if (main && root.layout === "")
                    root.layout = main.active_keymap;
            }
        }
    }
}

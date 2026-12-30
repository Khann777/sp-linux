import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Верхняя панель: меню и столы слева, часы в центре, состояние системы справа
PanelWindow {
    id: bar
    anchors { top: true; left: true; right: true }
    implicitHeight: Theme.barHeight
    color: Theme.background
    WlrLayershell.namespace: "sp-bar"

    readonly property var monitor: Hyprland.monitorFor(screen)

    function toggle(name: string): void {
        Panels.toggle(name, screen.name);
    }
    function isOpen(name: string): bool {
        return Panels.current === name && Panels.screenName === screen.name;
    }

    Row {
        anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 4

        BarButton {
            icon: "logo"
            active: bar.isOpen("launcher")
            onClicked: bar.toggle("launcher")
        }

        // Только столы этого монитора, без скрытых (у них отрицательный номер)
        Repeater {
            model: Hyprland.workspaces.values.filter(ws => ws.id > 0 && ws.monitor === bar.monitor)

            Clickable {
                id: workspace
                required property var modelData
                implicitHeight: Theme.barHeight - 8
                implicitWidth: implicitHeight
                color: modelData.active ? Theme.accent : hovered ? Theme.hover : "transparent"
                onClicked: modelData.activate()

                Label {
                    anchors.centerIn: parent
                    text: workspace.modelData.id
                    color: workspace.modelData.active ? Theme.accentText : workspace.modelData.urgent ? Theme.danger : Theme.dim
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    Label {
        anchors.centerIn: parent
        // Язык интерфейса, а не региональный формат: они могут отличаться
        text: Qt.locale(Quickshell.env("LANG") ?? "").toString(clock.date, "ddd, d MMMM   HH:mm")
        font.weight: Font.DemiBold

        SystemClock {
            id: clock
            precision: SystemClock.Minutes
        }
    }

    Row {
        anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 2

        BarButton {
            visible: Apps.installer !== null
            icon: "install"
            label: "Установить"
            onClicked: Apps.launch(Apps.installer)
        }
        BarButton {
            visible: Keyboard.label !== ""
            label: Keyboard.label
            onClicked: Keyboard.next()
        }
        BarButton {
            icon: Net.icon
            active: bar.isOpen("network")
            onClicked: bar.toggle("network")
        }
        BarButton {
            icon: Audio.icon
            active: bar.isOpen("sound")
            onClicked: bar.toggle("sound")
            onWheel: steps => Audio.setVolume(Audio.volume + steps * 0.05)
        }
        BarButton {
            icon: "power"
            active: bar.isOpen("power")
            onClicked: bar.toggle("power")
        }
    }
}

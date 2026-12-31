import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.services

// Слой на весь монитор под панелью, в нём открывается одно окно оболочки.
// Нажатие мимо окна или Esc закрывает его.
PanelWindow {
    id: layer
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sp-popup"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    readonly property var kind: ({
        launcher: { source: "Launcher.qml", width: 600, center: true },
        keys: { source: "KeysHelp.qml", width: 1040, center: true },
        notifications: { source: "NotificationPanel.qml", width: 400 },
        control: { source: "ControlPanel.qml", width: 360 },
        overview: { source: "Overview.qml", full: true }
    })[Panels.current] ?? null
    readonly property bool full: kind?.full ?? false
    readonly property bool center: kind?.center ?? false

    MouseArea {
        anchors.fill: parent
        onClicked: Panels.close()
    }

    Rectangle {
        x: layer.full ? 0 : layer.center ? (parent.width - width) / 2 : parent.width - width - Theme.gap
        y: layer.full ? 0 : layer.center ? parent.height * 0.14 : Theme.gap
        width: layer.full ? parent.width : Math.min(layer.kind?.width ?? 0, parent.width - Theme.gap * 2)
        height: layer.full ? parent.height : Math.min(content.implicitHeight + 32, parent.height - y - Theme.gap)
        radius: layer.full ? 0 : Theme.radius + 6
        color: layer.full ? Theme.background : Theme.surface
        border.width: layer.full ? 0 : 1
        border.color: Theme.line

        // Чтобы нажатие по пустому месту окна не закрывало его. Обзор закрывает.
        MouseArea {
            anchors.fill: parent
            onClicked: if (layer.full) Panels.close()
        }

        Loader {
            id: content
            anchors.fill: parent
            anchors.margins: 16
            focus: true
            Keys.onEscapePressed: Panels.close()
            source: layer.kind?.source ?? ""
        }
    }
}

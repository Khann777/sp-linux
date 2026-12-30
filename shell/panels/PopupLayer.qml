import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.services

// Прозрачный слой на весь монитор под панелью. Нажатие мимо окна или Esc закрывает его.
PanelWindow {
    id: layer
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sp-popup"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    readonly property bool isLauncher: Panels.current === "launcher"

    MouseArea {
        anchors.fill: parent
        onClicked: Panels.close()
    }

    Rectangle {
        anchors.top: parent.top
        anchors.topMargin: Theme.gap
        anchors.left: layer.isLauncher ? parent.left : undefined
        anchors.right: layer.isLauncher ? undefined : parent.right
        anchors.leftMargin: Theme.gap
        anchors.rightMargin: Theme.gap
        width: layer.isLauncher ? 440 : 340
        height: Math.min(content.implicitHeight + 24, parent.height - Theme.gap * 2)
        radius: Theme.radius + 4
        color: Theme.surface
        border.width: 1
        border.color: Theme.hover

        // Чтобы нажатие по пустому месту окна не закрывало его
        MouseArea { anchors.fill: parent }

        Loader {
            id: content
            anchors.fill: parent
            anchors.margins: 12
            focus: true
            Keys.onEscapePressed: Panels.close()
            source: ({
                launcher: "Launcher.qml",
                sound: "SoundPanel.qml",
                network: "NetworkPanel.qml",
                power: "PowerPanel.qml"
            })[Panels.current] ?? ""
        }
    }
}

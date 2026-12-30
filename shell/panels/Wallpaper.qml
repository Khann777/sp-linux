import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.services

// Фон рабочего стола. Отдельной программы для обоев нет, это лишний процесс.
PanelWindow {
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "sp-wallpaper"

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: "#1b1e25" }
            GradientStop { position: 1; color: Theme.background }
        }
        Image {
            anchors.centerIn: parent
            source: Qt.resolvedUrl("../icons/logo.svg")
            width: Math.min(parent.width, parent.height) * 0.28
            height: width
            sourceSize: Qt.size(width * 2, height * 2)
            opacity: 0.14
        }
    }
}

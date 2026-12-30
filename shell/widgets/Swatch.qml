import QtQuick
import qs.services

// Кружок выбора цвета
Clickable {
    id: root
    required property color tint
    property bool chosen: false
    implicitWidth: 36
    implicitHeight: 36
    radius: 18

    Rectangle {
        anchors.centerIn: parent
        width: 22
        height: 22
        radius: 11
        color: root.tint
    }
    Rectangle {
        anchors.fill: parent
        visible: root.chosen
        radius: 18
        color: "transparent"
        border.width: 2
        border.color: root.tint
    }
}

import QtQuick
import qs.services

// Область, на которую можно нажать: подсветка при наведении
Rectangle {
    id: root
    property bool active: false
    readonly property alias hovered: mouse.containsMouse
    signal clicked
    signal wheel(real steps)

    radius: Theme.radius - 2
    color: active || mouse.containsMouse ? Theme.hover : "transparent"

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
        onWheel: event => root.wheel(event.angleDelta.y / 120)
    }
}

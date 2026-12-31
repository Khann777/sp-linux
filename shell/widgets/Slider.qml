import QtQuick
import QtQuick.Layouts
import qs.services

// Ползунок от 0 до 1
Item {
    id: root
    property real value: 0
    property bool off: false
    signal moved(real value)

    Layout.fillWidth: true
    implicitWidth: 160
    implicitHeight: 32

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: 6
        radius: 3
        color: Theme.hover
        Rectangle {
            width: parent.width * Math.max(0, Math.min(1, root.value))
            height: parent.height
            radius: 3
            color: root.off ? Theme.dim : Theme.accent
        }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onPressed: event => root.moved(Math.max(0, Math.min(1, event.x / width)))
        onPositionChanged: event => root.moved(Math.max(0, Math.min(1, event.x / width)))
        onWheel: event => root.moved(Math.max(0, Math.min(1, root.value + event.angleDelta.y / 120 * 0.05)))
    }
}

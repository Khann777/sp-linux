import QtQuick
import qs.services

// Кнопка панели: значок, подпись или то и другое
Clickable {
    id: root
    property string icon
    property string label

    implicitHeight: Theme.barHeight - 8
    implicitWidth: Math.max(implicitHeight + 4, content.implicitWidth + 16)

    Row {
        id: content
        anchors.centerIn: parent
        spacing: 6
        Icon {
            visible: root.icon !== ""
            name: root.icon
            anchors.verticalCenter: parent.verticalCenter
        }
        Label {
            visible: root.label !== ""
            text: root.label
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}

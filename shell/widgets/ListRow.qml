import QtQuick
import QtQuick.Layouts
import qs.services

// Строка списка во всплывающих окнах
Clickable {
    id: root
    property string icon
    property string label
    property string note
    property color labelColor: Theme.text

    Layout.fillWidth: true
    implicitHeight: 40

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 12
        Icon {
            visible: root.icon !== ""
            name: root.icon
        }
        Label {
            Layout.fillWidth: true
            text: root.label
            color: root.labelColor
        }
        Label {
            visible: root.note !== ""
            text: root.note
            color: Theme.dim
            font.pixelSize: Theme.fontSize - 1
        }
    }
}

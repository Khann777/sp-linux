import QtQuick
import QtQuick.Layouts
import qs.services

// Большая кнопка пункта управления. Включённая закрашена цветом.
Clickable {
    id: root
    property string icon
    property string label
    property bool on: false

    Layout.fillWidth: true
    implicitHeight: 48
    color: on ? Theme.accent : hovered ? Theme.line : Theme.hover

    Row {
        anchors { left: parent.left; leftMargin: 12; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
        spacing: 10
        Icon {
            id: picture
            name: root.icon
            color: words.color
            anchors.verticalCenter: parent.verticalCenter
        }
        Label {
            id: words
            text: root.label
            width: parent.width - picture.width - parent.spacing
            color: root.on ? Theme.accentText : Theme.text
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}

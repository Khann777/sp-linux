import QtQuick
import qs.services

// Кнопка с подписью. main - главное действие на экране
Clickable {
    id: root
    property string icon
    property string label
    property bool main: false
    property bool danger: false

    implicitWidth: content.implicitWidth + 28
    implicitHeight: 38
    opacity: enabled ? 1 : 0.45
    color: main ? (hovered ? Qt.lighter(Theme.accent, 1.1) : Theme.accent) : hovered ? Theme.line : Theme.hover

    Row {
        id: content
        anchors.centerIn: parent
        spacing: 8
        Icon {
            visible: root.icon !== ""
            name: root.icon
            size: 16
            color: words.color
            anchors.verticalCenter: parent.verticalCenter
        }
        Label {
            id: words
            text: root.label
            color: root.main ? Theme.accentText : root.danger ? Theme.danger : Theme.text
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}

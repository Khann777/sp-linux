import QtQuick
import QtQuick.Layouts
import qs.services

// Поле ввода со значком и подсказкой
Rectangle {
    id: root
    property string icon
    property string placeholder
    property alias text: input.text
    property alias echoMode: input.echoMode
    property alias input: input
    signal accepted

    Layout.fillWidth: true
    implicitHeight: 42
    radius: Theme.radius - 2
    color: Theme.background
    border.width: 1
    border.color: input.activeFocus ? Theme.accent : Theme.hover

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        spacing: 10
        Icon {
            visible: root.icon !== ""
            name: root.icon
        }
        TextInput {
            id: input
            Layout.fillWidth: true
            focus: true
            activeFocusOnTab: true
            clip: true
            color: Theme.text
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentText
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 1
            onAccepted: root.accepted()
            Label {
                anchors.fill: parent
                visible: input.text === ""
                text: root.placeholder
                color: Theme.dim
                font.pixelSize: input.font.pixelSize
            }
        }
    }
}

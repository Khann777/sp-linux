import QtQuick
import QtQuick.Layouts
import qs.services

// Выбор одного из нескольких: options = [{ value, label }]
Flow {
    id: root
    property var options: []
    property var value
    signal chosen(var value)

    Layout.fillWidth: true
    spacing: 6

    Repeater {
        model: root.options
        Clickable {
            id: option
            required property var modelData
            readonly property bool on: modelData.value === root.value
            implicitWidth: words.implicitWidth + 24
            implicitHeight: 34
            color: on ? Theme.accent : hovered ? Theme.line : Theme.hover
            onClicked: root.chosen(modelData.value)
            Label {
                id: words
                anchors.centerIn: parent
                text: option.modelData.label
                color: option.on ? Theme.accentText : Theme.text
            }
        }
    }
}

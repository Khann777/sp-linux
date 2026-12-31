import QtQuick
import QtQuick.Layouts
import qs.services

// Строка с выключателем
Clickable {
    id: root
    property string icon
    property string label
    property string note
    property bool on: false

    Layout.fillWidth: true
    implicitHeight: Math.max(44, words.implicitHeight + 14)
    opacity: enabled ? 1 : 0.5

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 12
        Icon {
            visible: root.icon !== ""
            name: root.icon
        }
        ColumnLayout {
            id: words
            spacing: 2
            Label {
                Layout.fillWidth: true
                text: root.label
            }
            Label {
                Layout.fillWidth: true
                visible: root.note !== ""
                text: root.note
                color: Theme.dim
                font.pixelSize: Theme.fontSize - 1
                wrapMode: Text.Wrap
                maximumLineCount: 3
            }
        }
        Rectangle {
            implicitWidth: 40
            implicitHeight: 22
            radius: 11
            color: root.on ? Theme.accent : Theme.line
            Rectangle {
                x: root.on ? parent.width - width - 3 : 3
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                height: 16
                radius: 8
                color: root.on ? Theme.accentText : Theme.text
                Behavior on x { NumberAnimation { duration: 100 } }
            }
        }
    }
}

import QtQuick
import QtQuick.Layouts
import qs.services

// Рамка с заголовком: одна тема на странице настроек
Rectangle {
    id: root
    property string title
    property string note
    default property alias content: body.data

    Layout.fillWidth: true
    implicitHeight: column.implicitHeight + 32
    radius: Theme.radius + 4
    color: Theme.surface

    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
        spacing: 10

        Label {
            visible: root.title !== ""
            Layout.fillWidth: true
            text: root.title
            font.weight: Font.DemiBold
        }
        Label {
            visible: root.note !== ""
            Layout.fillWidth: true
            text: root.note
            color: Theme.dim
            wrapMode: Text.Wrap
            elide: Text.ElideNone
        }
        ColumnLayout {
            id: body
            Layout.fillWidth: true
            spacing: 6
        }
    }
}

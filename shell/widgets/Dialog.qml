import QtQuick
import QtQuick.Layouts
import qs.services

// Окошко с вопросом или полем ввода поверх окна приложения
Rectangle {
    id: root
    property string title
    property int wide: 440
    default property alias content: body.data
    signal closed

    function close(): void { visible = false; closed(); }

    anchors.fill: parent
    visible: false
    z: 20
    color: "#90000000"
    Keys.onEscapePressed: close()

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onClicked: root.close()
        onWheel: event => event.accepted = true
    }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(root.wide, parent.width - 48)
        height: Math.min(column.implicitHeight + 48, parent.height - 48)
        radius: 18
        color: Theme.surface
        border.width: 1
        border.color: Theme.line
        clip: true
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }

        ColumnLayout {
            id: column
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 24 }
            spacing: 14
            Label {
                Layout.fillWidth: true
                text: root.title
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSize + 4
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }
            ColumnLayout {
                id: body
                Layout.fillWidth: true
                spacing: 12
            }
        }
    }
}

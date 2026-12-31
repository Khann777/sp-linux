import QtQuick
import QtQuick.Layouts
import qs.services

// Вопрос поверх окна приложения перед тем, что трудно вернуть назад
Rectangle {
    id: root
    property string title
    property string text
    property string button: "Да"
    property var action: null

    function ask(title: string, text: string, button: string, action: var): void {
        [root.title, root.text, root.button, root.action] = [title, text, button, action];
        forceActiveFocus();
    }

    anchors.fill: parent
    visible: action !== null
    color: "#90000000"
    Keys.onEscapePressed: action = null

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.action = null
        onWheel: event => event.accepted = true
    }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(440, parent.width - 48)
        height: column.implicitHeight + 48
        radius: 18
        color: Theme.surface
        border.width: 1
        border.color: Theme.line
        MouseArea { anchors.fill: parent }

        ColumnLayout {
            id: column
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 24 }
            spacing: 14
            Label {
                Layout.fillWidth: true
                text: root.title
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSize + 4
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }
            Label {
                Layout.fillWidth: true
                visible: text !== ""
                text: root.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                maximumLineCount: 14
                color: Theme.dim
            }
            RowLayout {
                spacing: 8
                Item { Layout.fillWidth: true }
                Button { label: "Отмена"; onClicked: root.action = null }
                Button {
                    label: root.button
                    main: true
                    onClicked: { const run = root.action; root.action = null; run(); }
                }
            }
        }
    }
}

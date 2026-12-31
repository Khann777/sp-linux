import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services

// Одно уведомление. Нажатие выполняет главное действие программы и убирает карточку.
Clickable {
    id: root
    required property var note
    signal closing

    readonly property var entry: Apps.find(note?.desktopEntry || note?.appName || "")
    readonly property var buttons: (note?.actions ?? []).filter(action => action.identifier !== "default" && action.text !== "")

    implicitHeight: content.implicitHeight + 24
    radius: Theme.radius + 2
    color: hovered ? Theme.hover : Theme.surface
    onClicked: {
        const main = note.actions.find(action => action.identifier === "default");
        if (main)
            main.invoke();
        else
            closing();
    }

    ColumnLayout {
        id: content
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
        spacing: 6

        RowLayout {
            spacing: 10
            AppIcon {
                entry: root.entry
                size: 20
            }
            Label {
                Layout.fillWidth: true
                text: root.entry?.name ?? root.note?.appName ?? ""
                color: Theme.dim
                font.pixelSize: Theme.fontSize - 1
            }
            Clickable {
                implicitWidth: 24
                implicitHeight: 24
                onClicked: root.note.dismiss()
                Icon {
                    anchors.centerIn: parent
                    name: "close"
                    size: 14
                    color: Theme.dim
                }
            }
        }
        RowLayout {
            spacing: 12
            Image {
                visible: status === Image.Ready
                source: root.note?.image ?? ""
                sourceSize: Qt.size(96, 96)
                Layout.preferredWidth: 48
                Layout.preferredHeight: 48
                fillMode: Image.PreserveAspectCrop
            }
            ColumnLayout {
                spacing: 2
                Label {
                    Layout.fillWidth: true
                    text: root.note?.summary ?? ""
                    // Текст приходит от чужих программ, поэтому без разметки
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                }
                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: root.note?.body ?? ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    maximumLineCount: 5
                }
            }
        }
        Flow {
            visible: root.buttons.length > 0
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: root.buttons
                Clickable {
                    id: button
                    required property var modelData
                    implicitWidth: caption.implicitWidth + 24
                    implicitHeight: 32
                    color: hovered ? Theme.line : Theme.hover
                    onClicked: modelData.invoke()
                    Label {
                        id: caption
                        anchors.centerIn: parent
                        text: button.modelData.text
                        textFormat: Text.PlainText
                    }
                }
            }
        }
    }
}

import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Карточка плана: что изменится, и кнопки согласия
Card {
    id: root
    property string summary
    property string card
    property string limit
    property var steps: []
    property var utility: null
    // ask, yes или no
    property string answer
    property bool code: false

    title: answer === "ask" ? "Нужно ваше согласие" : answer === "no" ? "Отменено" : "План"
    note: summary
    border.width: answer === "ask" ? 1 : 0
    border.color: Theme.accent

    Repeater {
        model: root.steps
        RowLayout {
            id: step
            required property var modelData
            spacing: 10
            Icon {
                Layout.alignment: Qt.AlignTop
                size: 16
                name: step.modelData.state === "ok" ? "check" : step.modelData.state === "error" ? "warning" : step.modelData.state === "work" ? "update" : "play"
                color: step.modelData.state === "error" ? Theme.danger : step.modelData.state ? Theme.accent : Theme.dim
            }
            ColumnLayout {
                spacing: 2
                Label { Layout.fillWidth: true; text: step.modelData.title; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone }
                Repeater {
                    model: step.modelData.details
                    Label {
                        required property string modelData
                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                        color: Theme.dim
                        font.pixelSize: Theme.fontSize - 1
                    }
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: step.modelData.error || step.modelData.progress || (root.answer === "ask" && !step.modelData.undo ? "Кнопкой «Отменить» не вернуть" : "")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: step.modelData.error ? Theme.danger : Theme.accent
                    font.pixelSize: Theme.fontSize - 1
                }
            }
        }
    }

    RowLayout {
        visible: root.utility !== null
        spacing: 8
        Button {
            visible: root.answer === "ask"
            icon: "play"
            label: "Попробовать"
            onClicked: Quickshell.execDetached(["spctl", "utility", "try", root.utility.id])
        }
        Button {
            label: root.code ? "Скрыть код" : "Показать код"
            onClicked: root.code = !root.code
        }
    }
    TextEdit {
        visible: root.code
        Layout.fillWidth: true
        text: root.utility?.code ?? ""
        textFormat: TextEdit.PlainText
        wrapMode: TextEdit.WrapAnywhere
        readOnly: true
        selectByMouse: true
        color: Theme.dim
        font.family: "JetBrains Mono"
        font.pixelSize: Theme.fontSize - 2
    }

    Flow {
        visible: root.answer === "ask"
        Layout.fillWidth: true
        spacing: 8
        Button { main: true; label: "Разрешить"; onClicked: Assistant.answer(root.card, "once") }
        Button { visible: root.limit !== "once"; label: "До конца разговора"; onClicked: Assistant.answer(root.card, "session") }
        Button { visible: root.limit === "always"; label: "Всегда для такого"; onClicked: Assistant.answer(root.card, "always") }
        Button { label: "Отказать"; onClicked: Assistant.answer(root.card, "no") }
    }
}

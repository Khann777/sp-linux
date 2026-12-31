import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Что менялось в системе: кто, когда и чем закончилось
Item {
    id: root
    anchors.fill: parent
    property var entries: []
    property bool loaded: false

    function load(): void { System.ask(["journal"], result => { entries = result.error ? [] : result; loaded = true; }); }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged() { root.load(); }
    }

    Page {
        title: "Журнал"
        Card {
            note: !root.loaded ? "Читаю журнал" : root.entries.length === 0 ? "Пока ничего не менялось" : "Все изменения системы через настройки и SP Install. Команды из терминала сюда не попадают"
            Repeater {
                model: root.entries
                RowLayout {
                    id: row
                    required property var modelData
                    spacing: 12
                    Icon {
                        name: row.modelData.ok ? "check" : "warning"
                        color: row.modelData.ok ? Theme.accent : Theme.danger
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: 4
                    }
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: row.modelData.title; textFormat: Text.PlainText; wrapMode: Text.Wrap }
                        Label {
                            Layout.fillWidth: true
                            text: Qt.locale("ru_RU").toString(new Date(row.modelData.time * 1000), "d MMMM, HH:mm") + ", " + row.modelData.user + (row.modelData.error ? "\n" + row.modelData.error : "")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            maximumLineCount: 5
                            color: Theme.dim
                            font.pixelSize: Theme.fontSize - 1
                        }
                    }
                    Button {
                        visible: row.modelData.undo ? true : false
                        enabled: !System.busy
                        label: "Отменить"
                        onClicked: confirm.ask("Отменить это действие?", row.modelData.title, "Отменить действие",
                            () => System.perform("Отменяю: " + row.modelData.title, row.modelData.undo, null))
                    }
                }
            }
        }
    }
    Confirm { id: confirm }
}

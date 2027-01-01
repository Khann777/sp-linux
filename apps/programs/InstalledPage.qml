import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Item {
    id: root
    anchors.fill: parent
    property var items: null

    function load(): void { System.ask(["installed"], result => items = result.error ? [] : result); }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged() { root.load(); }
    }
    readonly property var places: ({ ai: "Сделана ИИ", debian: "Debian", flathub: "Flathub", file: "из файла", deb: "из файла .deb, сама не обновится", other: "свой источник автора" })

    Page {
        title: "Установленные"
        Label { visible: root.items === null; text: "Читаю список"; color: Theme.dim }
        Card {
            visible: root.items !== null
            Repeater {
                model: root.items ?? []
                RowLayout {
                    id: row
                    required property var modelData
                    spacing: 14
                    AppIcon { entry: row.modelData; size: 32 }
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: row.modelData.name; textFormat: Text.PlainText }
                        Label {
                            Layout.fillWidth: true
                            text: [root.places[row.modelData.from], row.modelData.version].filter(text => text).join(", ")
                            color: Theme.dim
                            font.pixelSize: Theme.fontSize - 1
                        }
                    }
                    Button {
                        label: "Открыть"
                        onClicked: { const entry = Apps.find(row.modelData.entry); if (entry) Apps.launch(entry); }
                    }
                    Button {
                        label: "Удалить"
                        danger: true
                        enabled: !System.busy
                        onClicked: confirm.ask(`Удалить ${row.modelData.name}?`, "Ваши файлы и настройки программы останутся.", "Удалить",
                            () => System.perform("Удаляю " + row.modelData.name, row.modelData.remove, null))
                    }
                }
            }
        }
    }
    Confirm { id: confirm }
}

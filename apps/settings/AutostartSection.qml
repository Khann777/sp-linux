import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Автозапуск"
    property var items: []
    property string error: ""
    property bool choosing: false

    function change(args: var): void {
        System.ask(["autostart", ...args], result => {
            error = result.error ?? "";
            if (!result.error)
                items = result;
        });
    }
    Component.onCompleted: change([])

    Card {
        note: root.items.length === 0 ? "Вместе с системой ничего не запускается" : "Эти программы запускаются после входа. Изменения сработают при следующем входе"
        Repeater {
            model: root.items
            RowLayout {
                id: row
                required property var modelData
                spacing: 8
                AppIcon { entry: row.modelData; size: 28 }
                SwitchRow {
                    label: row.modelData.name
                    note: row.modelData.comment
                    on: row.modelData.on
                    onClicked: root.change([on ? "off" : "on", row.modelData.id])
                }
                Button {
                    visible: row.modelData.own
                    label: "Убрать"
                    onClicked: root.change(["remove", row.modelData.id])
                }
            }
        }
    }
    Label {
        visible: root.error !== ""
        text: root.error
        color: Theme.danger
    }
    Button {
        icon: root.choosing ? "close" : "plus"
        label: root.choosing ? "Закрыть список" : "Добавить программу"
        onClicked: root.choosing = !root.choosing
    }
    Loader {
        Layout.fillWidth: true
        active: root.choosing
        visible: active
        sourceComponent: Card {
            Repeater {
                model: Apps.all.filter(entry => !root.items.some(item => item.id === entry.id))
                RowLayout {
                    id: app
                    required property var modelData
                    spacing: 8
                    AppIcon { entry: app.modelData; size: 28 }
                    ListRow {
                        label: app.modelData.name
                        onClicked: { root.change(["add", app.modelData.id]); root.choosing = false; }
                    }
                }
            }
        }
    }
}

import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Снимки системы и возврат к ним
Item {
    id: root
    anchors.fill: parent
    property var state: null
    readonly property bool ready: state?.supported && !state?.trying && !System.busy ? true : false

    function load(): void { System.ask(["status"], result => state = result); }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged() { root.load(); }
    }
    function date(id: string): string {
        return Qt.locale("ru_RU").toString(new Date(Number(id) * 1000), "d MMMM yyyy, HH:mm");
    }
    function reboot(): void { Quickshell.execDetached(["systemctl", "reboot"]); }

    Page {
        title: "Возврат"

        Card {
            visible: root.state?.trying ?? false
            title: "Сейчас загружен снимок"
            note: "Проверьте, всё ли работает. Если снимок подходит, оставьте его. Если нет, просто перезагрузитесь: вернётся обычная система"
            RowLayout {
                spacing: 8
                enabled: !System.busy
                Button { label: "Оставить эту систему"; main: true; onClicked: System.perform("Оставляю эту систему", { do: "keep-try" }, null) }
                Button { label: "Перезагрузить"; onClicked: root.reboot() }
            }
        }
        Card {
            visible: root.state?.reboot ?? false
            title: "Нужна перезагрузка"
            note: "Изменения вступят в силу после перезагрузки"
            Button { icon: "restart"; label: "Перезагрузить"; main: true; onClicked: root.reboot() }
        }
        Card {
            visible: root.state?.error ? true : false
            title: "Не удалось прочитать снимки"
            note: root.state?.error ?? ""
        }
        Card {
            visible: root.state !== null && !root.state.error && !root.state.supported
            note: "Снимки работают только в установленной системе. Сейчас система запущена с флешки или стоит не на Btrfs"
        }
        Card {
            visible: root.state?.supported ?? false
            title: "Снимки системы"
            note: "Снимок хранит систему и программы. Личные файлы в него не входят, и возврат их не меняет. Если система не загружается, выберите снимок в меню при включении компьютера"
            Button {
                icon: "plus"
                label: "Сделать снимок"
                enabled: root.ready
                onClicked: System.perform("Делаю снимок", { do: "snapshot-create", note: "" }, null)
            }
            Label {
                visible: root.state?.snapshots?.length === 0 && !System.busy
                text: "Снимков пока нет. Первый появится перед обновлением"
                color: Theme.dim
            }
            Repeater {
                model: root.state?.snapshots ?? []
                RowLayout {
                    id: row
                    required property var modelData
                    spacing: 8
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: root.date(row.modelData.id) }
                        Label {
                            Layout.fillWidth: true
                            text: row.modelData.note + (row.modelData.version ? `, SP Linux ${row.modelData.version}` : "")
                            textFormat: Text.PlainText
                            color: Theme.dim
                            font.pixelSize: Theme.fontSize - 1
                        }
                    }
                    Button {
                        label: "Вернуться"
                        enabled: root.ready
                        onClicked: confirm.ask(`Вернуть систему к ${root.date(row.modelData.id)}?`,
                            "Программы и системные настройки станут такими, как в тот момент. Личные файлы не изменятся. Нынешнее состояние сохраним отдельным снимком. Понадобится перезагрузка.", "Вернуться",
                            () => System.perform("Возвращаю систему", { do: "rollback", id: row.modelData.id }, null))
                    }
                    Button {
                        label: "Удалить"
                        enabled: root.ready
                        onClicked: confirm.ask("Удалить снимок?", root.date(row.modelData.id) + "\nВернуться к нему больше не получится.", "Удалить",
                            () => System.perform("Удаляю снимок", { do: "snapshot-delete", id: row.modelData.id }, null))
                    }
                }
            }
        }
    }
    Confirm { id: confirm }
}

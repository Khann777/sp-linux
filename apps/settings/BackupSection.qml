import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import qs.apps.backup
import "../Units.js" as Units

// Резервная копия личных файлов на другой диск
Item {
    id: root
    anchors.fill: parent
    property var state: null
    readonly property var config: state?.config ?? null
    readonly property var disk: state?.disk ?? null
    readonly property var copies: state?.copies ?? []
    property bool choosing: false
    property string result: ""

    function load(): void { System.ask(["backup"], answer => state = answer); }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged() { root.load(); }
    }
    function date(time: real): string { return Qt.locale("ru_RU").toString(new Date(time * 1000), "d MMMM yyyy, HH:mm"); }
    function run(title: string, action: var, done: var): void {
        result = "";
        System.run(title, ["backup", "do"], JSON.stringify(action), done, true);
    }
    function copy(): void {
        run("Копирую личные файлы", { do: "run" }, (ok, error, answer) => {
            if (ok)
                result = answer.missed > 0 ? `Копия готова, но не прочиталось файлов: ${answer.missed}. Первый: ${answer.first}` : "Копия готова";
        });
    }
    function setSkipped(path: string, skipped: bool): void {
        const name = path.slice(state.folders[0].path.length + 1);
        const folders = config.skip.filter(other => other !== name);
        System.run("Запоминаю выбор", ["backup", "do"], JSON.stringify({ do: "skip", folders: skipped ? folders.concat(name) : folders }), null);
    }

    Page {
        title: "Копии"

        Card {
            visible: root.state !== null && (root.config === null || root.choosing)
            title: "Копия личных файлов"
            note: "Если сломается диск или файл удалится насовсем, его можно будет вернуть из копии. Раз в день копия делается сама, если диск подключён. Копируется только то, что изменилось. Куда копировать?"

            Repeater {
                model: root.state?.disks ?? []
                RowLayout {
                    id: place
                    required property var modelData
                    spacing: 10
                    Icon { name: place.modelData.usb ? "usb" : "disk" }
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: place.modelData.name; textFormat: Text.PlainText }
                        Label {
                            Layout.fillWidth: true
                            text: place.modelData.system ? "На этом же диске стоит система: такая копия не спасёт" : Units.size(place.modelData.size) + (place.modelData.free ? ", свободно " + Units.size(place.modelData.free) : "")
                            color: Theme.dim
                            font.pixelSize: Theme.fontSize - 1
                        }
                    }
                    Button { label: "Выбрать"; enabled: !System.busy && !place.modelData.system && !place.modelData.readonly; onClicked: setup.ask(place.modelData) }
                }
            }
            Label {
                visible: !root.state?.disks?.length
                Layout.fillWidth: true
                text: "Подходящих дисков нет. Подключите флешку или внешний диск"
                color: Theme.dim
            }
            RowLayout {
                spacing: 8
                Button { icon: "restart"; label: "Обновить список"; onClicked: root.load() }
                Button { visible: root.choosing; label: "Отмена"; onClicked: root.choosing = false }
            }
        }

        Card {
            visible: root.config !== null && !root.choosing
            title: `Копии на диске «${root.config?.name ?? ""}»`
            note: !root.disk ? "Диск не подключён. Подключите его, и копия сделается сама в течение часа"
                : root.state.last ? "Последняя копия: " + root.date(root.state.last) : "Копии ещё нет"
            Label {
                visible: text !== ""
                Layout.fillWidth: true
                text: root.state?.problem ?? (root.state?.error ? "В прошлый раз не получилось. " + root.state.error : "")
                color: Theme.danger
                wrapMode: Text.Wrap
                elide: Text.ElideNone
            }
            Label { visible: text !== ""; Layout.fillWidth: true; text: root.result; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Button { icon: "copy"; label: "Сделать копию"; main: true; enabled: root.disk !== null && !System.busy; onClicked: root.copy() }
                Button { visible: root.disk !== null && !root.disk?.path; icon: "history"; label: "Показать копии"; enabled: !System.busy; onClicked: System.ask(["manage", "mount", root.disk.device], answer => { if (answer.error) System.error = answer.error; root.load(); }) }
                Button { visible: root.copies.length > 0; icon: "check"; label: "Проверить копии"; enabled: !System.busy; onClicked: root.run("Проверяю копии", { do: "check" }, ok => { if (ok) root.result = "Копии целы"; }) }
            }
        }

        Card {
            visible: root.copies.length > 0 && !root.choosing
            title: "Вернуть файлы"
            note: "Хранятся копии за 7 последних дней, 4 недели и 6 месяцев, более старые удаляются сами"
            Repeater {
                model: root.copies
                RowLayout {
                    id: row
                    required property var modelData
                    spacing: 8
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: root.date(row.modelData.time) }
                        Label {
                            Layout.fillWidth: true
                            text: "Файлов на " + Units.size(row.modelData.size ?? 0) + ", компьютер " + row.modelData.host
                            textFormat: Text.PlainText
                            color: Theme.dim
                            font.pixelSize: Theme.fontSize - 1
                        }
                    }
                    Button { label: "Открыть"; enabled: !System.busy; onClicked: browser.ask(row.modelData, root.date(row.modelData.time)) }
                }
            }
        }

        Card {
            visible: root.config !== null && !root.choosing
            title: "Что копируется"
            note: "Вся домашняя папка вместе с настройками программ. Игры, корзина и временные файлы не копируются: они скачаются или появятся заново"
            Repeater {
                model: (root.state?.folders ?? []).slice(1)
                SwitchRow {
                    required property var modelData
                    icon: modelData.icon
                    label: modelData.name
                    enabled: !System.busy
                    on: !root.config?.skip.includes(modelData.path.slice(root.state.folders[0].path.length + 1))
                    onClicked: root.setSkipped(modelData.path, on)
                }
            }
        }

        Card {
            visible: root.config !== null && !root.choosing
            title: "Другой диск"
            RowLayout {
                spacing: 8
                Button { label: "Сменить диск"; enabled: !System.busy; onClicked: { root.load(); root.choosing = true; } }
                Button {
                    label: "Больше не копировать"
                    enabled: !System.busy
                    onClicked: confirm.ask("Больше не копировать?", "Готовые копии останутся на диске. Если снова выбрать этот диск, они продолжатся.", "Не копировать", () => root.run("Отключаю копии", { do: "off" }, null))
                }
            }
        }
    }

    Dialog {
        id: setup
        property var place: null
        title: `Копировать на «${place?.name ?? ""}»?`
        function ask(place: var): void {
            [setup.place, secret.text, again.text, visible] = [place, "", "", true];
            secret.input.forceActiveFocus();
        }
        function apply(): void {
            if (secret.text !== again.text)
                return;
            const action = { do: "setup", device: place.device, password: secret.text };
            [secret.text, again.text] = ["", ""];
            close();
            root.run("Готовлю диск для копий", action, ok => {
                if (!ok)
                    return;
                root.choosing = false;
                root.copy();
            });
        }
        Label {
            Layout.fillWidth: true
            text: "На диске появится папка SP-backup, остальное на нём не изменится. Если копии там уже есть, они продолжатся.\n\nВ копию попадут и пароли, сохранённые в программах. Если диск может попасть в чужие руки, придумайте пароль. Забыть его нельзя: без него копии не открыть никак."
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.dim
        }
        Field { id: secret; icon: "lock"; placeholder: "Пароль, можно оставить пустым"; echoMode: TextInput.Password; onAccepted: again.input.forceActiveFocus() }
        Field { id: again; visible: secret.text !== ""; icon: "lock"; placeholder: "Пароль ещё раз"; echoMode: TextInput.Password; onAccepted: setup.apply() }
        RowLayout {
            spacing: 8
            Label { Layout.fillWidth: true; text: again.text !== "" && secret.text !== again.text ? "Пароли разные" : ""; color: Theme.danger }
            Button { label: "Отмена"; onClicked: setup.close() }
            Button { label: "Начать"; main: true; enabled: secret.text === again.text; onClicked: setup.apply() }
        }
    }
    CopyDialog {
        id: browser
        onRestored: answer => {
            root.result = answer.restored === 0 ? "Возвращать нечего: всё уже на месте" : `Вернулось: ${Units.count(answer.restored, "объект", "объекта", "объектов")}` + (answer.skipped > 0 ? `, уже были на месте: ${answer.skipped}` : "");
            if (answer.aside)
                Quickshell.execDetached(["sp-open", "files", answer.place]);
        }
    }
    Confirm { id: confirm }
}

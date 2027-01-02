import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import "../Units.js" as Units

// Что грузит компьютер прямо сейчас
Page {
    id: root
    title: "Нагрузка"
    property var now: null
    property var disks: []
    property var past: []
    property string sort: "cpu"
    property string opened: ""
    property bool everything: false
    // Кого уже просили закрыться: если не послушался, предложим закрыть силой
    property var asked: ({})
    signal ask(string title, string text, string button, var action)

    readonly property var rows: {
        const groups = (now?.groups ?? []).map(group => {
            const entry = group.entry ? Apps.find(group.entry) : null;
            return Object.assign({}, group, { app: entry, title: entry?.name ?? group.title, about: group.about || (entry?.comment ?? "") });
        });
        groups.sort((a, b) => b[sort] - a[sort] || b.memory - a.memory || a.key.localeCompare(b.key));
        return groups;
    }
    readonly property var shown: everything ? rows : rows.filter((row, index) => index < 12 || row.key === opened)

    function stop(row: var): void {
        const force = asked[row.key] ?? false;
        ask(force ? `Закрыть «${row.title}» силой?` : `Закрыть «${row.title}»?`,
            force ? "Программа не закрылась сама. Если закрыть её силой, всё несохранённое пропадёт" : "Несохранённое в этой программе может пропасть",
            force ? "Закрыть силой" : "Закрыть", () => System.ask(["monitor", force ? "kill" : "stop", row.key], answer => {
                System.error = answer.error ?? "";
                asked = Object.assign({}, asked, { [row.key]: true });
            }));
    }

    RowLayout {
        spacing: 12
        Gauge {
            title: "Процессор"
            value: root.now ? Units.percent(root.now.cpu) : ""
            note: root.now?.temperature ? root.now.temperature + " °C" : ""
            values: root.past.map(item => item.cpu)
        }
        Gauge {
            title: "Память"
            value: root.now ? Units.size(root.now.memory.used) : ""
            note: root.now ? "из " + Units.size(root.now.memory.total) + (root.now.memory.swap > 50 * 1024 * 1024 ? ", на диске ещё " + Units.size(root.now.memory.swap) : "") : ""
            values: root.past.map(item => item.memory)
        }
        Gauge {
            visible: root.now?.gpu ? true : false
            title: "Видеокарта"
            value: root.now?.gpu ? Units.percent(root.now.gpu.load) : ""
            note: [root.now?.gpu?.used ? "память " + Units.size(root.now.gpu.used) : "", root.now?.gpu?.temperature ? root.now.gpu.temperature + " °C" : ""].filter(text => text).join(", ")
            values: root.past.map(item => item.gpu)
        }
    }
    Card {
        GridLayout {
            Layout.fillWidth: true
            columns: root.width > 640 ? 2 : 1
            columnSpacing: 24
            Repeater {
                model: root.now ? [["Из интернета", root.now.net.down], ["В интернет", root.now.net.up], ["Чтение с дисков", root.now.disk.read], ["Запись на диски", root.now.disk.write]] : []
                RowLayout {
                    id: flow
                    required property var modelData
                    Label { Layout.fillWidth: true; text: flow.modelData[0]; color: Theme.dim }
                    Label { text: Units.speed(flow.modelData[1]) }
                }
            }
        }
        Repeater {
            model: root.disks
            ColumnLayout {
                id: disk
                required property var modelData
                readonly property real part: modelData.used / Math.max(1, modelData.total)
                Layout.topMargin: 6
                spacing: 4
                RowLayout {
                    Label { Layout.fillWidth: true; text: disk.modelData.place === "/" ? "Место на системном диске" : "Место в " + disk.modelData.place; textFormat: Text.PlainText; color: Theme.dim }
                    Label { text: `свободно ${Units.size(disk.modelData.total - disk.modelData.used)} из ${Units.size(disk.modelData.total)}` }
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 6
                    radius: 3
                    color: Theme.hover
                    Rectangle { width: parent.width * disk.part; height: parent.height; radius: 3; color: disk.part > 0.9 ? Theme.danger : Theme.accent }
                }
            }
        }
    }
    RowLayout {
        spacing: 12
        Label { Layout.fillWidth: true; text: "Кто сколько берёт"; font.weight: Font.DemiBold }
        Choices {
            Layout.fillWidth: false
            Layout.preferredWidth: implicitWidth
            options: [{ value: "cpu", label: "Процессор" }, { value: "memory", label: "Память" }]
            value: root.sort
            onChosen: value => root.sort = value
        }
    }
    Card {
        Label { visible: root.now === null; text: "Замеряю"; color: Theme.dim }
        Repeater {
            // Строки переставляются, а не создаются заново: иначе нажатие попадало бы мимо
            model: ScriptModel { values: root.shown; objectProp: "key" }
            ColumnLayout {
                id: item
                required property var modelData
                readonly property bool open: root.opened === modelData.key
                spacing: 0
                Clickable {
                    Layout.fillWidth: true
                    implicitHeight: Math.max(50, words.implicitHeight + 14)
                    active: item.open
                    onClicked: root.opened = item.open ? "" : item.modelData.key
                    RowLayout {
                        anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                        spacing: 12
                        AppIcon { visible: item.modelData.app ? true : false; entry: item.modelData.app; size: 26 }
                        Icon {
                            visible: !item.modelData.app
                            Layout.leftMargin: 4
                            Layout.rightMargin: 4
                            color: Theme.dim
                            name: ({ game: "game", agent: "ai", desktop: "screen", service: "shield", kernel: "shield" })[item.modelData.kind] ?? "app"
                        }
                        ColumnLayout {
                            id: words
                            spacing: 1
                            Label { Layout.fillWidth: true; text: item.modelData.title; textFormat: Text.PlainText }
                            Label {
                                Layout.fillWidth: true
                                visible: text !== ""
                                text: item.modelData.about
                                textFormat: Text.PlainText
                                color: Theme.dim
                                font.pixelSize: Theme.fontSize - 1
                                wrapMode: item.open ? Text.Wrap : Text.NoWrap
                            }
                        }
                        Label { Layout.preferredWidth: 80; horizontalAlignment: Text.AlignRight; text: Units.percent(item.modelData.cpu); color: root.sort === "cpu" ? Theme.text : Theme.dim }
                        Label { Layout.preferredWidth: 70; horizontalAlignment: Text.AlignRight; text: Units.size(item.modelData.memory); color: root.sort === "memory" ? Theme.text : Theme.dim }
                    }
                }
                ColumnLayout {
                    visible: item.open
                    Layout.margins: 12
                    spacing: 6
                    Label {
                        text: Units.count(item.modelData.count, "процесс", "процесса", "процессов") + ", это "
                            + ({ program: "программа", game: "игра", agent: "агент ИИ", desktop: "часть рабочего стола", service: "служба системы", kernel: "основа системы" })[item.modelData.kind]
                        color: Theme.dim
                    }
                    Repeater {
                        model: item.open ? item.modelData.parts : []
                        RowLayout {
                            id: part
                            required property var modelData
                            Label { Layout.fillWidth: true; text: `${part.modelData.name}, номер ${part.modelData.pid}`; textFormat: Text.PlainText; color: Theme.dim }
                            Label { text: `${Units.percent(part.modelData.cpu)}, ${Units.size(part.modelData.memory)}`; color: Theme.dim }
                        }
                    }
                    Button {
                        visible: item.modelData.stop
                        danger: true
                        label: root.asked[item.modelData.key] ? "Закрыть силой" : "Закрыть программу"
                        onClicked: root.stop(item.modelData)
                    }
                }
            }
        }
        Button {
            visible: root.rows.length > 12
            label: root.everything ? "Показать только главное" : `Показать всё, ещё ${root.rows.length - 12}`
            onClicked: root.everything = !root.everything
        }
    }
}

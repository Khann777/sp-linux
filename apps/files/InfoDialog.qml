import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import "../Units.js" as Units

// Свойства одного или нескольких файлов
Dialog {
    id: root
    property var paths: []
    property var info: null
    signal run(string path, bool on)
    title: paths.length > 1 ? "Выбрано: " + paths.length : info?.name ?? "Свойства"
    wide: 520

    function load(): void { System.ask(["manage", "info", ...paths], answer => root.info = answer); }
    function ask(paths: var): void {
        [root.paths, root.info, root.visible] = [paths, null, true];
        forceActiveFocus();
        load();
    }
    readonly property var lines: !info || info.error ? [] : [
        ["Что это", info.kind], ["Размер", Units.size(info.size) + (info.count > 1 ? ", внутри " + Units.count(info.count - (paths.length === 1 ? 1 : 0), "объект", "объекта", "объектов") : "")],
        ["Где", info.folder], ["Ссылка на", info.link], ["Изменён", info.changed ? Qt.locale("ru_RU").toString(new Date(info.changed * 1000), "d MMMM yyyy, HH:mm") : ""],
        ["Владелец", info.owner], ["Права", info.rights], ["Скачан с", info.origin]
    ].filter(line => line[1])

    Label { visible: root.info === null; text: "Считаю"; color: Theme.dim }
    Label { visible: text !== ""; Layout.fillWidth: true; text: root.info?.error ?? ""; color: Theme.danger; wrapMode: Text.Wrap }
    Repeater {
        model: root.lines
        RowLayout {
            id: line
            required property var modelData
            spacing: 12
            Label { Layout.preferredWidth: 90; Layout.alignment: Qt.AlignTop; text: line.modelData[0]; color: Theme.dim }
            Label { Layout.fillWidth: true; text: line.modelData[1]; textFormat: Text.PlainText; wrapMode: Text.Wrap; maximumLineCount: 4 }
        }
    }
    SwitchRow {
        visible: (root.info?.file && root.info?.mine) ?? false
        label: "Можно запускать как программу"
        note: "Включайте только для файлов, которым доверяете"
        on: root.info?.run ?? false
        onClicked: root.run(root.paths[0], !on)
    }
    RowLayout {
        Item { Layout.fillWidth: true }
        Button { label: "Закрыть"; main: true; onClicked: root.close() }
    }
}

import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import "../Units.js" as Units

// Что лежит внутри копии. Отсюда возвращают одну папку, один файл или всё сразу
Dialog {
    id: root
    property var copy: null
    property string path: ""
    property var items: null
    property string problem: ""
    property var chosen: null
    signal restored(var answer)
    wide: 680

    readonly property string inside: copy && path !== copy.home ? path.slice(copy.home.length + 1) : ""
    readonly property string subject: chosen ? `«${chosen.name}»` : inside === "" ? "всё" : "всю папку"

    function ask(copy: var, when: string): void {
        [root.copy, root.title, root.visible] = [copy, "Копия: " + when, true];
        forceActiveFocus();
        go(copy.home);
    }
    function go(path: string): void {
        [root.path, items, problem, chosen] = [path, null, "", null];
        System.ask(["backup", "list", copy.id, path], answer => {
            // Пока ждали ответа, могли открыть другую папку
            if (path === root.path)
                [items, problem] = [answer.items ?? [], answer.error ?? ""];
        });
    }
    function restore(aside: bool): void {
        const action = { do: "restore", id: copy.id, home: copy.home, path: chosen?.path ?? path, folder: chosen?.folder ?? true, aside };
        close();
        System.run("Возвращаю из копии", ["backup", "do"], JSON.stringify(action), (ok, error, answer) => { if (ok) root.restored(Object.assign({ aside }, answer)); }, true);
    }

    RowLayout {
        spacing: 8
        Button { icon: "up"; enabled: root.inside !== ""; onClicked: root.go(root.path.slice(0, root.path.lastIndexOf("/"))) }
        Label { Layout.fillWidth: true; text: root.inside === "" ? "Домашняя папка" : root.inside; textFormat: Text.PlainText; elide: Text.ElideLeft; color: Theme.dim }
    }
    ListView {
        id: view
        Layout.fillWidth: true
        implicitHeight: 320
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.items ?? []
        delegate: Clickable {
            id: row
            required property var modelData
            width: ListView.view.width
            height: 36
            color: root.chosen === modelData ? Theme.line : hovered ? Theme.hover : "transparent"
            // Второе нажатие открывает папку, поэтому двойной щелчок тоже работает
            onClicked: {
                if (root.chosen !== modelData) root.chosen = modelData;
                else if (modelData.folder) root.go(modelData.path);
                else root.chosen = null;
            }
            RowLayout {
                anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                spacing: 10
                Image { source: Quickshell.iconPath(row.modelData.icon, "application-x-generic"); sourceSize: Qt.size(22, 22) }
                Label { Layout.fillWidth: true; text: row.modelData.name; textFormat: Text.PlainText }
                Label { text: Qt.locale("ru_RU").toString(new Date(row.modelData.time * 1000), "d MMM yyyy, HH:mm"); color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
                Label { Layout.preferredWidth: 70; horizontalAlignment: Text.AlignRight; text: row.modelData.folder ? "" : Units.size(row.modelData.size ?? 0); color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
            }
        }
        Label {
            anchors.centerIn: parent
            width: parent.width - 40
            horizontalAlignment: Text.AlignHCenter
            visible: text !== ""
            text: root.problem !== "" ? root.problem : root.items === null ? "Читаю копию" : root.items.length === 0 ? "Здесь пусто" : ""
            wrapMode: Text.Wrap
            color: root.problem !== "" ? Theme.danger : Theme.dim
        }
    }
    Label {
        Layout.fillWidth: true
        text: "«На место» вернёт только то, чего сейчас нет: нынешние файлы не заменятся. Чтобы достать старую версию файла, берите «В отдельную папку»"
        color: Theme.dim
        wrapMode: Text.Wrap
        elide: Text.ElideNone
    }
    RowLayout {
        spacing: 8
        Label { Layout.fillWidth: true; text: "Вернуть " + root.subject; textFormat: Text.PlainText }
        Button { label: "Закрыть"; onClicked: root.close() }
        Button { label: "На место"; enabled: root.items !== null && root.problem === "" && !System.busy; onClicked: root.restore(false) }
        Button { label: "В отдельную папку"; main: true; enabled: root.items !== null && root.problem === "" && !System.busy; onClicked: root.restore(true) }
    }
}

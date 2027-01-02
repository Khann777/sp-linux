import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Выбор программы для файла: сначала подходящие, потом остальные
Dialog {
    id: root
    property var item: null
    property string kind: ""
    property var fitting: []
    property bool always: false
    property bool everything: false
    signal launch(var command)
    title: item ? `Чем открыть «${item.name}»?` : ""

    function ask(item: var): void {
        [root.item, root.fitting, root.kind, root.always, root.everything, root.visible] = [item, [], "", false, false, true];
        forceActiveFocus();
        System.ask(["manage", "programs", item.path], answer => {
            fitting = (answer.programs ?? []).map(id => Apps.all.find(entry => entry.id === id)).filter(entry => entry);
            kind = answer.kind ?? "";
            everything = fitting.length === 0;
        });
    }
    function choose(entry: var): void {
        // Имя файла подставляет сам ярлык: %f, %u и подобное знает только он
        launch(["spctl", "manage", "open", entry.id, item.path]);
        if (always && kind)
            System.ask(["manage", "default", kind, entry.id], answer => { if (answer.error) System.error = answer.error; });
        close();
    }

    ListView {
        Layout.fillWidth: true
        implicitHeight: Math.min(contentHeight, 320)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.everything ? root.fitting.concat(Apps.all.filter(entry => !root.fitting.includes(entry) && /%[fFuU]/.test(entry.execString))) : root.fitting
        delegate: Clickable {
            id: app
            required property var modelData
            width: ListView.view.width
            height: 42
            onClicked: root.choose(modelData)
            RowLayout {
                anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                spacing: 12
                AppIcon { entry: app.modelData; size: 26 }
                Label { Layout.fillWidth: true; text: app.modelData.name; textFormat: Text.PlainText }
            }
        }
    }
    SwitchRow { visible: root.kind !== ""; label: "Всегда открывать так файлы этого типа"; on: root.always; onClicked: root.always = !root.always }
    RowLayout {
        spacing: 8
        Button { visible: !root.everything; label: "Другие программы"; onClicked: root.everything = true }
        Item { Layout.fillWidth: true }
        Button { label: "Отмена"; onClicked: root.close() }
    }
}

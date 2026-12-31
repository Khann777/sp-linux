import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Item {
    id: root
    anchors.fill: parent
    property var results: []
    property string asked: ""
    property var chosen: null
    // Список программ уже скачан
    property bool ready: false

    // Поиск идёт по файлу на диске, который раз в день обновляется
    Component.onCompleted: System.run("Обновляю список программ", ["refresh", "--old"], "", () => { ready = true; search(); })

    function search(): void {
        const text = field.text.trim();
        asked = text;
        if (text.length < 2) {
            results = [];
            return;
        }
        System.ask(["search", text], result => {
            // Пока искали, могли напечатать дальше
            if (text === root.asked)
                root.results = result.error ? [] : result;
        });
    }
    Timer { id: pause; interval: 200; onTriggered: root.search() }
    Connections {
        target: System
        function onFinishedChanged() { root.search(); }
    }

    ColumnLayout {
        visible: root.chosen === null
        anchors { fill: parent; margins: 24 }
        spacing: 14

        Field {
            id: field
            icon: "search"
            placeholder: "Название или задача: видео, рисование, telegram"
            onTextChanged: pause.restart()
            onAccepted: root.search()
            Component.onCompleted: input.forceActiveFocus()
        }
        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            model: root.results
            delegate: Clickable {
                id: row
                required property var modelData
                width: ListView.view.width
                height: 64
                onClicked: root.chosen = modelData

                RowLayout {
                    anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
                    spacing: 14
                    AppIcon { entry: row.modelData; size: 40 }
                    ColumnLayout {
                        spacing: 2
                        Label { Layout.fillWidth: true; text: row.modelData.name; textFormat: Text.PlainText; font.weight: Font.DemiBold }
                        Label { Layout.fillWidth: true; text: row.modelData.summary; textFormat: Text.PlainText; color: Theme.dim }
                    }
                    Label {
                        text: row.modelData.sources.some(source => source.installed) ? "установлена" : row.modelData.sources.map(source => source.from === "debian" ? "Debian" : "Flathub").join(", ")
                        color: Theme.dim
                        font.pixelSize: Theme.fontSize - 1
                    }
                }
            }
        }
        Label {
            visible: root.results.length === 0
            Layout.alignment: Qt.AlignHCenter
            Layout.bottomMargin: 200
            color: Theme.dim
            text: !root.ready ? "Готовлю список программ" : root.asked.length < 2 ? "Начните печатать название" : "Ничего не нашлось. Если программа скачана файлом, откройте его двойным нажатием"
        }
    }

    Loader {
        anchors.fill: parent
        active: root.chosen !== null
        sourceComponent: AppPage {
            app: root.results.find(item => item.id === root.chosen.id) ?? root.chosen
            onBack: root.chosen = null
        }
    }
}

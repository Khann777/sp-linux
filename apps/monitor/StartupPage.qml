import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Что работает без участия человека: автозапуск, службы, задачи по расписанию
Page {
    id: root
    title: "Запускается само"
    property var state: null
    property var programs: []
    property string error: ""

    function load(): void {
        System.ask(["autostart"], answer => programs = answer.error ? [] : answer);
        System.ask(["monitor", "startup"], answer => { error = answer.error ?? ""; state = answer; });
    }
    function when(seconds: real): string { return Qt.locale("ru_RU").toString(new Date(seconds * 1000), "d MMMM, HH:mm"); }
    Component.onCompleted: load()

    component Line: ColumnLayout {
        property alias name: first.text
        property alias about: second.text
        spacing: 1
        Layout.bottomMargin: 6
        Label { id: first; Layout.fillWidth: true; textFormat: Text.PlainText }
        Label { id: second; visible: text !== ""; Layout.fillWidth: true; textFormat: Text.PlainText; color: Theme.dim; font.pixelSize: Theme.fontSize - 1; wrapMode: Text.Wrap }
    }

    Card {
        title: "Программы"
        note: root.programs.length === 0 ? "Вместе с рабочим столом ничего не запускается. Добавить программу можно в настройках, раздел «Автозапуск»" : "Запускаются после входа. Изменения сработают при следующем входе"
        Repeater {
            model: root.programs
            RowLayout {
                id: program
                required property var modelData
                spacing: 8
                AppIcon { entry: program.modelData; size: 28 }
                SwitchRow {
                    label: program.modelData.name
                    note: program.modelData.comment
                    on: program.modelData.on
                    onClicked: System.ask(["autostart", on ? "off" : "on", program.modelData.id], answer => { root.error = answer.error ?? ""; if (!answer.error) root.programs = answer; })
                }
            }
        }
    }
    Label { visible: root.error !== ""; Layout.fillWidth: true; text: root.error; color: Theme.danger; wrapMode: Text.Wrap }
    Label { visible: root.state === null; text: "Читаю список служб"; color: Theme.dim }
    Card {
        visible: (root.state?.services?.length ?? 0) > 0
        title: "Службы, которые работают сейчас"
        note: "Это части системы. Сколько они берут, видно на странице «Нагрузка»"
        Repeater {
            model: root.state?.services ?? []
            Line { required property var modelData; name: modelData.title; about: modelData.about }
        }
    }
    Card {
        visible: (root.state?.timers?.length ?? 0) > 0
        title: "По расписанию"
        note: "Включаются ненадолго, делают своё дело и завершаются"
        Repeater {
            model: root.state?.timers ?? []
            Line {
                required property var modelData
                name: modelData.title
                about: [modelData.about, modelData.last ? "последний раз " + root.when(modelData.last) : "", modelData.next ? "следующий " + root.when(modelData.next) : ""].filter(text => text).join(". ").replace(/\. (.)/g, (all, letter) => ". " + letter.toUpperCase())
            }
        }
    }
}

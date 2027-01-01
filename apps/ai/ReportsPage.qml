import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Что помощник смотрел и менял, на что это разрешили, и кнопка «Отменить»
Page {
    id: root
    title: "Что сделано"
    property var reports: null

    function load(): void {
        System.ask(["ai", "reports"], answer => root.reports = answer.error ? [] : answer);
    }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged(): void { root.load(); }
    }

    readonly property var allowed: ({ once: "разрешили вы", session: "разрешено на разговор", always: "разрешено всегда", no: "вы отказали" })

    Label {
        visible: root.reports !== null && root.reports.length === 0
        text: "Пока пусто. Здесь появится каждая просьба к помощнику"
        color: Theme.dim
    }
    Repeater {
        model: root.reports ?? []
        Card {
            id: report
            required property var modelData
            title: Qt.formatDateTime(new Date(modelData.time * 1000), "d MMMM, HH:mm") + ": " + modelData.request.slice(0, 80)
            note: modelData.answer

            Repeater {
                model: report.modelData.looked
                Label { required property string modelData; Layout.fillWidth: true; text: "Смотрел: " + modelData; textFormat: Text.PlainText; color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
            }
            Repeater {
                model: report.modelData.steps
                ColumnLayout {
                    id: step
                    required property var modelData
                    spacing: 1
                    Label {
                        Layout.fillWidth: true
                        text: (step.modelData.undone ? "Отменено: " : step.modelData.allowed === "no" ? "Не сделано: " : step.modelData.ok ? "Сделано: " : "Не вышло: ") + step.modelData.title
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                    }
                    Label {
                        Layout.fillWidth: true
                        text: [...step.modelData.details, step.modelData.error, root.allowed[step.modelData.allowed]].filter(text => text).join(". ")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                        color: Theme.dim
                        font.pixelSize: Theme.fontSize - 1
                    }
                }
            }
            RowLayout {
                spacing: 12
                Label {
                    Layout.fillWidth: true
                    visible: report.modelData.cost > 0
                    text: (Assistant.status?.subscription ? "По ценам API это было бы " : "Стоило около ") + report.modelData.cost.toFixed(2) + " $"
                    color: Theme.dim
                    font.pixelSize: Theme.fontSize - 1
                }
                Button {
                    visible: report.modelData.steps.some(step => step.undo && step.ok && !step.undone)
                    enabled: !System.busy
                    icon: "back"
                    label: "Отменить"
                    onClicked: System.run("Возвращаю как было", ["ai", "undo", report.modelData.id], "", null)
                }
            }
        }
    }
    Button {
        visible: (root.reports?.length ?? 0) > 0
        icon: "trash"
        label: "Очистить историю"
        onClicked: System.ask(["ai", "clear"], () => root.load())
    }
}

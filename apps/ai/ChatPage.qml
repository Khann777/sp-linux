import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Помощник: просьба словами, карточка с планом, согласие, результат
Item {
    id: root
    anchors.fill: parent
    signal setup

    readonly property var status: Assistant.status
    readonly property bool ready: Assistant.ready
    // Все, кто готов работать
    readonly property var able: (status?.providers ?? []).filter(ai => ai.installed && ai.signed_in)

    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: bottom.top; margins: 20 }
        clip: true
        spacing: 10
        boundsBehavior: Flickable.StopAtBounds
        model: Assistant.talk
        onCountChanged: Qt.callLater(positionViewAtEnd)

        delegate: Item {
            id: entry
            required property var model
            width: ListView.view.width
            height: body.item ? body.item.implicitHeight : 0

            Loader {
                id: body
                width: parent.width
                sourceComponent: entry.model.type === "plan" ? plan : entry.model.type === "report" ? report : line
            }
            Component {
                id: line
                Rectangle {
                    readonly property string type: entry.model.type
                    implicitHeight: words.implicitHeight + (type === "look" ? 0 : 20)
                    radius: Theme.radius
                    color: type === "user" ? Theme.hover : "transparent"
                    // Кто сказал: подписываем, когда ИИ несколько
                    readonly property string who: type === "text" && root.able.length > 1 ? entry.model.who : ""
                    TextEdit {
                        id: words
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: parent.type === "look" ? 2 : 12 }
                        text: parent.type === "look" ? "· " + entry.model.text : (parent.who ? parent.who + ": " : "") + entry.model.text
                        textFormat: TextEdit.PlainText
                        wrapMode: TextEdit.Wrap
                        readOnly: true
                        selectByMouse: true
                        color: parent.type === "error" ? Theme.danger : parent.type === "look" ? Theme.dim : Theme.text
                        selectionColor: Theme.accent
                        selectedTextColor: Theme.accentText
                        font.family: Theme.font
                        font.pixelSize: parent.type === "look" ? Theme.fontSize - 1 : Theme.fontSize + 1
                    }
                }
            }
            Component {
                id: plan
                PlanView {
                    summary: entry.model.text
                    card: entry.model.card
                    limit: entry.model.limit
                    steps: JSON.parse(entry.model.steps)
                    utility: entry.model.utility ? JSON.parse(entry.model.utility) : null
                    answer: entry.model.state
                }
            }
            Component {
                id: report
                RowLayout {
                    Item { Layout.fillWidth: true }
                    Button {
                        enabled: !System.busy
                        icon: "back"
                        label: "Отменить изменения"
                        onClicked: System.run("Возвращаю как было", ["ai", "undo", entry.model.card], "", null)
                    }
                }
            }
        }
    }

    // Пустое окно: с чего начать
    ColumnLayout {
        anchors.centerIn: list
        width: Math.min(460, list.width)
        spacing: 12
        visible: Assistant.talk.count === 0 && root.status !== null

        Icon { name: "ai"; size: 48; color: Theme.accent; Layout.alignment: Qt.AlignHCenter }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            text: root.status?.game ? "Идёт игра. Помощник молчит и не мешает"
                : !root.ready ? "Сначала выберите ИИ: Claude, ChatGPT или Gemini, установите его и войдите"
                : "Напишите, что сделать. Перед любым изменением появится карточка, и без вашего согласия ничего не поменяется"
        }
        Button {
            Layout.alignment: Qt.AlignHCenter
            visible: root.status !== null && !root.ready
            main: true
            label: "Настроить"
            onClicked: root.setup()
        }
        Repeater {
            model: root.ready && !root.status?.game ? ["Почему компьютер тормозит?", "Пропал звук", "Что занимает место на диске?", "Что у меня на экране?", "Сделай тёмную тему и текст покрупнее"] : []
            ListRow {
                required property string modelData
                icon: "play"
                label: modelData
                onClicked: Assistant.ask(modelData)
            }
        }
    }

    ColumnLayout {
        id: bottom
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
        spacing: 6

        Label {
            visible: Assistant.busy
            text: Assistant.doing + "…"
            textFormat: Text.PlainText
            color: Theme.accent
        }
        // Кому поручить просьбу. Видно, только когда готовы хотя бы двое
        Flow {
            visible: root.able.length > 1
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: root.able
                Button {
                    required property var modelData
                    readonly property int place: Assistant.team.indexOf(modelData.id)
                    enabled: !Assistant.busy
                    main: place >= 0
                    label: modelData.name + (place === 0 && Assistant.team.length > 1 ? " · ведущий" : "")
                    onClicked: Assistant.pick(modelData.id, false)
                }
            }
            Repeater {
                model: Assistant.team.length > 1 ? root.able.filter(ai => Assistant.team.indexOf(ai.id) > 0) : []
                Button {
                    required property var modelData
                    enabled: !Assistant.busy
                    label: "Ведущим " + modelData.name
                    onClicked: Assistant.pick(modelData.id, true)
                }
            }
        }
        Label {
            visible: Assistant.team.length > 1 && root.able.length > 1
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.dim
            font.pixelSize: Theme.fontSize - 1
            text: "Разговор получат все выбранные, и каждый тратит свой лимит. Менять систему может только ведущий, с вашего согласия"
        }
        RowLayout {
            spacing: 8
            Field {
                id: field
                focus: true
                enabled: root.ready && !root.status?.game
                placeholder: "Что сделать?"
                onAccepted: {
                    if (Assistant.busy)
                        return;
                    Assistant.ask(text);
                    text = "";
                }
            }
            Button {
                visible: Assistant.busy
                label: "Стоп"
                icon: "close"
                onClicked: Assistant.stop()
            }
            Button {
                visible: !Assistant.busy && Assistant.talk.count > 0
                label: "Новый разговор"
                icon: "plus"
                onClicked: Assistant.fresh()
            }
        }
    }
}

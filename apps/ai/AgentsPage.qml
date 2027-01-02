import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Агенты: кто работает, над чем, сколько берёт памяти и денег, и «Стоп»
Page {
    id: root
    title: "Агенты"
    property var agents: null
    property var folders: []
    // Открытая папка в выборе или null
    property var picker: null
    property string error: ""

    function load(): void {
        System.ask(["agents"], answer => root.agents = answer.error ? [] : answer);
    }
    function browse(path: string): void {
        System.ask(["folders", path], answer => {
            root.error = answer.error ?? "";
            if (!answer.error)
                root.picker = answer;
        });
    }
    function start(): void {
        const task = { task: goal.text, folders: root.folders };
        System.run("Запускаю агента", ["agents", "start"], JSON.stringify(task), ok => {
            if (ok) {
                goal.text = "";
                root.folders = [];
            }
            root.load();
        });
    }
    Component.onCompleted: load()
    // Только пока страница открыта и кто-то работает
    Timer {
        interval: 3000
        repeat: true
        running: root.agents?.some(agent => agent.state === "work") ?? false
        onTriggered: root.load()
    }

    readonly property var states: ({ work: "Работает", done: "Закончил", error: "Не справился", stopped: "Остановлен" })

    Card {
        title: "Новое задание"
        note: "Агент работает сам, в изоляции: видит только выбранные папки и может их менять. Прав администратора у него нет, интернет есть"
        Field {
            id: goal
            placeholder: "Что сделать?"
        }
        Repeater {
            model: root.folders
            RowLayout {
                id: chosen
                required property string modelData
                Label { Layout.fillWidth: true; text: chosen.modelData; textFormat: Text.PlainText }
                Button { label: "Убрать"; onClicked: root.folders = root.folders.filter(path => path !== chosen.modelData) }
            }
        }
        RowLayout {
            spacing: 8
            Button {
                label: root.picker ? "Закрыть выбор" : "Открыть папку агенту"
                onClicked: root.picker ? root.picker = null : root.browse("")
            }
            Item { Layout.fillWidth: true }
            Button {
                main: true
                enabled: goal.text.trim() !== "" && !System.busy && Assistant.ready
                label: "Запустить"
                onClicked: root.start()
            }
        }
        ColumnLayout {
            visible: root.picker !== null
            Layout.fillWidth: true
            spacing: 2
            RowLayout {
                spacing: 8
                Button { visible: root.picker?.up ? true : false; icon: "back"; label: "Выше"; onClicked: root.browse(root.picker.up) }
                Label { Layout.fillWidth: true; text: root.picker?.show ?? ""; textFormat: Text.PlainText }
                Button {
                    enabled: root.picker?.problem === ""
                    label: "Выбрать эту"
                    onClicked: {
                        const path = root.picker.path;
                        if (!root.folders.includes(path))
                            root.folders = [...root.folders, path];
                        root.picker = null;
                    }
                }
            }
            Repeater {
                model: root.picker?.folders.slice(0, 200) ?? []
                ListRow {
                    required property string modelData
                    icon: "file"
                    label: modelData
                    onClicked: root.browse(root.picker.path + "/" + modelData)
                }
            }
        }
        Label { visible: root.error !== ""; Layout.fillWidth: true; text: root.error; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: Theme.danger }
    }

    Label {
        visible: root.agents !== null && root.agents.length === 0
        text: "Агентов пока не было"
        color: Theme.dim
    }
    Repeater {
        model: root.agents ?? []
        Card {
            id: agent
            required property var modelData
            readonly property bool working: modelData.state === "work"
            title: (modelData.paused ? "На паузе" : root.states[modelData.state] ?? modelData.state) + ": " + modelData.task.slice(0, 90)
            note: working ? modelData.now : modelData.result

            Label {
                Layout.fillWidth: true
                color: Theme.dim
                font.pixelSize: Theme.fontSize - 1
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                text: [
                    ({ claude: "Claude", chatgpt: "ChatGPT", gemini: "Gemini" })[agent.modelData.ai],
                    Qt.formatDateTime(new Date(agent.modelData.time * 1000), "d MMMM, HH:mm"),
                    agent.working ? "память " + Math.round(agent.modelData.memory / 1e6) + " МБ" : "",
                    agent.working ? "процессор " + agent.modelData.cpu_seconds + " с" : "",
                    agent.modelData.cost > 0 ? agent.modelData.cost.toFixed(2) + " $ по оценке" : "",
                    agent.modelData.folders.join(", ")
                ].filter(text => text).join(", ")
            }
            RowLayout {
                spacing: 8
                Button { visible: agent.working; danger: true; label: "Стоп"; icon: "close"; onClicked: System.ask(["agents", "stop", agent.modelData.id], () => root.load()) }
                Button { label: "Что он сделал в своей папке"; onClicked: Quickshell.execDetached(["sp-open", "files", agent.modelData.work]) }
                Button { visible: !agent.working; label: "Удалить"; icon: "trash"; onClicked: confirm.ask("Удалить агента?", "Его папка с результатами тоже удалится. Вернуть будет нельзя", "Удалить", () => System.ask(["agents", "remove", agent.modelData.id], () => root.load())) }
            }
        }
    }
    Confirm { id: confirm; parent: root }
}

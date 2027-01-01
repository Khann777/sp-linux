import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import qs.apps.ai
import "Kinds.js" as Kinds

// Установка ИИ, вход и всё, что разрешено
Page {
    id: root
    title: "Права"
    readonly property var status: Assistant.status
    readonly property var rules: status?.rules ?? null
    property string changeError: ""

    function change(args: var): void {
        System.ask(["ai", ...args], answer => {
            root.changeError = answer.error ?? "";
            if (!answer.error)
                Assistant.status = answer;
        });
    }
    Component.onCompleted: Assistant.refresh()
    Connections {
        target: System
        function onFinishedChanged(): void { Assistant.refresh(); }
    }

    Label { visible: root.status === null; text: "Проверяю"; color: Theme.dim }

    Repeater {
        model: root.status?.providers ?? []
        ProviderCard {
            required property var modelData
            ai: modelData
        }
    }

    Label { visible: root.changeError !== ""; Layout.fillWidth: true; text: root.changeError; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: Theme.danger }

    Card {
        visible: root.rules !== null
        title: "Что помощник читает без вопроса"
        note: "Менять что-либо без вашего согласия он не может ни при каком выборе"
        Choices {
            value: root.rules?.access
            options: [{ value: "home", label: "Всё, кроме паролей" }, { value: "all", label: "Вообще всё" }, { value: "folders", label: "Только открытые папки" }]
            onChosen: value => root.change(["access", value])
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.dim
            text: root.rules?.access === "all" ? "Доступны все ваши файлы, включая ключи и данные браузера"
                : root.rules?.access === "folders" ? "Личные файлы видны, только когда вы разрешили папку"
                : "Личные и системные файлы видны. Скрытые папки, пароли и ключи закрыты"
        }
    }

    Card {
        visible: root.rules !== null
        title: "Проверка скачанного"
        SwitchRow {
            label: "Показывать скачанные файлы ИИ перед установкой"
            note: "Уходит не сам файл, а сведения о нём: имя, откуда скачан, подпись, права. Это совет, антивирус он не заменяет"
            on: root.rules?.check_downloads ?? false
            onClicked: root.change(["check-downloads", on ? "off" : "on"])
        }
    }

    Card {
        visible: root.rules !== null
        title: "Разрешено без вопроса"
        note: root.rules?.always.length === 0 && Assistant.session.length === 0 ? "Ничего: помощник спрашивает каждый раз" : ""
        Repeater {
            model: root.rules?.always ?? []
            RowLayout {
                id: forever
                required property string modelData
                Label { Layout.fillWidth: true; text: Kinds.name(forever.modelData) + " (всегда)"; textFormat: Text.PlainText }
                Button { label: "Отозвать"; onClicked: root.change(["revoke", forever.modelData]) }
            }
        }
        Repeater {
            model: Assistant.session
            RowLayout {
                id: now
                required property string modelData
                Label { Layout.fillWidth: true; text: Kinds.name(now.modelData) + " (до конца разговора)"; textFormat: Text.PlainText }
                Button { label: "Отозвать"; onClicked: Assistant.revoke(now.modelData) }
            }
        }
        Button {
            visible: (root.rules?.always.length ?? 0) > 0
            label: "Отозвать все «всегда»"
            onClicked: root.change(["revoke", "all"])
        }
    }

    Card {
        visible: root.status?.space ? true : false
        title: "Место для ИИ на диске"
        note: {
            const space = root.status?.space;
            if (!space)
                return "";
            const used = (space.used / 1e9).toFixed(2) + " ГБ занято";
            const text = space.limit_gb > 0 ? used + " из " + space.limit_gb + " ГБ" : used + ", предела нет";
            return space.separate ? text : text + ". Отдельное место создаётся только при установке системы";
        }
        Choices {
            visible: root.status?.space?.separate === true
            enabled: !System.busy
            value: root.status?.space?.limit_gb
            options: [20, 50, 100, 0].map(gb => ({ value: gb, label: gb === 0 ? "Без предела" : gb + " ГБ" }))
            onChosen: value => System.perform("Меняю место для ИИ", { do: "ai-space", gb: value }, null)
        }
    }

    Card {
        visible: root.rules !== null
        title: "Дополнительно"
        Label { text: "Модель Claude"; color: Theme.dim }
        Choices {
            value: root.rules?.model
            options: [{ value: "", label: "Как у Claude Code" }, { value: "opus", label: "Opus" }, { value: "sonnet", label: "Sonnet" }, { value: "haiku", label: "Haiku" }]
            onChosen: value => root.change(["model", value])
        }
        Label { text: "Предел расхода на одного агента Claude, $"; color: Theme.dim }
        Choices {
            value: root.rules?.budget
            options: [1, 5, 20, 50].map(sum => ({ value: sum, label: String(sum) }))
            onChosen: value => root.change(["budget", String(value)])
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.dim
            text: "С начала месяца по оценке Claude Code: " + (root.status?.month ?? 0).toFixed(2) + " $ (только Claude; по подписке отдельно не платится). Расход ChatGPT и Gemini смотрите на их сайтах"
        }
    }
}

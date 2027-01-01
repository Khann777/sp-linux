import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import qs.apps.ai
import "Kinds.js" as Kinds

// Установка Claude Code, вход и всё, что разрешено ИИ
Page {
    id: root
    title: "Права"
    readonly property var status: Assistant.status
    readonly property var rules: status?.rules ?? null
    property bool signing: false
    property string address: ""
    property string loginError: ""
    property string changeError: ""

    function change(args: var): void {
        System.ask(["ai", ...args], answer => {
            root.changeError = answer.error ?? "";
            if (!answer.error)
                Assistant.status = answer;
        });
    }
    function signIn(console: bool): void {
        [signing, address, loginError] = [true, "", ""];
        login.command = console ? ["spctl", "ai", "login", "console"] : ["spctl", "ai", "login"];
        login.running = true;
    }
    Component.onCompleted: Assistant.refresh()
    Connections {
        target: System
        function onFinishedChanged(): void { Assistant.refresh(); }
    }

    Process {
        id: login
        stdinEnabled: true
        stdout: SplitParser {
            onRead: line => {
                const event = JSON.parse(line);
                if (event.url)
                    root.address = event.url;
                else if (event.done && !event.ok)
                    root.loginError = event.error;
            }
        }
        onExited: {
            root.signing = false;
            Assistant.refresh();
        }
    }

    Label { visible: root.status === null; text: "Проверяю"; color: Theme.dim }

    Card {
        visible: root.status !== null && !root.status.installed
        title: "Claude Code не установлен"
        note: "Это программа компании Anthropic, на ней работает помощник. Скачивается с их сервера, лицензия их. Нужна подписка Claude или оплата по запросам. Всё, что помощник читает, уходит в Anthropic. Без него система работает полностью"
        Button {
            main: true
            enabled: !System.busy
            icon: "install"
            label: "Установить Claude Code"
            onClicked: System.perform("Устанавливаю Claude Code", { do: "ai-install" }, null)
        }
    }

    Card {
        visible: root.status?.installed === true && !root.status.signed_in
        title: "Вход в Claude"
        note: "Откроется браузер, вход идёт на сайте Anthropic. Пароль через SP Linux не проходит"
        Flow {
            visible: !root.signing
            Layout.fillWidth: true
            spacing: 8
            Button { main: true; label: "Войти по подписке"; onClicked: root.signIn(false) }
            Button { label: "Оплата по запросам"; onClicked: root.signIn(true) }
        }
        Label {
            visible: root.signing
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: root.address === "" ? "Открываю страницу входа" : "Войдите в браузере. Если сайт покажет код, вставьте его сюда и нажмите Enter"
        }
        Field {
            visible: root.signing && root.address !== ""
            placeholder: "Код со страницы"
            onAccepted: {
                login.write(text + "\n");
                text = "";
            }
        }
        RowLayout {
            visible: root.signing
            Button { label: "Отмена"; onClicked: login.running = false }
        }
        Label { visible: text !== ""; Layout.fillWidth: true; text: root.loginError; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: Theme.danger }
    }

    Card {
        visible: root.status?.signed_in === true
        title: "Вход выполнен"
        note: (root.status?.account || "Учётная запись Anthropic") + (root.status?.subscription ? ", по подписке" : ", оплата по запросам")
        Button {
            label: "Выйти"
            icon: "logout"
            onClicked: System.ask(["ai", "logout"], () => Assistant.refresh())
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
            label: "Показывать скачанные файлы Claude перед установкой"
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
        Label { text: "Модель"; color: Theme.dim }
        Choices {
            value: root.rules?.model
            options: [{ value: "", label: "Как у Claude Code" }, { value: "opus", label: "Opus" }, { value: "sonnet", label: "Sonnet" }, { value: "haiku", label: "Haiku" }]
            onChosen: value => root.change(["model", value])
        }
        Label { text: "Предел расхода на одного агента, $"; color: Theme.dim }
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
            text: "С начала месяца по оценке Claude Code: " + (root.status?.month ?? 0).toFixed(2) + " $" + (root.status?.subscription ? " (по подписке отдельно не платится)" : "")
        }
    }
}

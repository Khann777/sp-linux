import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Один ИИ: установка, вход и выход
Card {
    id: root
    // { id, name, company, installed, signed_in, subscription, account }
    required property var ai
    property bool signing: false
    property string address: ""
    property string problem: ""

    // Как у кого устроены установка и вход
    readonly property var about: ({
        "claude": { what: "Claude Code компании Anthropic. Нужна подписка Claude или оплата по запросам", paid: "Оплата по запросам", key: false },
        "chatgpt": { what: "Codex компании OpenAI, около 150 МБ. Нужна подписка ChatGPT или ключ API", paid: "", key: true },
        "gemini": { what: "Gemini CLI компании Google и Node.js из Debian. Нужен ключ API с aistudio.google.com: вход обычной учётной записью Google там закрыт", paid: "", key: true }
    })[ai.id]
    readonly property bool chosen: Assistant.status?.choice === ai.id

    title: ai.name + (ai.signed_in ? ": готов" : "")
    note: !ai.installed ? about.what + ". Всё, что он читает, уходит в " + ai.company + (chosen ? ". Вы выбрали его при установке системы" : "")
        : ai.signed_in ? (ai.account || "Вход выполнен") + (ai.subscription ? ", по подписке" : ", оплата по запросам") : "Установлен, нужен вход"

    function signIn(paid: bool, key: string): void {
        [signing, address, problem] = [true, "", ""];
        login.command = paid ? ["spctl", "ai", "login", root.ai.id, "paid"] : ["spctl", "ai", "login", root.ai.id];
        login.running = true;
        if (key !== "")
            login.write(key + "\n");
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
                    root.problem = event.error;
            }
        }
        onExited: {
            root.signing = false;
            Assistant.refresh();
        }
    }

    Button {
        visible: !root.ai.installed
        main: true
        enabled: !System.busy
        icon: "install"
        label: "Установить"
        onClicked: System.perform("Устанавливаю " + root.ai.name, { do: "ai-install", ai: root.ai.id }, null)
    }

    Flow {
        visible: root.ai.installed && !root.ai.signed_in && !root.signing && root.ai.id !== "gemini"
        Layout.fillWidth: true
        spacing: 8
        Button { main: true; label: "Войти по подписке"; onClicked: root.signIn(false, "") }
        Button { visible: root.about.paid !== ""; label: root.about.paid; onClicked: root.signIn(true, "") }
    }
    Field {
        visible: root.ai.installed && !root.ai.signed_in && !root.signing && root.about.key
        placeholder: "Ключ API: вставьте и нажмите Enter"
        echoMode: TextInput.Password
        onAccepted: {
            if (text !== "")
                root.signIn(true, text);
            text = "";
        }
    }
    Label {
        visible: root.signing
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: root.address === "" ? "Проверяю" : "Войдите в браузере. Пароль через SP Linux не проходит. Если сайт покажет код, вставьте его сюда"
    }
    Field {
        visible: root.signing && root.address !== "" && root.ai.id === "claude"
        placeholder: "Код со страницы"
        onAccepted: {
            login.write(text + "\n");
            text = "";
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 8
        Button { visible: root.signing; label: "Отмена"; onClicked: login.running = false }
        Button {
            visible: root.ai.signed_in
            label: "Выйти"
            icon: "logout"
            onClicked: System.ask(["ai", "logout", root.ai.id], () => Assistant.refresh())
        }
        Button {
            visible: root.ai.installed && !root.signing
            enabled: !System.busy
            label: "Удалить программу"
            icon: "trash"
            onClicked: System.perform("Удаляю " + root.ai.name, { do: "ai-remove", ai: root.ai.id }, null)
        }
    }
    Label { visible: text !== ""; Layout.fillWidth: true; text: root.problem; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: Theme.danger }
}

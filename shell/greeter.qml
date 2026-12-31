//@ pragma IconTheme Adwaita
// Экран входа. Запускается службой greetd от отдельного пользователя _greetd,
// пароль проверяет сама greetd, здесь только окно. Смотри packages/sp-shell/files/sp-greeter.
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets
import qs.login

ShellRoot {
    id: root
    property var users: []
    property int chosen: 0
    property string message
    property string secret
    signal retry

    // Обычные пользователи имеют номера от 1000. Берём полное имя, если оно задано.
    FileView {
        path: "/etc/passwd"
        onLoaded: root.users = text().split("\n").map(line => line.split(":"))
            .filter(item => item.length > 6 && item[2] >= 1000 && item[2] < 60000 && !/nologin|false/.test(item[6]))
            .map(item => ({ login: item[0], name: item[4].split(",")[0] || item[0] }))
    }

    Connections {
        target: Greetd
        function onAuthMessage(message, error, responseRequired, echoResponse) {
            if (responseRequired)
                Greetd.respond(root.secret);
        }
        function onAuthFailure(message) {
            root.secret = "";
            root.message = "Пароль не подошёл";
            root.retry();
        }
        function onError(error) {
            root.secret = "";
            // После неверного пароля приходит и эта ошибка, но причина уже названа
            root.message = root.message || "Не удалось войти, попробуйте ещё раз";
            root.retry();
        }
        function onReadyToLaunch() {
            root.secret = "";
            Greetd.launch(["sp-session"]);
        }
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: window
            required property var modelData
            readonly property bool main: modelData === Quickshell.screens[0]
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.namespace: "sp-greeter"
            WlrLayershell.keyboardFocus: main ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

            LoginScreen {
                id: view
                anchors.fill: parent
                showForm: window.main
                user: root.users[root.chosen]?.name ?? ""
                message: root.message
                isError: root.message !== ""
                busy: Greetd.state !== GreetdState.Inactive
                onSubmit: password => {
                    root.secret = password;
                    root.message = "";
                    Greetd.createSession(root.users[root.chosen].login);
                }
                Connections {
                    target: root
                    function onRetry() { view.clear(); }
                }

                Repeater {
                    model: window.main && root.users.length > 1 ? root.users : []
                    BarButton {
                        required property var modelData
                        required property int index
                        icon: "user"
                        label: modelData.name
                        active: root.chosen === index
                        onClicked: { root.chosen = index; root.message = ""; view.clear(); }
                    }
                }
                BarButton {
                    visible: window.main && Keyboard.label !== ""
                    label: Keyboard.label
                    onClicked: Keyboard.next()
                }
                BarButton {
                    visible: window.main
                    icon: "restart"
                    label: "Перезагрузить"
                    onClicked: Quickshell.execDetached(["systemctl", "reboot"])
                }
                BarButton {
                    visible: window.main
                    icon: "power"
                    label: "Выключить"
                    onClicked: Quickshell.execDetached(["systemctl", "poweroff"])
                }
            }
        }
    }
}

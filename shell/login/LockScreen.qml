import Quickshell
import Quickshell.Services.Pam
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Блокировка. Hyprland сам прячет окна и не отдаёт им клавиши, пока экран заперт.
Scope {
    id: root
    property string message
    property string secret

    PamContext {
        id: pam
        // Файл /etc/pam.d/sp-lock: только проверка пароля
        config: "sp-lock"
        onPamMessage: {
            if (responseRequired)
                respond(root.secret);
        }
        onCompleted: result => {
            root.secret = "";
            if (result === PamResult.Success) {
                root.message = "";
                Lock.unlock();
            } else {
                root.message = result === PamResult.MaxTries ? "Слишком много попыток, подождите" : "Пароль не подошёл";
                root.retry();
            }
        }
        onError: { root.message = "Проверка пароля не запустилась"; root.retry(); }
    }
    signal retry

    WlSessionLock {
        locked: Lock.locked

        WlSessionLockSurface {
            color: Theme.denim
            LoginScreen {
                id: view
                anchors.fill: parent
                user: Quickshell.env("USER") ?? ""
                message: root.message
                isError: root.message !== ""
                busy: pam.active
                onSubmit: password => {
                    root.secret = password;
                    pam.start();
                }
                Connections {
                    target: root
                    function onRetry() { view.clear(); }
                }
                BarButton {
                    visible: Keyboard.label !== ""
                    label: Keyboard.label
                    onClicked: Keyboard.next()
                }
            }
        }
    }
}

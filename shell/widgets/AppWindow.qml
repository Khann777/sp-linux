import Quickshell
import Quickshell.Io
import QtQuick
import qs.services

// Окно своего приложения. Закрыли окно - программа завершилась.
// Второй запуск (sp-open) не создаёт новое окно, а присылает сюда свой запрос.
FloatingWindow {
    id: root
    default property alias content: body.data
    signal opened(string what)

    implicitWidth: 1040
    implicitHeight: 720
    minimumSize: Qt.size(640, 420)
    color: Theme.background

    // Закрыть можно в любой момент: действие службы от окна не зависит
    onClosed: Qt.quit()
    Component.onCompleted: {
        Quickshell.watchFiles = false;
        opened(Quickshell.env("SP_OPEN") ?? "");
    }

    IpcHandler {
        target: "app"
        function open(what: string): void {
            root.opened(what);
            Quickshell.execDetached(["hyprctl", "dispatch", `hl.dsp.focus({ window = "title:^${root.title}$" })`]);
        }
    }

    FocusScope {
        id: body
        anchors.fill: parent
        focus: true
    }
}

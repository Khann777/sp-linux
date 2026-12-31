pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Заперт ли экран. Отметка в файле нужна на случай сбоя: если оболочка упадёт
// и запустится заново, экран снова будет заперт, а не открыт.
Singleton {
    id: root
    property bool locked: false

    function lock(): void {
        locked = true;
        mark.setText("locked\n");
    }
    function unlock(): void {
        locked = false;
        mark.setText("open\n");
    }

    FileView {
        id: mark
        path: `${Quickshell.env("XDG_RUNTIME_DIR")}/sp-lock`
        printErrors: false
        blockLoading: true
        blockWrites: true
        onLoaded: if (text().trim() === "locked") root.locked = true
    }
    Component.onCompleted: mark.text()
}

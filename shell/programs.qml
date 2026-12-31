//@ pragma AppId sp-programs
//@ pragma IconTheme Adwaita
// SP Install: найти, поставить и удалить программу, открыть скачанный файл.
// Страницы лежат в apps/programs. Всё, что меняет систему, идёт через spctl.
import Quickshell
import QtQuick
import qs.services
import qs.widgets
import qs.apps.programs

ShellRoot {
    AppWindow {
        id: window
        title: "SP Install"
        property string file: ""
        onOpened: what => { if (what !== "") { file = what; sidebar.current = "file"; } }

        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            current: "find"
            pages: [
                { id: "find", icon: "search", name: "Найти" },
                { id: "installed", icon: "check", name: "Установленные" }
            ].concat(window.file === "" ? [] : [{ id: "file", icon: "file", name: "Файл" }])
        }
        Item {
            anchors { left: sidebar.right; right: parent.right; top: parent.top; bottom: jobs.top }
            // Поиск не создаём заново: человек возвращается туда, где был
            FindPage { visible: sidebar.current === "find" }
            Loader {
                anchors.fill: parent
                active: sidebar.current === "installed"
                sourceComponent: InstalledPage {}
            }
            Loader {
                anchors.fill: parent
                active: sidebar.current === "file"
                sourceComponent: FilePage { path: window.file }
            }
        }
        JobBar {
            id: jobs
            anchors { left: sidebar.right; right: parent.right; bottom: parent.bottom }
        }
    }
}

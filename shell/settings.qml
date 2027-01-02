//@ pragma AppId sp-settings
//@ pragma IconTheme Adwaita
// Настройки SP Linux. Отдельная программа: работает, только пока открыто окно.
// Разделы лежат в apps/settings, системные действия идут через spctl.
import Quickshell
import QtQuick
import qs.services
import qs.widgets
import qs.apps.settings

ShellRoot {
    AppWindow {
        id: window
        title: "Настройки"
        // Номер раздела можно передать при запуске: sp-open settings updates
        onOpened: what => { if (sidebar.pages.some(page => page.id === what)) sidebar.current = what; }

        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            current: "screens"
            pages: [
                { id: "screens", icon: "screen", name: "Экраны" },
                { id: "sound", icon: "volume", name: "Звук" },
                { id: "network", icon: "wifi-3", name: "Сеть" },
                { id: "bluetooth", icon: "bluetooth", name: "Bluetooth" },
                { id: "look", icon: "brush", name: "Вид" },
                { id: "hotkeys", icon: "keyboard", name: "Клавиши" },
                { id: "users", icon: "user", name: "Пользователи" },
                { id: "autostart", icon: "play", name: "Автозапуск" },
                { id: "updates", icon: "update", name: "Обновления" },
                { id: "restore", icon: "history", name: "Возврат" },
                { id: "backup", icon: "copy", name: "Копии" },
                { id: "journal", icon: "list", name: "Журнал" }
            ]
        }
        // Раздел создаётся при открытии: поиск Wi-Fi и Bluetooth не идёт, пока на него не смотрят
        Loader {
            anchors { left: sidebar.right; right: parent.right; top: parent.top; bottom: jobs.top }
            source: "apps/settings/" + sidebar.current[0].toUpperCase() + sidebar.current.slice(1) + "Section.qml"
        }
        JobBar {
            id: jobs
            anchors { left: sidebar.right; right: parent.right; bottom: parent.bottom }
        }
    }
}

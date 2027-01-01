//@ pragma AppId sp-games
//@ pragma IconTheme Adwaita
// Игры: библиотека Steam, версия Proton и параметры каждой игры, показ FPS, игровой режим.
// Страницы лежат в apps/games. Сами игры хранит и запускает Steam.
import Quickshell
import QtQuick
import qs.services
import qs.widgets
import qs.apps.games

ShellRoot {
    AppWindow {
        id: window
        title: "Игры"
        onOpened: what => { if (sidebar.pages.some(page => page.id === what)) sidebar.current = what; }

        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            current: "library"
            pages: [
                { id: "library", icon: "game", name: "Библиотека" },
                { id: "mode", icon: "screen", name: "Игровой режим" },
                { id: "fps", icon: "speed", name: "Показ FPS" }
            ]
        }
        Item {
            anchors { left: sidebar.right; right: parent.right; top: parent.top; bottom: jobs.top }
            LibraryPage { visible: sidebar.current === "library" }
            Loader { anchors.fill: parent; active: sidebar.current === "mode"; sourceComponent: ModePage {} }
            Loader { anchors.fill: parent; active: sidebar.current === "fps"; sourceComponent: FpsPage {} }
        }
        JobBar {
            id: jobs
            anchors { left: sidebar.right; right: parent.right; bottom: parent.bottom }
        }
    }
}

//@ pragma IconTheme Adwaita
// Оболочка SP Linux. Точка входа: обои, панель и док на каждом мониторе,
// одно всплывающее окно на том мониторе, где его открыли.
import Quickshell
import Quickshell.Hyprland
import QtQuick
import qs.services
import qs.panels
import qs.login

ShellRoot {
    id: root
    // Уведомления не закрывают игру: всплывают на соседнем мониторе, если он есть
    readonly property string toastScreen: Games.monitor !== focusedScreen ? focusedScreen
        : Quickshell.screens.find(screen => screen.name !== Games.monitor)?.name ?? focusedScreen
    readonly property string focusedScreen: Hyprland.focusedMonitor?.name ?? Quickshell.screens[0]?.name ?? ""
    Component.onCompleted: {
        // Не перечитывать свои файлы на ходу: во время обновления они меняются по одному
        Quickshell.watchFiles = false;
        Theme.active = true;
        Updates.active = true;
        Backups.active = true;
    }

    Variants {
        model: Quickshell.screens

        Scope {
            id: perScreen
            required property var modelData

            Wallpaper { screen: perScreen.modelData }
            Bar { screen: perScreen.modelData }
            Dock { screen: perScreen.modelData }

            // Окна создаются при открытии и удаляются при закрытии, памяти зря не занимают
            LazyLoader {
                active: Panels.current !== "" && Panels.screenName === perScreen.modelData.name
                PopupLayer { screen: perScreen.modelData }
            }
            LazyLoader {
                active: Notes.popups.length > 0 && root.toastScreen === perScreen.modelData.name
                Toasts { screen: perScreen.modelData }
            }
        }
    }

    LockScreen {}
    PasswordDialog { screen: Quickshell.screens.find(screen => screen.name === root.focusedScreen) ?? Quickshell.screens[0] }

    // Клавиши назначены в hyprland.lua. SUPER срабатывает на отпускание,
    // поэтому меню слушает released, остальные pressed.
    GlobalShortcut {
        appid: "sp"
        name: "launcher"
        description: "Меню программ"
        onReleased: Panels.toggle("launcher", root.focusedScreen)
    }
    GlobalShortcut {
        appid: "sp"
        name: "lock"
        description: "Заблокировать экран"
        onPressed: { Panels.close(); Lock.lock(); }
    }
    GlobalShortcut {
        appid: "sp"
        name: "fps"
        description: "Показать или скрыть FPS в игре"
        onPressed: Games.toggleFps()
    }
    Variants {
        model: ["overview", "keys", "notifications", "control"]
        GlobalShortcut {
            required property string modelData
            appid: "sp"
            name: modelData
            onPressed: Panels.toggle(modelData, root.focusedScreen)
        }
    }
}

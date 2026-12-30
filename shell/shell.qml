//@ pragma IconTheme Adwaita
// Оболочка SP Linux. Точка входа: обои и панель на каждом мониторе,
// одно всплывающее окно на том мониторе, где его открыли.
import Quickshell
import Quickshell.Hyprland
import QtQuick
import qs.services
import qs.panels

ShellRoot {
    Variants {
        model: Quickshell.screens

        Scope {
            id: perScreen
            required property var modelData

            Wallpaper { screen: perScreen.modelData }
            Bar { screen: perScreen.modelData }

            // Окно создаётся при открытии и удаляется при закрытии, памяти зря не занимает
            LazyLoader {
                active: Panels.current !== "" && Panels.screenName === perScreen.modelData.name

                PopupLayer { screen: perScreen.modelData }
            }
        }
    }

    // Клавиша SUPER, назначена в hyprland.lua
    GlobalShortcut {
        appid: "sp"
        name: "launcher"
        description: "Меню программ"
        // Клавиша срабатывает на отпускание, поэтому приходит только этот сигнал
        onReleased: Panels.toggle("launcher", Hyprland.focusedMonitor?.name ?? Quickshell.screens[0].name)
    }
}

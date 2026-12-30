pragma Singleton
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import QtQuick

// Программы для дока: сначала закреплённые, затем остальные открытые
Singleton {
    id: root

    readonly property var items: {
        const result = Settings.pinned.map(id => ({ id, entry: Apps.find(id), windows: [] })).filter(item => item.entry);
        for (const window of ToplevelManager.toplevels.values) {
            const entry = Apps.find(window.appId);
            const id = entry?.id ?? window.appId;
            let item = result.find(item => item.id === id);
            if (!item)
                result.push(item = { id, entry, windows: [] });
            item.windows.push(window);
        }
        return result;
    }

    // Открытые окна по очереди. Если программа не запущена, запускаем.
    function activate(item: var): void {
        if (item.windows.length === 0) {
            start(item);
            return;
        }
        const current = item.windows.findIndex(window => window.activated);
        item.windows[(current + 1) % item.windows.length].activate();
    }
    function start(item: var): void {
        if (item.entry)
            Apps.launch(item.entry);
    }
    function closeAll(item: var): void {
        for (const window of item.windows)
            window.close();
    }
}

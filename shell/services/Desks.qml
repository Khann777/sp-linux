pragma Singleton
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import QtQuick

// Столы. Правила живут в desks.lua, здесь только показ и команды.
// Общий номер стола внутри Hyprland: место монитора * 10 + номер на экране.
Singleton {
    id: root
    readonly property int count: 7
    property var free: []
    property var slots: ({})

    function number(workspace: var): int {
        return workspace.id % 10;
    }
    function isFree(workspace: var): bool {
        return workspace !== null && free.includes(workspace.id);
    }
    function isGuest(workspace: var, monitor: var): bool {
        return Math.floor(workspace.id / 10) !== (slots[monitor?.name] ?? 0);
    }
    function idOf(monitor: var, n: int): int {
        return (slots[monitor.name] ?? 0) * 10 + n;
    }

    function open(id: int): void {
        Hyprland.dispatch(`hl.dsp.focus({ workspace = ${id} })`);
    }
    function step(delta: int): void {
        Hyprland.dispatch(`function() desks.step(${delta}) end`);
    }
    function toggleMode(monitor: var): void {
        Hyprland.dispatch(`function() hl.dispatch(hl.dsp.focus({ monitor = "${monitor.name}" })); desks.toggle_mode() end`);
    }
    function moveWindow(address: string, id: int): void {
        Hyprland.dispatch(`hl.dsp.window.move({ workspace = ${id}, window = "address:0x${address}", follow = false })`);
    }

    // Если стол сменили, пока оболочка запускалась, событие об этом пропало.
    // Поэтому вскоре после запуска один раз сверяемся с Hyprland.
    Timer {
        running: true
        interval: 3000
        onTriggered: {
            Hyprland.refreshMonitors();
            Hyprland.refreshWorkspaces();
            Hyprland.refreshToplevels();
        }
    }

    FileView {
        path: `${Quickshell.env("XDG_RUNTIME_DIR")}/sp-desks`
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            const [first, ...rest] = text().split("\n");
            const slots = {};
            for (const line of rest.filter(line => line !== "")) {
                const [index, name] = line.split(" ");
                slots[name] = Number(index);
            }
            root.free = (first.match(/\d+/g) ?? []).map(Number);
            root.slots = slots;
        }
    }
}

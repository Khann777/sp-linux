pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Горячие клавиши: общий список из /usr/share/sp-linux/keys.conf и личные изменения.
// Те же два файла читает hyprland.lua.
Singleton {
    id: root
    property var own: ({})
    property var basic: []
    // [{ name, items: [{ id, fixed, combo, standard, title }] }]
    readonly property var groups: basic.map(group => ({
        name: group.name,
        items: group.items.map(item => Object.assign({ combo: own[item.id] ?? item.standard }, item))
    }))

    function combo(id: string): string {
        for (const group of groups)
            for (const item of group.items)
                if (item.id === id)
                    return item.combo;
        return "";
    }

    // «SUPER + Return» для человека: «SUPER + Enter»
    function show(combo: string): string {
        const names = { Return: "Enter", Escape: "Esc", slash: "/", period: ".", comma: ",", minus: "-", equal: "=", space: "пробел", Print: "Print Screen", grave: "`" };
        return combo.split(" + ").map(part => names[part] ?? part).join(" + ");
    }

    // Пустая строка возвращает стандартное сочетание
    function change(id: string, combo: string): void {
        const next = Object.assign({}, own);
        if (combo === "")
            delete next[id];
        else
            next[id] = combo;
        own = next;
        personal.setText(Object.entries(next).map(([id, combo]) => `${id} = ${combo}\n`).join(""));
        Quickshell.execDetached(["hyprctl", "reload"]);
    }

    FileView {
        path: "/usr/share/sp-linux/keys.conf"
        blockLoading: true
        onLoaded: {
            const groups = [];
            for (const line of text().split("\n")) {
                const head = line.match(/^\[(.+)\]$/);
                const parts = line.split(" | ");
                if (head)
                    groups.push({ name: head[1], items: [] });
                else if (parts.length === 3 && !line.startsWith("#"))
                    groups[groups.length - 1].items.push({ id: parts[0].replace("-", ""), fixed: parts[0].startsWith("-"), standard: parts[1], title: parts[2] });
            }
            root.basic = groups;
        }
    }
    FileView {
        id: personal
        path: `${Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config"}/sp-linux/keys.conf`
        blockLoading: true
        blockWrites: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            const own = {};
            for (const line of text().split("\n").filter(line => line.includes(" = ")))
                own[line.split(" = ")[0]] = line.split(" = ")[1];
            root.own = own;
        }
    }
}

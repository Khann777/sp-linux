pragma Singleton
import Quickshell
import QtQuick

// Программы из файлов .desktop
Singleton {
    readonly property var all: DesktopEntries.applications.values
        .filter(entry => !entry.noDisplay)
        .sort((a, b) => a.name.localeCompare(b.name))

    // Есть только в живой системе с флешки, после установки исчезает
    readonly property var installer: DesktopEntries.applications.values.find(entry => entry.id === "sp-install") ?? null

    function search(text: string): var {
        const query = text.trim().toLowerCase();
        if (query === "")
            return all;
        // Сначала совпадения в начале названия, затем внутри него, затем в описании
        const rank = entry => {
            const name = entry.name.toLowerCase();
            if (name.startsWith(query))
                return 0;
            if (name.includes(query))
                return 1;
            const rest = [entry.id, entry.genericName, entry.comment, ...entry.keywords].join(" ").toLowerCase();
            return rest.includes(query) ? 2 : -1;
        };
        return all.map(entry => ({ entry, rank: rank(entry) }))
            .filter(item => item.rank >= 0)
            .sort((a, b) => a.rank - b.rank)
            .map(item => item.entry);
    }

    function launch(entry: var): void {
        // Своя группа systemd: программа не закроется при перезапуске оболочки
        const command = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice"];
        if (entry.runInTerminal)
            command.push("foot");
        Quickshell.execDetached({
            command: command.concat(entry.command),
            workingDirectory: entry.workingDirectory || Quickshell.env("HOME")
        });
    }
}

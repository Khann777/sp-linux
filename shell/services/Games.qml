pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Игровой режим и показ FPS. Правила окон живут в games.lua, здесь настройки и состояние.
// ~/.config/sp-linux/games.conf читают games.lua и sp-steam, fps.conf читает MangoHud
// прямо во время игры, поэтому изменения видны сразу.
Singleton {
    id: root
    readonly property string folder: `${Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config"}/sp-linux`
    // Монитор, на котором сейчас игра. Пусто: никто не играет
    property string monitor: ""
    // Пока идёт игра, агенты ИИ замирают и не отнимают у неё процессор
    onMonitorChanged: Quickshell.execDetached(["spctl", "agents", monitor === "" ? "resume" : "pause"])

    readonly property var basic: ({ mode: "on", monitor: "", confine: "off", vrr: "off", tearing: "off", fps: "off", place: "top-left", hidden: "off" })
    property var values: basic
    property bool failed: false

    function change(key: string, value: string): void {
        // Другое окно могло поменять соседнюю настройку, а за файлом, которого при запуске
        // ещё не было, никто не следит: перечитываем
        file.reload();
        file.waitForJob();
        read();
        const before = values, next = Object.assign({}, values);
        next[key] = value;
        values = next;
        failed = false;
        file.setText("# Настройки игр SP Linux, раздел «Игры»\n" + Object.entries(next).map(([key, value]) => `${key} = ${value}\n`).join(""));
        if (failed) {
            values = before;
            System.error = "Не удалось сохранить настройки игр. Проверьте, есть ли место на диске";
            return;
        }
        if (["fps", "place", "hidden"].includes(key))
            writeFps();
        else
            Quickshell.execDetached(["hyprctl", "eval", "games.refresh()"]);
    }
    // Клавиша в игре: спрятать или вернуть, не выключая
    function toggleFps(): void {
        file.reload();
        file.waitForJob();
        read();
        if (values.fps !== "off")
            change("hidden", values.hidden === "on" ? "off" : "on");
    }
    function read(): void {
        const found = Object.assign({}, basic);
        for (const line of file.text().split("\n").filter(line => line.includes(" = ")))
            found[line.split(" = ")[0]] = line.split(" = ")[1];
        values = found;
    }
    function writeFps(): void {
        const lines = ["# Показ FPS в играх. Пишет SP Linux, раздел «Игры»", "legacy_layout=0", "position=" + values.place, "round_corners=8", "background_alpha=0.5", "font_size=22"];
        if (values.fps === "full")
            lines.push("fps", "frametime", "frame_timing", "cpu_stats", "cpu_temp", "gpu_stats", "gpu_temp", "vram", "ram");
        else
            lines.push("fps_only");
        if (values.fps === "off" || values.hidden === "on")
            lines.push("no_display");
        fps.setText(lines.join("\n") + "\n");
    }

    FileView {
        id: file
        path: root.folder + "/games.conf"
        blockLoading: true
        blockWrites: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: root.read()
        onSaveFailed: root.failed = true
    }
    FileView {
        id: fps
        path: root.folder + "/fps.conf"
        blockWrites: true
        // MangoHud следит за самим файлом: подменять его новым нельзя
        atomicWrites: false
        preload: false
        printErrors: false
    }
    FileView {
        path: `${Quickshell.env("XDG_RUNTIME_DIR")}/sp-game`
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: root.monitor = text().trim()
    }
}
